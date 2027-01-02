use crate::params::{self, Array, Nullable, TypeRepr};
use crate::wire;

pub(crate) mod sealed {
    use crate::wire;

    pub trait Decode<V> {
        fn validate_columns(columns: &[wire::ColumnMeta]) -> Result<(), wire::DecodeError>;
        fn decode(row: wire::Row<'_>) -> Result<V, wire::DecodeError>;
    }
}

pub trait ColumnType: 'static {
    type Repr: TypeRepr;

    fn validate(column: &wire::ColumnMeta, index: usize) -> Result<(), wire::DecodeError> {
        column.check_type::<Output<Self>>(index).map(|_| ())
    }

    fn decode_column(row: &wire::Row<'_>, index: usize) -> Result<Output<Self>, wire::DecodeError> {
        Self::Repr::decode(index, row.raw_value(index))
    }
}

type Output<T> = <<T as ColumnType>::Repr as TypeRepr>::Output;

impl<T: TypeRepr> ColumnType for T {
    type Repr = T;

    fn validate(column: &wire::ColumnMeta, index: usize) -> Result<(), wire::DecodeError> {
        column.check_oid(index, T::OID.get())
    }
}

impl<T: ColumnType> ColumnType for Option<T> {
    type Repr = Nullable<T::Repr>;

    fn validate(column: &wire::ColumnMeta, index: usize) -> Result<(), wire::DecodeError> {
        T::validate(column, index)
    }

    fn decode_column(row: &wire::Row<'_>, index: usize) -> Result<Output<Self>, wire::DecodeError> {
        row.raw_value(index)
            .map(|_| T::decode_column(row, index))
            .transpose()
    }
}

macro_rules! rust_column_types {
    ($($rust:ty => $($marker:ident)::+),+ $(,)?) => {
        $(
            impl ColumnType for $rust {
                type Repr = params::$($marker)::+;
            }

            impl ColumnType for Vec<$rust> {
                type Repr = Array<params::$($marker)::+>;
            }

            impl ColumnType for Vec<Option<$rust>> {
                type Repr = Array<Nullable<params::$($marker)::+>>;
            }
        )+
    };
}

pub(crate) use rust_column_types;

self::rust_column_types! {
    bool => Bool,
    i16 => Int2,
    i32 => Int4,
    i64 => Int8,
    f32 => Float4,
    f64 => Float8,
    String => Text,
    Vec<u8> => Bytea,
}

#[cfg(feature = "jiff")]
self::rust_column_types! {
    jiff::civil::Date => Date,
    jiff::civil::Time => Time,
    jiff::civil::DateTime => Timestamp,
    jiff::Timestamp => Timestamptz,
}

/// Builds a value from a row's decoded columns.
///
/// With the `derive` feature, you can derive this trait for structs.
pub trait DecodeRow {
    /// The columns to decode, in query order.
    type Columns: RowTypes;

    type Output;

    fn from_values(values: <Self::Columns as RowTypes>::Values) -> Self::Output;
}

impl<R: RowTypes> DecodeRow for R {
    type Columns = R;
    type Output = R::Values;

    #[inline]
    fn from_values(values: R::Values) -> R::Values {
        values
    }
}

/// A tuple describing the result columns to decode.
///
/// A Rust type can accept several PostgreSQL types.
/// A marker accepts only the PostgreSQL type it names.
/// For example, `String` accepts both `text` and `varchar`, while [`params::Text`] accepts only `text`.
pub trait RowTypes: sealed::Decode<Self::Values> + 'static {
    /// The PostgreSQL type OIDs associated with the tuple elements.
    const OIDS: &'static [u32];

    /// The tuple of decoded Rust values.
    type Values: 'static;
}

impl RowTypes for () {
    const OIDS: &'static [u32] = &[];
    type Values = ();
}

impl sealed::Decode<()> for () {
    fn validate_columns(_: &[wire::ColumnMeta]) -> Result<(), wire::DecodeError> {
        Ok(())
    }

    fn decode(_: wire::Row<'_>) -> Result<(), wire::DecodeError> {
        Ok(())
    }
}

macro_rules! row_tuples {
    (@impl $($column:ident:$index:tt),+) => {
        impl<$($column: ColumnType),+> RowTypes for ($($column,)+) {
            const OIDS: &'static [u32] = &[$(<$column::Repr as TypeRepr>::OID.get()),+];
            type Values = ($(Output<$column>,)+);
        }

        impl<$($column: ColumnType),+> sealed::Decode<($(Output<$column>,)+)> for ($($column,)+) {
            fn validate_columns(columns: &[wire::ColumnMeta]) -> Result<(), wire::DecodeError> {
                wire::check_column_count(columns, Self::OIDS.len())?;
                $($column::validate(&columns[$index], $index)?;)+
                Ok(())
            }

            #[inline]
            fn decode(row: wire::Row<'_>) -> Result<($(Output<$column>,)+), wire::DecodeError> {
                Ok(($($column::decode_column(&row, $index)?,)+))
            }
        }
    };
    (@prefix [$($prefix:ident:$prefix_index:tt),*]) => {};
    (@prefix [$($prefix:ident:$prefix_index:tt),*] $column:ident:$index:tt $(, $rest:ident:$rest_index:tt)*) => {
        row_tuples!(@impl $($prefix:$prefix_index,)* $column:$index);
        row_tuples!(@prefix [$($prefix:$prefix_index,)* $column:$index] $($rest:$rest_index),*);
    };
    ($($column:ident:$index:tt),+) => {
        row_tuples!(@prefix [] $($column:$index),+);
    };
}

row_tuples!(
    R1:0, R2:1, R3:2, R4:3, R5:4, R6:5, R7:6,
    R8:7, R9:8, R10:9, R11:10, R12:11, R13:12, R14:13,
    R15:14, R16:15, R17:16, R18:17, R19:18, R20:19, R21:20,
    R22:21, R23:22, R24:23, R25:24, R26:25, R27:26, R28:27,
    R29:28, R30:29, R31:30, R32:31, R33:32, R34:33, R35:34,
    R36:35, R37:36, R38:37, R39:38, R40:39, R41:40, R42:41
);
