use std::error::Error;
use std::num::NonZeroU32;

use bytes::{BufMut, BytesMut};
use postgres_types::{IsNull, ToSql, Type};

use super::{ArrayBody, ArrayType, LENGTH_FIELD_BYTES, decode_array_elements, write_array_header};
use crate::params::{Date, Nullable, Time, Timestamp, Timestamptz, TypeRepr};
use crate::wire;

#[inline]
fn encode_temporal_array<'a, T: ToSql + 'a>(
    values: impl ExactSizeIterator<Item = Option<&'a T>>,
    buffer: &mut BytesMut,
    element_type: &Type,
) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
    let width = if *element_type == Type::DATE { 4 } else { 8 };
    let count = values.len();
    let capacity = count
        .checked_mul(LENGTH_FIELD_BYTES + width)
        .ok_or("value too large to transmit")?;
    let flags_idx = write_array_header(buffer, element_type.oid(), count, capacity)?;
    let width = i32::try_from(width).unwrap();

    let mut has_nulls = false;
    for value in values {
        if let Some(value) = value {
            buffer.put_i32(width);
            value.to_sql(element_type, buffer)?;
        } else {
            has_nulls = true;
            buffer.put_i32(-1);
        }
    }

    buffer[flags_idx..flags_idx + size_of::<i32>()]
        .copy_from_slice(&i32::from(has_nulls).to_be_bytes());
    Ok(IsNull::No)
}

fn decode_nullable_temporal_array<T: ArrayType>(
    index: usize,
    raw: Option<&[u8]>,
) -> Result<Vec<T::Output>, wire::DecodeError> {
    // In benchmarks, postgres-types decoded dates and timestamps faster when every element was `Some`.
    let body = ArrayBody::parse(raw, T::OID.get()).filter(|body| body.has_nulls);
    decode_array_elements::<T>(index, raw, body)
}

super::impl_array_type! {
    Date {
        array_type: DATE_ARRAY,
        array_oid: 1182,
        encode: encode_temporal_array,
        decode_nullable: decode_nullable_temporal_array,
    }
    Time {
        array_type: TIME_ARRAY,
        array_oid: 1183,
        encode: encode_temporal_array,
    }
    Timestamp {
        array_type: TIMESTAMP_ARRAY,
        array_oid: 1115,
        encode: encode_temporal_array,
        decode_nullable: decode_nullable_temporal_array,
    }
    Timestamptz {
        array_type: TIMESTAMPTZ_ARRAY,
        array_oid: 1185,
        encode: encode_temporal_array,
        decode_nullable: decode_nullable_temporal_array,
    }
}
