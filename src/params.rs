use std::error::Error;
use std::marker::PhantomData;
use std::num::NonZeroU32;

use bytes::BytesMut;
use postgres_types::{Format, IsNull, ToSql, Type};

mod sealed {
    use std::num::NonZeroU32;

    use postgres_types::{FromSql, ToSql, Type};

    use super::{BytesMut, Error, IsNull, ParameterTypes};

    pub trait TypeRepr: 'static {
        const PG_TYPE: Type;
        const PG_TYPE_REF: &'static Type;
        const OID: NonZeroU32;
        type Input<'a>: Send + Sync + ToSql;
        type Output: for<'row> FromSql<'row> + 'static;
    }

    /// The wire encoder uses this interface to encode values with different parameter markers.
    pub trait Bind {
        fn encode(&self, buffer: &mut BytesMut) -> Result<IsNull, Box<dyn Error + Send + Sync>>;
    }

    pub struct Bindings<'a> {
        pub formats: &'static [i16],
        pub values: &'a [&'a dyn Bind],
    }

    pub trait Encode<P: ParameterTypes + ?Sized> {
        fn with_bindings<R>(&self, bind: impl FnOnce(&Bindings<'_>) -> R) -> R;
    }

    pub trait Sealed {}
}

use sealed::Bind;
pub(crate) use sealed::{Bindings, Encode, TypeRepr};

/// A marker trait for a PostgreSQL parameter type and its Rust representation.
///
/// Implement this trait to bind custom PostgreSQL types in a [`ParameterTypes`] tuple.
pub trait ParameterType: 'static {
    /// The object identifier (OID) of the parameter's type on the target server.
    const OID: NonZeroU32;
    /// The format used to encode this parameter type.
    const FORMAT: Format = Format::Binary;
    /// The Rust type of this parameter.
    type Value<'a>: Send + Sync;

    /// Appends the value's bytes to `buffer`.
    fn encode(
        value: &Self::Value<'_>,
        buffer: &mut BytesMut,
    ) -> Result<IsNull, Box<dyn Error + Send + Sync>>;
}

macro_rules! builtin_types {
    ($($(#[$attribute:meta])* $marker:ident => ($pg:ident, $oid:literal, $input:ty, $output:ty)),+ $(,)?) => {
        $(
            $(#[$attribute])*
            #[doc = concat!("PostgreSQL `Type::", stringify!($pg), "` marker.")]
            #[doc = ""]
            #[doc = concat!("Bind as `", stringify!($input), "` and decode as `", stringify!($output), "`.")]
            pub struct $marker;

            $(#[$attribute])*
            impl TypeRepr for $marker {
                const PG_TYPE: Type = Type::$pg;
                const PG_TYPE_REF: &'static Type = &Type::$pg;
                const OID: NonZeroU32 = NonZeroU32::new($oid).unwrap();
                type Input<'a> = $input;
                type Output = $output;
            }

            $(#[$attribute])*
            impl ParameterType for $marker {
                const OID: NonZeroU32 = <Self as TypeRepr>::OID;
                type Value<'a> = <Self as TypeRepr>::Input<'a>;

                fn encode(
                    value: &Self::Value<'_>,
                    buffer: &mut BytesMut,
                ) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
                    value.to_sql(&Self::PG_TYPE, buffer)
                }
            }
        )+

        #[cfg(test)]
        #[test]
        fn builtin_type_mappings_use_consistent_oids_and_compatible_codecs() {
            use postgres_types::FromSql;

            $(
                $(#[$attribute])*
                {
                    let pg_type = <$marker as TypeRepr>::PG_TYPE;
                    assert_eq!(<$marker as ParameterType>::OID.get(), pg_type.oid());
                    assert!(<<$marker as ParameterType>::Value<'static> as ToSql>::accepts(&pg_type));
                    assert!(<<$marker as TypeRepr>::Output as FromSql>::accepts(&pg_type));
                }
            )+
        }
    };
}

builtin_types! {
    Bool => (BOOL, 16, bool, bool),
    Int2 => (INT2, 21, i16, i16),
    Int4 => (INT4, 23, i32, i32),
    Int8 => (INT8, 20, i64, i64),
    Float4 => (FLOAT4, 700, f32, f32),
    Float8 => (FLOAT8, 701, f64, f64),
    Text => (TEXT, 25, &'a str, String),
    Bytea => (BYTEA, 17, &'a [u8], Vec<u8>),
    #[cfg(feature = "jiff")]
    Date => (DATE, 1082, jiff::civil::Date, jiff::civil::Date),
    #[cfg(feature = "jiff")]
    Time => (TIME, 1083, jiff::civil::Time, jiff::civil::Time),
    #[cfg(feature = "jiff")]
    Timestamp => (TIMESTAMP, 1114, jiff::civil::DateTime, jiff::civil::DateTime),
    #[cfg(feature = "jiff")]
    Timestamptz => (TIMESTAMPTZ, 1184, jiff::Timestamp, jiff::Timestamp),
    BoolArray => (BOOL_ARRAY, 1000, &'a [bool], Vec<bool>),
    Int2Array => (INT2_ARRAY, 1005, &'a [i16], Vec<i16>),
    Int4Array => (INT4_ARRAY, 1007, &'a [i32], Vec<i32>),
    Int8Array => (INT8_ARRAY, 1016, &'a [i64], Vec<i64>),
    Float4Array => (FLOAT4_ARRAY, 1021, &'a [f32], Vec<f32>),
    Float8Array => (FLOAT8_ARRAY, 1022, &'a [f64], Vec<f64>),
    TextArray => (TEXT_ARRAY, 1009, &'a [&'a str], Vec<String>),
    ByteaArray => (BYTEA_ARRAY, 1001, &'a [&'a [u8]], Vec<Vec<u8>>),
    #[cfg(feature = "jiff")]
    DateArray => (DATE_ARRAY, 1182, &'a [jiff::civil::Date], Vec<jiff::civil::Date>),
    #[cfg(feature = "jiff")]
    TimeArray => (TIME_ARRAY, 1183, &'a [jiff::civil::Time], Vec<jiff::civil::Time>),
    #[cfg(feature = "jiff")]
    TimestampArray => (TIMESTAMP_ARRAY, 1115, &'a [jiff::civil::DateTime], Vec<jiff::civil::DateTime>),
    #[cfg(feature = "jiff")]
    TimestamptzArray => (TIMESTAMPTZ_ARRAY, 1185, &'a [jiff::Timestamp], Vec<jiff::Timestamp>),
}

/// A marker type for an optional value.
pub struct Nullable<T>(PhantomData<fn() -> T>);

impl<T: ParameterType> ParameterType for Nullable<T> {
    const OID: NonZeroU32 = T::OID;
    const FORMAT: Format = T::FORMAT;
    type Value<'a> = Option<T::Value<'a>>;

    fn encode(
        value: &Self::Value<'_>,
        buffer: &mut BytesMut,
    ) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
        match value {
            Some(value) => T::encode(value, buffer),
            None => Ok(IsNull::Yes),
        }
    }
}

impl<T: TypeRepr> TypeRepr for Nullable<T> {
    const PG_TYPE: Type = T::PG_TYPE;
    const PG_TYPE_REF: &'static Type = T::PG_TYPE_REF;
    const OID: NonZeroU32 = T::OID;
    type Input<'a> = Option<T::Input<'a>>;
    type Output = Option<T::Output>;
}

struct Binding<'a, 'value, T: ParameterType>(&'a T::Value<'value>);

impl<T: ParameterType> Bind for Binding<'_, '_, T> {
    fn encode(&self, buffer: &mut BytesMut) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
        T::encode(self.0, buffer)
    }
}

/// A SQL statement's parameter markers in placeholder order.
pub trait ParameterTypes: sealed::Sealed + 'static {
    /// PostgreSQL type OIDs in SQL placeholder order.
    /// The client sends these OIDs when it asks PostgreSQL to parse the statement.
    const OIDS: &'static [u32];

    /// The Rust values accepted for these parameters.
    type Values<'a>: Send + sealed::Encode<Self>;
}

impl ParameterTypes for () {
    const OIDS: &'static [u32] = &[];
    type Values<'a> = ();
}

impl sealed::Sealed for () {}

impl Encode<()> for () {
    fn with_bindings<R>(&self, bind: impl FnOnce(&Bindings<'_>) -> R) -> R {
        bind(&Bindings {
            formats: &[],
            values: &[],
        })
    }
}

const fn bind_formats(formats: &[i16]) -> &[i16] {
    let [first, rest @ ..] = formats else {
        return formats;
    };
    let mut rest = rest;
    while let [format, remaining @ ..] = rest {
        if *format != *first {
            return formats;
        }
        rest = remaining;
    }

    // Bind defaults to text with no format codes and applies a single code to every parameter.
    if *first == 0 {
        &[]
    } else {
        formats.split_at(1).0
    }
}

macro_rules! parameter_tuples {
    (@impl $($marker:ident:$value:ident),+) => {
        impl<$($marker: ParameterType),+> ParameterTypes for ($($marker,)+) {
            const OIDS: &'static [u32] = &[$($marker::OID.get()),+];
            type Values<'a> = ($($marker::Value<'a>,)+);
        }

        impl<$($marker: ParameterType),+> sealed::Sealed for ($($marker,)+) {}

        impl<'a, $($marker: ParameterType),+> Encode<($($marker,)+)>
            for ($($marker::Value<'a>,)+)
        {
            fn with_bindings<R>(&self, bind: impl FnOnce(&Bindings<'_>) -> R) -> R {
                let ($($value,)+) = self;
                bind(&Bindings {
                    formats: const { bind_formats(&[$(const {
                        match $marker::FORMAT {
                            Format::Text => 0,
                            Format::Binary => 1,
                        }
                    }),+]) },
                    values: &[$(&Binding::<$marker>($value)),+],
                })
            }
        }
    };
    (@prefix [$($prefix:ident:$prefix_value:ident),*]) => {};
    (@prefix [$($prefix:ident:$prefix_value:ident),*] $marker:ident:$value:ident $(, $rest:ident:$rest_value:ident)*) => {
        parameter_tuples!(@impl $($prefix:$prefix_value,)* $marker:$value);
        parameter_tuples!(@prefix [$($prefix:$prefix_value,)* $marker:$value] $($rest:$rest_value),*);
    };
    ($($marker:ident:$value:ident),+) => {
        parameter_tuples!(@prefix [] $($marker:$value),+);
    };
}

parameter_tuples!(
    P1:p1, P2:p2, P3:p3, P4:p4, P5:p5, P6:p6, P7:p7, P8:p8, P9:p9, P10:p10, P11:p11, P12:p12,
    P13:p13, P14:p14, P15:p15, P16:p16, P17:p17, P18:p18, P19:p19, P20:p20, P21:p21
);
