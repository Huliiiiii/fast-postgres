use std::error::Error;
use std::marker::PhantomData;
use std::num::NonZeroU32;

use bytes::BytesMut;
use postgres_types::{Format, IsNull, ToSql, Type};

mod sealed {
    use super::{BytesMut, Error, IsNull, ParameterTypes};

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
pub(crate) use sealed::{Bindings, Encode};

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

macro_rules! parameter_types {
    ($($marker:ident => ($pg:ident, $oid:literal, $value:ty)),+ $(,)?) => {
        $(
            #[doc = concat!("Parameter marker for `Type::", stringify!($pg), "` with Rust values of type `", stringify!($value), "`.")]
            pub struct $marker;

            impl ParameterType for $marker {
                const OID: NonZeroU32 = NonZeroU32::new($oid).unwrap();
                type Value<'a> = $value;

                fn encode(
                    value: &Self::Value<'_>,
                    buffer: &mut BytesMut,
                ) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
                    value.to_sql(&Type::$pg, buffer)
                }
            }
        )+

        #[cfg(test)]
        #[test]
        fn builtin_parameters_use_the_types_their_values_encode() {
            $(
                assert_eq!($marker::OID.get(), Type::$pg.oid());
                assert!(<<$marker as ParameterType>::Value<'static> as ToSql>::accepts(&Type::$pg));
            )+
        }
    };
}

parameter_types! {
    Bool => (BOOL, 16, bool),
    Int2 => (INT2, 21, i16),
    Int4 => (INT4, 23, i32),
    Int8 => (INT8, 20, i64),
    Float4 => (FLOAT4, 700, f32),
    Float8 => (FLOAT8, 701, f64),
    Text => (TEXT, 25, &'a str),
    Bytea => (BYTEA, 17, &'a [u8]),
    BoolArray => (BOOL_ARRAY, 1000, &'a [bool]),
    Int2Array => (INT2_ARRAY, 1005, &'a [i16]),
    Int4Array => (INT4_ARRAY, 1007, &'a [i32]),
    Int8Array => (INT8_ARRAY, 1016, &'a [i64]),
    Float4Array => (FLOAT4_ARRAY, 1021, &'a [f32]),
    Float8Array => (FLOAT8_ARRAY, 1022, &'a [f64]),
    TextArray => (TEXT_ARRAY, 1009, &'a [&'a str]),
    ByteaArray => (BYTEA_ARRAY, 1001, &'a [&'a [u8]]),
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
