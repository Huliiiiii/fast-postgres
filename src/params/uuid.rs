use std::error::Error;
use std::num::NonZeroU32;

use bytes::BytesMut;
use postgres_types::{IsNull, ToSql, Type};

use super::array::{ArrayType, impl_array_type};
use super::{Array, Bound, Nullable, Param, ParameterType, TypeRepr, define_type_markers};
use crate::params;
use crate::row_types::{ColumnType, impl_column_type};

define_type_markers! {
    Uuid {
        pg_type: UUID,
        oid: 2950,
        input: ::uuid::Uuid,
        output: ::uuid::Uuid,
        size_hint: |_| 16,
    }
}

impl_array_type! {
    Uuid {
        array_type: UUID_ARRAY,
        array_oid: 2951,
    }
}

impl_column_type! {
    ::uuid::Uuid => params::Uuid,
}
