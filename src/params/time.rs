use std::error::Error;
use std::num::NonZeroU32;

use bytes::BytesMut;
use postgres_types::{FromSql, IsNull, ToSql, Type};

use super::array::{ArrayType, array_types};
use super::{Array, Bound, Nullable, Param, ParameterType, TypeRepr, builtin_types};
use crate::params;
use crate::row_types::{ColumnType, rust_column_types};
use crate::wire;

// TODO: Remove `CheckedTime` and `decode_time` after upgrading to a `postgres-types` version that rejects `24:00:00` when decoding `time::Time`.
struct CheckedTime(::time::Time);

impl FromSql<'_> for CheckedTime {
    fn from_sql(_ty: &Type, raw: &[u8]) -> Result<Self, Box<dyn Error + Send + Sync>> {
        const MICROS_PER_DAY: i64 = 86_400_000_000;

        let micros = postgres_protocol::types::time_from_sql(raw)?;
        if !(0..MICROS_PER_DAY).contains(&micros) {
            return Err("PostgreSQL time is outside the range of time::Time".into());
        }
        Ok(Self(
            ::time::Time::MIDNIGHT + ::time::SignedDuration::microseconds(micros),
        ))
    }

    postgres_types::accepts!(TIME);
}

fn decode_time(index: usize, raw: Option<&[u8]>) -> Result<::time::Time, wire::DecodeError> {
    wire::decode_value::<CheckedTime>(index, Time::PG_TYPE_REF, raw).map(|time| time.0)
}

builtin_types! {
    Date {
        pg_type: DATE,
        oid: 1082,
        input: ::time::Date,
        output: ::time::Date,
        size_hint: |_| 4,
    }
    Time {
        pg_type: TIME,
        oid: 1083,
        input: ::time::Time,
        output: ::time::Time,
        size_hint: |_| 8,
        decode: decode_time,
    }
    PrimitiveDateTime {
        pg_type: TIMESTAMP,
        oid: 1114,
        input: ::time::PrimitiveDateTime,
        output: ::time::PrimitiveDateTime,
        size_hint: |_| 8,
    }
    OffsetDateTime {
        pg_type: TIMESTAMPTZ,
        oid: 1184,
        input: ::time::OffsetDateTime,
        output: ::time::OffsetDateTime,
        size_hint: |_| 8,
    }
    UtcDateTime {
        pg_type: TIMESTAMPTZ,
        oid: 1184,
        input: ::time::UtcDateTime,
        output: ::time::UtcDateTime,
        size_hint: |_| 8,
    }
}

array_types! {
    Date {
        array_type: DATE_ARRAY,
        array_oid: 1182,
    }
    Time {
        array_type: TIME_ARRAY,
        array_oid: 1183,
    }
    PrimitiveDateTime {
        array_type: TIMESTAMP_ARRAY,
        array_oid: 1115,
    }
    OffsetDateTime {
        array_type: TIMESTAMPTZ_ARRAY,
        array_oid: 1185,
    }
    UtcDateTime {
        array_type: TIMESTAMPTZ_ARRAY,
        array_oid: 1185,
    }
}

rust_column_types! {
    ::time::Date => time::Date,
    ::time::Time => time::Time,
    ::time::PrimitiveDateTime => time::PrimitiveDateTime,
    ::time::OffsetDateTime => time::OffsetDateTime,
    ::time::UtcDateTime => time::UtcDateTime,
}
