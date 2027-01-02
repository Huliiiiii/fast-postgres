use crate::wire;
use std::error::Error;
use std::mem::MaybeUninit;
use std::num::NonZeroU32;

use bytes::{Buf, BufMut, BytesMut};
use postgres_types::{IsNull, ToSql, Type};

use super::{Bool, Bytea, Float4, Float8, Int2, Int4, Int8, Nullable, Text, TypeRepr};

#[cfg(feature = "jiff")]
mod jiff;
#[cfg(test)]
mod tests;

pub trait ArrayType: TypeRepr + Sized {
    const ARRAY_TYPE: Type;
    const ARRAY_OID: NonZeroU32;

    fn encode_array(
        values: &[Self::Input<'_>],
        buffer: &mut BytesMut,
    ) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
        values.to_sql(&Self::ARRAY_TYPE, buffer)
    }

    fn decode_array(
        index: usize,
        raw: Option<&[u8]>,
    ) -> Result<Vec<Self::Output>, wire::DecodeError> {
        let body = ArrayBody::parse(raw, Self::OID.get());
        decode_array_elements::<Self>(index, raw, body)
    }
}

const LENGTH_FIELD_BYTES: usize = size_of::<i32>();
const NULL_ELEMENT_MARKER: [u8; LENGTH_FIELD_BYTES] = (-1_i32).to_be_bytes();

const fn array_record_len<T>() -> usize {
    LENGTH_FIELD_BYTES + size_of::<T>()
}

fn encoded_element_len<T>() -> [u8; LENGTH_FIELD_BYTES] {
    i32::try_from(size_of::<T>())
        .expect("the width of a fixed-size array element fits in an i32")
        .to_be_bytes()
}

#[inline(always)]
fn write_array_header(
    buffer: &mut BytesMut,
    element_oid: u32,
    count: usize,
    body_len: usize,
) -> Result<usize, Box<dyn Error + Send + Sync>> {
    let dimension_len = i32::try_from(count).map_err(|_| "value too large to transmit")?;
    let header = [
        1_i32.to_be_bytes(), // The number of dimensions in the array: 1.
        0_i32.to_be_bytes(), // Whether the array contains NULLs: false.
        element_oid.to_be_bytes(),
        dimension_len.to_be_bytes(),
        1_i32.to_be_bytes(), // The lower bound of the first dimension: 1.
    ];
    let header = header.as_flattened();

    let total = header
        .len()
        .checked_add(body_len)
        .ok_or("value too large to transmit")?;
    buffer.reserve(total);
    let flags_idx = buffer.len() + size_of::<i32>();
    buffer.put_slice(header);
    Ok(flags_idx)
}

struct ArrayBody<'a> {
    count: usize,
    has_nulls: bool,
    bytes: &'a [u8],
}

impl<'a> ArrayBody<'a> {
    #[inline]
    fn parse(raw: Option<&'a [u8]>, element_oid: u32) -> Option<Self> {
        const ARRAY_HEADER_LEN: usize = 5 * size_of::<i32>();
        let (header, body) = raw?.split_first_chunk::<ARRAY_HEADER_LEN>()?;
        let mut header = header.as_slice();

        let dimensions = header.get_i32();
        let has_nulls = header.get_i32();
        let oid = header.get_u32();
        let count = usize::try_from(header.get_i32()).ok()?;

        if dimensions != 1 || oid != element_oid {
            return None;
        }

        // Reject an array body with fewer than 4 bytes per declared element.
        if count > body.len() / LENGTH_FIELD_BYTES {
            return None;
        }

        Some(Self {
            count,
            has_nulls: has_nulls != 0,
            bytes: body,
        })
    }

    #[inline(always)]
    fn dense_records<const N: usize>(self) -> Option<&'a [[u8; N]]> {
        let Self {
            count,
            has_nulls: false,
            bytes,
        } = self
        else {
            return None;
        };

        let (records, tail) = bytes.as_chunks::<N>();
        (count == records.len() && tail.is_empty()).then_some(records)
    }
}

#[inline]
fn decode_array_elements<T: ArrayType>(
    index: usize,
    raw: Option<&[u8]>,
    body: Option<ArrayBody<'_>>,
) -> Result<Vec<T::Output>, wire::DecodeError> {
    let Some(ArrayBody {
        count, mut bytes, ..
    }) = body
    else {
        return wire::decode_value(index, &T::ARRAY_TYPE, raw);
    };

    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        let Ok(length) = bytes.try_get_i32() else {
            break;
        };

        // Like postgres-protocol, we treat any negative length as NULL.
        let element = if let Ok(length) = usize::try_from(length) {
            let Some((payload, rest)) = bytes.split_at_checked(length) else {
                break;
            };
            bytes = rest;
            Some(payload)
        } else {
            None
        };
        values.push(T::decode(index, element)?);
    }

    if values.len() == count && bytes.is_empty() {
        Ok(values)
    } else {
        drop(values);
        wire::decode_value(index, &T::ARRAY_TYPE, raw)
    }
}

#[inline]
fn encode_nullable_array<T: Copy + Default, const WIDTH: usize>(
    values: &[Option<T>],
    buffer: &mut BytesMut,
    element_oid: u32,
    encode: impl Fn(T) -> [u8; WIDTH],
) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
    let capacity = values
        .len()
        .checked_mul(LENGTH_FIELD_BYTES + WIDTH)
        .ok_or("value too large to transmit")?;
    let flags_idx = write_array_header(buffer, element_oid, values.len(), capacity)?;

    let start = buffer.len();
    let body = &mut buffer.spare_capacity_mut()[..capacity];
    let width = encoded_element_len::<T>();
    let mut written = 0;

    for &value in values {
        let present = value.is_some();
        let length = if present { width } else { NULL_ELEMENT_MARKER };
        let (prefix, payload) = body[written..]
            .split_first_chunk_mut::<LENGTH_FIELD_BYTES>()
            .unwrap();
        prefix.write_copy_of_slice(&length);

        // We write a placeholder for NULL to avoid a branch, but don't count it in `written`.
        payload[..WIDTH].write_copy_of_slice(&encode(value.unwrap_or_default()));
        written += LENGTH_FIELD_BYTES + usize::from(present) * WIDTH;
    }

    // SAFETY: The loop initialized every byte in `body[..written]`.
    unsafe { buffer.set_len(start + written) };

    // Each NULL makes the encoded array body `WIDTH` bytes shorter.
    buffer[flags_idx..flags_idx + size_of::<i32>()]
        .copy_from_slice(&i32::from(written != capacity).to_be_bytes());

    Ok(IsNull::No)
}

#[inline]
fn decode_nullable_array<T: Copy, const WIDTH: usize>(
    raw: Option<&[u8]>,
    element_oid: u32,
    decode: impl Fn([u8; WIDTH]) -> T,
) -> Option<Vec<Option<T>>> {
    let ArrayBody {
        count, mut bytes, ..
    } = ArrayBody::parse(raw, element_oid)?;

    // The total length equals count * 4 (len of the length field) means there are no values / all elements are NULL.
    if bytes.len() == count * LENGTH_FIELD_BYTES {
        let (lengths, _) = bytes.as_chunks::<LENGTH_FIELD_BYTES>();
        return lengths
            .iter()
            .all(|len| *len == NULL_ELEMENT_MARKER)
            .then(|| vec![None; count]);
    }

    let width = encoded_element_len::<T>();
    let mut values = Vec::with_capacity(count);

    for _ in 0..count {
        let (length, rest) = bytes.split_first_chunk::<LENGTH_FIELD_BYTES>()?;
        if *length == NULL_ELEMENT_MARKER {
            values.push(None);
            bytes = rest;
        } else if *length == width {
            let (payload, rest) = rest.split_first_chunk::<WIDTH>()?;
            values.push(Some(decode(*payload)));
            bytes = rest;
        } else {
            return None;
        }
    }

    bytes.is_empty().then_some(values)
}

#[inline]
fn encode_bool_records(
    records: &mut [[MaybeUninit<u8>; LENGTH_FIELD_BYTES + 1]],
    values: &[bool],
    encode: impl Fn(bool) -> [u8; 1],
) {
    let width = encoded_element_len::<bool>();

    // Writing one byte at a time helps LLVM vectorize the bool case.
    for (record, &value) in records.iter_mut().zip(values) {
        record[0].write(width[0]);
        record[1].write(width[1]);
        record[2].write(width[2]);
        record[3].write(width[3]);
        record[4].write(encode(value)[0]);
    }
}

#[inline]
fn encode_int2_records(
    records: &mut [[MaybeUninit<u8>; LENGTH_FIELD_BYTES + 2]],
    values: &[i16],
    encode: impl Fn(i16) -> [u8; 2],
) {
    let width = encoded_element_len::<i16>();

    // We split the length field (4 + 2 → 2 + 2 + 2 bytes) to help LLVM vectorize the loop.
    for (record, &value) in records.iter_mut().zip(values) {
        let (length, payload) = record
            .split_first_chunk_mut::<LENGTH_FIELD_BYTES>()
            .unwrap();
        length[..2].write_copy_of_slice(&width[..2]);
        length[2..].write_copy_of_slice(&width[2..]);
        payload.write_copy_of_slice(&encode(value));
    }
}

#[inline]
fn encode_32bit_records<T: Copy>(
    records: &mut [[MaybeUninit<u8>; LENGTH_FIELD_BYTES + 4]],
    values: &[T],
    encode: impl Fn(T) -> [u8; 4],
) {
    let width = encoded_element_len::<T>();
    for (record, &value) in records.iter_mut().zip(values) {
        let (length, payload) = record
            .split_first_chunk_mut::<LENGTH_FIELD_BYTES>()
            .unwrap();
        length.write_copy_of_slice(&width);
        payload.write_copy_of_slice(&encode(value));
    }
}

#[inline]
fn encode_64bit_records<T: Copy>(
    records: &mut [[MaybeUninit<u8>; LENGTH_FIELD_BYTES + 8]],
    values: &[T],
    encode: impl Fn(T) -> [u8; 8],
) {
    let width = encoded_element_len::<T>();

    // We encode each 24-byte pair in three 8-byte writes to help LLVM vectorize the loop.
    let (pairs, remaining_records) = records.as_chunks_mut::<2>();
    let (inputs, remaining_values) = values.as_chunks::<2>();

    for (pair, [first, second]) in pairs.iter_mut().zip(inputs) {
        let first = encode(*first);
        let (halves, _) = first.as_chunks::<LENGTH_FIELD_BYTES>();
        let output = pair.as_flattened_mut();

        output[..8].write_copy_of_slice([width, halves[0]].as_flattened());
        output[8..16].write_copy_of_slice([halves[1], width].as_flattened());
        output[16..].write_copy_of_slice(&encode(*second));
    }

    for (record, &value) in remaining_records.iter_mut().zip(remaining_values) {
        let (length, payload) = record
            .split_first_chunk_mut::<LENGTH_FIELD_BYTES>()
            .unwrap();
        length.write_copy_of_slice(&width);
        payload.write_copy_of_slice(&encode(value));
    }
}

macro_rules! primitive_array_types {
    ($(
        $marker:ident {
            array_type: $array_pg:ident,
            array_oid: $array_oid:literal,
            encode: $encode:expr,
            decode: $decode:expr,
            encode_records: $encode_records:ident,
        }
    )+) => {
        $(
            impl ArrayType for $marker {
                const ARRAY_TYPE: Type = Type::$array_pg;
                const ARRAY_OID: NonZeroU32 = NonZeroU32::new($array_oid).unwrap();

                fn encode_array(
                    values: &[Self::Input<'_>],
                    buffer: &mut BytesMut,
                ) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
                    type Value = <$marker as TypeRepr>::Output;
                    const RECORD_LEN: usize = array_record_len::<Value>();

                    let body_len = values
                        .len()
                        .checked_mul(RECORD_LEN)
                        .ok_or("value too large to transmit")?;

                    write_array_header(
                        buffer,
                        <Self as TypeRepr>::OID.get(),
                        values.len(),
                        body_len,
                    )?;

                    let start = buffer.len();
                    let body = &mut buffer.spare_capacity_mut()[..body_len];
                    let (records, _) = body.as_chunks_mut::<RECORD_LEN>();

                    $encode_records(records, values, $encode);

                    // SAFETY: The encoder fills the entire reserved slice.
                    unsafe { buffer.set_len(start + body_len) };

                    Ok(IsNull::No)
                }

                fn decode_array(
                    index: usize,
                    raw: Option<&[u8]>,
                ) -> Result<Vec<Self::Output>, wire::DecodeError> {
                    type Value = <$marker as TypeRepr>::Output;
                    const RECORD_LEN: usize = array_record_len::<Value>();

                    let generic = || wire::decode_value(index, &Self::ARRAY_TYPE, raw);
                    let records = ArrayBody::parse(raw, Self::OID.get())
                        .and_then(ArrayBody::dense_records::<RECORD_LEN>);
                    let Some(records) = records else {
                        return generic();
                    };

                    let width = encoded_element_len::<Value>();
                    let decode = $decode;
                    let mut valid = true;

                    let values = records
                        .iter()
                        .map(|record| {
                            let (length, payload) =
                                record.split_first_chunk::<LENGTH_FIELD_BYTES>().unwrap();
                            valid &= *length == width;
                            decode(payload.try_into().unwrap())
                        })
                        .collect();

                    if valid { Ok(values) } else { generic() }
                }
            }

            impl ArrayType for Nullable<$marker> {
                const ARRAY_TYPE: Type = $marker::ARRAY_TYPE;
                const ARRAY_OID: NonZeroU32 = $marker::ARRAY_OID;

                fn encode_array(
                    values: &[Self::Input<'_>],
                    buffer: &mut BytesMut,
                ) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
                    encode_nullable_array(values, buffer, <Self as TypeRepr>::OID.get(), $encode)
                }

                fn decode_array(
                    index: usize,
                    raw: Option<&[u8]>,
                ) -> Result<Vec<Self::Output>, wire::DecodeError> {
                    match decode_nullable_array(raw, <Self as TypeRepr>::OID.get(), $decode) {
                        Some(values) => Ok(values),
                        None => wire::decode_value(index, &Self::ARRAY_TYPE, raw),
                    }
                }
            }
        )+
    };
}

primitive_array_types! {
    Bool {
        array_type: BOOL_ARRAY,
        array_oid: 1000,
        encode: |value: bool| [u8::from(value)],
        decode: |[b]: [u8; 1]| b != 0,
        encode_records: encode_bool_records,
    }
    Int2 {
        array_type: INT2_ARRAY,
        array_oid: 1005,
        encode: i16::to_be_bytes,
        decode: i16::from_be_bytes,
        encode_records: encode_int2_records,
    }
    Int4 {
        array_type: INT4_ARRAY,
        array_oid: 1007,
        encode: i32::to_be_bytes,
        decode: i32::from_be_bytes,
        encode_records: encode_32bit_records,
    }
    Int8 {
        array_type: INT8_ARRAY,
        array_oid: 1016,
        encode: i64::to_be_bytes,
        decode: i64::from_be_bytes,
        encode_records: encode_64bit_records,
    }
    Float4 {
        array_type: FLOAT4_ARRAY,
        array_oid: 1021,
        encode: f32::to_be_bytes,
        decode: f32::from_be_bytes,
        encode_records: encode_32bit_records,
    }
    Float8 {
        array_type: FLOAT8_ARRAY,
        array_oid: 1022,
        encode: f64::to_be_bytes,
        decode: f64::from_be_bytes,
        encode_records: encode_64bit_records,
    }
}

#[inline]
fn encode_bytes_array<'a, T: AsRef<[u8]> + 'a>(
    values: impl ExactSizeIterator<Item = Option<&'a T>> + Clone,
    buffer: &mut BytesMut,
    element_type: &Type,
) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
    fn element_len(bytes: &[u8]) -> std::io::Result<i32> {
        i32::try_from(bytes.len()).map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "value too large to transmit",
            )
        })
    }

    let count = values.len();
    let mut body_len = count
        .checked_mul(LENGTH_FIELD_BYTES)
        .ok_or("value too large to transmit")?;

    if buffer.capacity() - buffer.len() < body_len {
        // Reserve space for both the lengths and the values.
        for value in values.clone().flatten() {
            let bytes = value.as_ref();
            element_len(bytes)?;
            body_len = body_len
                .checked_add(bytes.len())
                .ok_or("value too large to transmit")?;
        }
    }
    let flags_idx = write_array_header(buffer, element_type.oid(), count, body_len)?;

    let mut has_nulls = false;
    for value in values {
        if let Some(value) = value {
            let bytes = value.as_ref();
            buffer.put_i32(element_len(bytes)?);
            buffer.put_slice(bytes);
        } else {
            has_nulls = true;
            buffer.put_i32(-1);
        }
    }

    buffer[flags_idx..flags_idx + size_of::<i32>()]
        .copy_from_slice(&i32::from(has_nulls).to_be_bytes());
    Ok(IsNull::No)
}

macro_rules! array_types {
    ($(
        $marker:ident {
            array_type: $array_pg:ident,
            array_oid: $array_oid:literal,
            $(encode: $encoder:ident,)?
            $(decode_nullable: $decoder:ident,)?
        }
    )+) => {
        $(
            impl ArrayType for $marker {
                const ARRAY_TYPE: Type = Type::$array_pg;
                const ARRAY_OID: NonZeroU32 = NonZeroU32::new($array_oid).unwrap();

                $(
                    fn encode_array(
                        values: &[Self::Input<'_>],
                        buffer: &mut BytesMut,
                    ) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
                        $encoder(values.iter().map(Some), buffer, Self::PG_TYPE_REF)
                    }
                )?
            }

            impl ArrayType for Nullable<$marker> {
                const ARRAY_TYPE: Type = $marker::ARRAY_TYPE;
                const ARRAY_OID: NonZeroU32 = $marker::ARRAY_OID;

                $(
                    fn encode_array(
                        values: &[Self::Input<'_>],
                        buffer: &mut BytesMut,
                    ) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
                        $encoder(values.iter().map(Option::as_ref), buffer, Self::PG_TYPE_REF)
                    }
                )?

                $(
                    fn decode_array(
                        index: usize,
                        raw: Option<&[u8]>,
                    ) -> Result<Vec<Self::Output>, wire::DecodeError> {
                        $decoder::<Self>(index, raw)
                    }
                )?
            }
        )+
    };
}

#[cfg(any(feature = "jiff", feature = "serde-json", feature = "uuid"))]
pub(super) use array_types;

array_types! {
    Text {
        array_type: TEXT_ARRAY,
        array_oid: 1009,
        encode: encode_bytes_array,
    }
    Bytea {
        array_type: BYTEA_ARRAY,
        array_oid: 1001,
        encode: encode_bytes_array,
    }
}
