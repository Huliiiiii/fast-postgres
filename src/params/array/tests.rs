use postgres_types::ToSql;

use super::*;
use crate::params::{Array, ParameterType};
use crate::wire;

#[track_caller]
fn check_array<'a, T: ArrayType>(values: &'a [T::Input<'a>])
where
    T::Output: ToSql,
{
    let mut expected = BytesMut::from(&b"abc"[..]);
    values.to_sql(&T::ARRAY_TYPE, &mut expected).unwrap();

    let mut encoded = BytesMut::from(&b"abc"[..]);
    Array::<T>::encode(&values, &mut encoded).unwrap();
    assert_eq!(encoded, expected);

    // Comparing bytes catches changes to the sign of zero and to NaN payloads.
    let decoded = Array::<T>::decode(0, Some(&expected[3..])).unwrap();
    let mut bytes = BytesMut::new();
    decoded
        .as_slice()
        .to_sql(&T::ARRAY_TYPE, &mut bytes)
        .unwrap();
    assert_eq!(bytes, expected[3..]);
}

#[test]
fn arrays_match_postgres_types() {
    check_array::<Bool>(&[false, true]);
    check_array::<Int2>(&[i16::MIN, -1, 0, 0x1234, i16::MAX]);
    check_array::<Int4>(&[]);
    check_array::<Int4>(&[i32::MIN, -1, 0, i32::MAX]);
    check_array::<Int8>(&[0x0123_4567_89ab_cdef, i64::MIN, -1, 0, i64::MAX]);
    check_array::<Float4>(&[-0.0, f32::INFINITY, f32::from_bits(0x7fc0_0123)]);
    check_array::<Float8>(&[
        -0.0,
        f64::NEG_INFINITY,
        f64::from_bits(0x7ff8_0000_0000_0123),
    ]);

    check_array::<Nullable<Bool>>(&[Some(false), None, Some(true), None]);
    check_array::<Nullable<Int2>>(&[None, Some(i16::MIN), Some(i16::MAX)]);
    check_array::<Nullable<Int4>>(&[None, Some(-1), None, Some(4), None]);
    check_array::<Nullable<Int4>>(&[Some(0), Some(1)]);
    check_array::<Nullable<Int8>>(&[Some(i64::MIN), None, None]);
    check_array::<Nullable<Int8>>(&[None; 3]);
    check_array::<Nullable<Float4>>(&[None, Some(f32::from_bits(0x7fc0_0123))]);
    check_array::<Nullable<Float8>>(&[Some(-0.0), None, Some(f64::NEG_INFINITY)]);

    let mut values: [_; 33] = std::array::from_fn(|i| Some(i32::try_from(i).unwrap()));
    values[15] = None;
    check_array::<Nullable<Int4>>(&values);

    check_array::<Text>(&["", "東京", "a"]);
    check_array::<Nullable<Text>>(&[None, Some(""), Some("東京"), None]);
    check_array::<Bytea>(&[b"", b"\0\xff", b"binary"]);
    check_array::<Nullable<Bytea>>(&[Some(b""), None, Some(b"\xff\0")]);

    #[cfg(feature = "jiff")]
    {
        use crate::params::{Date, Time, Timestamp, Timestamptz};
        use ::jiff;

        let date = jiff::civil::Date::constant(1999, 12, 31);
        let time = jiff::civil::Time::constant(12, 34, 56, 123_456_789);
        let instant = jiff::Timestamp::new(-1, -123_456_789).unwrap();

        check_array::<Date>(&[date]);
        check_array::<Nullable<Date>>(&[None, Some(date)]);
        check_array::<Time>(&[time]);
        check_array::<Nullable<Timestamp>>(&[None, Some(date.to_datetime(time))]);
        check_array::<Nullable<Timestamptz>>(&[Some(instant), None]);
    }
}

#[test]
fn text_arrays_reject_unexpected_nulls_and_malformed_payloads() {
    let mut bytes = BytesMut::new();
    [None, Some("text")]
        .as_slice()
        .to_sql(&Type::TEXT_ARRAY, &mut bytes)
        .unwrap();

    let error = Array::<Text>::decode(1, Some(&bytes)).unwrap_err();
    assert!(error.source().unwrap().is::<postgres_types::WasNull>());

    let len = bytes.len();
    bytes.put_u8(0);
    for raw in [&bytes[..len - 1], &bytes[..]] {
        let error = Array::<Nullable<Text>>::decode(1, Some(raw)).unwrap_err();
        assert_eq!(error.kind(), wire::DecodeErrorKind::ValueDecode);
    }
}

#[test]
fn numeric_arrays_reject_invalid_element_lengths() {
    let mut bytes = BytesMut::new();
    [1_i32, 2, 3]
        .as_slice()
        .to_sql(&Type::INT4_ARRAY, &mut bytes)
        .unwrap();
    bytes[28..32].copy_from_slice(&2_i32.to_be_bytes());

    for error in [
        Array::<Int4>::decode(1, Some(&bytes)).unwrap_err(),
        Array::<Nullable<Int4>>::decode(1, Some(&bytes)).unwrap_err(),
    ] {
        assert_eq!(error.kind(), wire::DecodeErrorKind::ValueDecode);
    }

    // The all-NULL check must reject a length of zero.
    bytes.clear();
    [None::<i32>, None]
        .as_slice()
        .to_sql(&Type::INT4_ARRAY, &mut bytes)
        .unwrap();
    bytes
        .last_chunk_mut::<LENGTH_FIELD_BYTES>()
        .unwrap()
        .fill(0);
    let error = Array::<Nullable<Int4>>::decode(1, Some(&bytes)).unwrap_err();
    assert_eq!(error.kind(), wire::DecodeErrorKind::ValueDecode);
}
