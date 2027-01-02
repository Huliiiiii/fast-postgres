use std::error::Error;
use std::num::NonZeroU32;

use bytes::BytesMut;
use postgres_types::{IsNull, ToSql, Type};

use super::array::{ArrayType, array_types};
use super::{Array, Bound, Nullable, Param, ParameterType, TypeRepr, builtin_types};
use crate::params;
use crate::row_types::{ColumnType, rust_column_types};

builtin_types! {
    Uuid {
        pg_type: UUID,
        oid: 2950,
        input: ::uuid::Uuid,
        output: ::uuid::Uuid,
        size_hint: |_| 16,
    }
}

array_types! {
    Uuid {
        array_type: UUID_ARRAY,
        array_oid: 2951,
    }
}

rust_column_types! {
    ::uuid::Uuid => Uuid,
}
