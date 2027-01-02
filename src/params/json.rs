use std::error::Error;
use std::num::NonZeroU32;

use bytes::BytesMut;
use postgres_types::{IsNull, ToSql, Type};

use super::array::{ArrayType, impl_array_type};
use super::{Array, Bound, Nullable, Param, ParameterType, TypeRepr, define_type_markers};
use crate::row_types::ColumnType;
use crate::wire;
use serde_json::Value;

define_type_markers! {
    Json {
        pg_type: JSON,
        oid: 114,
        input: &'a serde_json::Value,
        infer: false,
        output: serde_json::Value,
        size_hint: |_| 0,
    }
    Jsonb {
        pg_type: JSONB,
        oid: 3802,
        input: &'a serde_json::Value,
        output: serde_json::Value,
        size_hint: |_| 0,
    }
}

impl_array_type! {
    Json {
        array_type: JSON_ARRAY,
        array_oid: 199,
    }
    Jsonb {
        array_type: JSONB_ARRAY,
        array_oid: 3807,
    }
}

macro_rules! impl_json_column_type {
    ($rust:ty, $json:ty, $jsonb:ty) => {
        impl ColumnType for $rust {
            type Repr = $jsonb;

            fn decode_column(row: &wire::Row<'_>, index: usize) -> Result<Self, wire::DecodeError> {
                let raw = row.raw_value(index);
                if row.columns()[index].type_oid() == <$json as TypeRepr>::OID.get() {
                    <$json>::decode(index, raw)
                } else {
                    <$jsonb>::decode(index, raw)
                }
            }
        }
    };
}

impl_json_column_type!(Value, Json, Jsonb);
impl_json_column_type!(Vec<Value>, Array<Json>, Array<Jsonb>);
impl_json_column_type!(
    Vec<Option<Value>>,
    Array<Nullable<Json>>,
    Array<Nullable<Jsonb>>
);
