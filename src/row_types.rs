use crate::params::TypeRepr;
use crate::wire;

mod sealed {
    use crate::wire;

    pub trait Decode<V> {
        fn decode(row: wire::Row<'_>) -> Result<V, wire::DecodeError>;
    }
}

/// A tuple of PostgreSQL type markers in SELECT list order for [`Query::decode_as`](crate::Query::decode_as).
///
/// Use the built-in markers in [`crate::params`] in result column order.
/// Each decoded column must consistent with the marker's PostgreSQL type and use binary format.
/// Wrap a marker in [`Nullable`](crate::params::Nullable) to receive SQL `NULL` as `None`.
pub trait RowTypes: sealed::Decode<Self::Values> + 'static {
    /// The expected PostgreSQL type OIDs for the columns decoded by this tuple.
    const OIDS: &'static [u32];

    /// The owned Rust tuple produced for each row.
    type Values: 'static;
}

impl RowTypes for () {
    const OIDS: &'static [u32] = &[];
    type Values = ();
}

impl sealed::Decode<()> for () {
    fn decode(_: wire::Row<'_>) -> Result<(), wire::DecodeError> {
        Ok(())
    }
}

macro_rules! row_tuples {
    (@impl $($marker:ident:$index:tt),+) => {
        impl<$($marker: TypeRepr),+> RowTypes for ($($marker,)+) {
            const OIDS: &'static [u32] = &[$($marker::OID.get()),+];
            type Values = ($($marker::Output,)+);
        }

        impl<$($marker: TypeRepr),+> sealed::Decode<($($marker::Output,)+)> for ($($marker,)+) {
            #[inline]
            fn decode(row: wire::Row<'_>) -> Result<($($marker::Output,)+), wire::DecodeError> {
                Ok(($($marker::decode($index, row.raw_value($index))?,)+))
            }
        }
    };
    (@prefix [$($prefix:ident:$prefix_index:tt),*]) => {};
    (@prefix [$($prefix:ident:$prefix_index:tt),*] $marker:ident:$index:tt $(, $rest:ident:$rest_index:tt)*) => {
        row_tuples!(@impl $($prefix:$prefix_index,)* $marker:$index);
        row_tuples!(@prefix [$($prefix:$prefix_index,)* $marker:$index] $($rest:$rest_index),*);
    };
    ($($marker:ident:$index:tt),+) => {
        row_tuples!(@prefix [] $($marker:$index),+);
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
