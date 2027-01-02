//! PostgreSQL type markers for parameters and result columns.
//!
//! To specify a parameter's PostgreSQL type, call `T::bind(value)` on the type's marker `T`.
//! For example, `Int8::bind(42)` binds `42` as `bigint`.
//!
//! # UUID (`uuid` feature)
//!
//! | PostgreSQL type | Default binding | Marker         | Decodes as   |
//! | --------------- | --------------- | -------------- | ------------ |
//! | `uuid`          | `uuid::Uuid`    | `params::Uuid` | `uuid::Uuid` |
//!
//! # JSON (`serde-json` feature)
//!
//! | PostgreSQL type | Default binding      | Marker          | Decodes as          |
//! | --------------- | -------------------- | --------------- | ------------------- |
//! | `json`          | —                    | `params::Json`  | `serde_json::Value` |
//! | `jsonb`         | `&serde_json::Value` | `params::Jsonb` | `serde_json::Value` |
//!
//! # Time (`time` feature)
//!
//! | PostgreSQL type | Default binding           | Marker                            | Decodes as                |
//! | --------------- | ------------------------- | --------------------------------- | ------------------------- |
//! | `date`          | `time::Date`              | `params::time::Date`              | `time::Date`              |
//! | `time`          | `time::Time`              | `params::time::Time`              | `time::Time`              |
//! | `timestamp`     | `time::PrimitiveDateTime` | `params::time::PrimitiveDateTime` | `time::PrimitiveDateTime` |
//! | `timestamptz`   | `time::OffsetDateTime`    | `params::time::OffsetDateTime`    | `time::OffsetDateTime`    |
//! | `timestamptz`   | `time::UtcDateTime`       | `params::time::UtcDateTime`       | `time::UtcDateTime`       |

mod array;
#[cfg(feature = "jiff")]
mod jiff;
#[cfg(feature = "serde-json")]
mod json;
#[cfg(test)]
mod tests;
#[cfg(feature = "time")]
pub mod time;
#[cfg(feature = "uuid")]
mod uuid;

#[cfg(feature = "serde-json")]
pub use json::{Json, Jsonb};
#[cfg(feature = "uuid")]
pub use uuid::Uuid;

use std::error::Error;
use std::marker::PhantomData;
use std::num::NonZeroU32;

use bytes::BytesMut;
use postgres_types::{Format, IsNull, ToSql, Type};

use crate::wire;

mod sealed {
    use std::num::NonZeroU32;

    use postgres_types::{FromSql, ToSql, Type};

    use super::{BytesMut, Error, IsNull, ParameterType, ParameterTypes};
    use crate::wire;

    pub trait TypeRepr: 'static {
        const PG_TYPE: Type;
        const PG_TYPE_REF: &'static Type;
        const OID: NonZeroU32;
        type Input<'a>: Send + Sync + ToSql + 'a;
        type Output: for<'row> FromSql<'row> + 'static;

        fn decode(index: usize, raw: Option<&[u8]>) -> Result<Self::Output, wire::DecodeError> {
            wire::decode_value(index, Self::PG_TYPE_REF, raw)
        }
    }

    pub trait Param<'a>: Sized + Send + Sync {
        type Marker: ParameterType;

        fn into_value(self) -> <Self::Marker as ParameterType>::Value<'a>;
    }

    /// The wire encoder uses this interface to encode values with different parameter markers.
    pub trait Bind {
        fn encode(&self, buffer: &mut BytesMut) -> Result<IsNull, Box<dyn Error + Send + Sync>>;
    }

    pub struct Bindings<'a> {
        pub formats: &'static [i16],
        pub values: &'a [&'a dyn Bind],
        pub size_hint: usize,
    }

    pub trait Encode<P: ParameterTypes + ?Sized> {
        fn with_bindings<R>(&self, bind: impl FnOnce(&Bindings<'_>) -> R) -> R;
    }

    pub trait Sealed {}
}

use array::ArrayType;
use sealed::{Bind, Param};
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

    /// Binds a value as this PostgreSQL type.
    fn bind<'a>(value: Self::Value<'a>) -> Bound<'a, Self>
    where
        Self: Sized,
    {
        Bound(value)
    }

    /// Appends the value's bytes to `buffer`.
    fn encode(
        value: &Self::Value<'_>,
        buffer: &mut BytesMut,
    ) -> Result<IsNull, Box<dyn Error + Send + Sync>>;

    /// The estimated size of the encoded value in bytes.
    ///
    /// The client uses this hint only to reserve buffer space.
    #[inline]
    fn size_hint(_value: &Self::Value<'_>) -> usize {
        0
    }
}

/// A single parameter with an explicit PostgreSQL type, created by [`ParameterType::bind`].
pub struct Bound<'a, T: ParameterType>(T::Value<'a>);

impl<'a, T: ParameterType> Param<'a> for Bound<'a, T> {
    type Marker = T;

    fn into_value(self) -> T::Value<'a> {
        self.0
    }
}

/// A marker type for a one-dimensional PostgreSQL array of a built-in type.
///
/// Bind as a slice of the element's input type and decode as a `Vec` of its output type.
/// Use `Array<Nullable<T>>` for nullable elements or `Nullable<Array<T>>` for a nullable array.
pub struct Array<T>(PhantomData<fn() -> T>);

impl<T: ArrayType> Array<T> {
    /// Binds a slice as a PostgreSQL array.
    pub fn bind<'a>(values: &'a [T::Input<'a>]) -> Bound<'a, Self> {
        <Self as ParameterType>::bind(values)
    }
}

impl<T: ArrayType> TypeRepr for Array<T> {
    const PG_TYPE: Type = T::ARRAY_TYPE;
    const PG_TYPE_REF: &'static Type = &T::ARRAY_TYPE;
    const OID: NonZeroU32 = T::ARRAY_OID;
    type Input<'a> = &'a [T::Input<'a>];
    type Output = Vec<T::Output>;

    fn decode(index: usize, raw: Option<&[u8]>) -> Result<Self::Output, wire::DecodeError> {
        T::decode_array(index, raw)
    }
}

impl<T: ArrayType> ParameterType for Array<T> {
    const OID: NonZeroU32 = <Self as TypeRepr>::OID;
    type Value<'a> = <Self as TypeRepr>::Input<'a>;

    fn encode(
        value: &Self::Value<'_>,
        buffer: &mut BytesMut,
    ) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
        T::encode_array(value, buffer)
    }
}

impl<'a, T: Param<'a>> Param<'a> for &'a [T]
where
    T::Marker: ArrayType<Input<'a> = T>,
{
    type Marker = Array<T::Marker>;

    fn into_value(self) -> Self {
        self
    }
}

#[cfg(feature = "simd-utf8")]
#[inline]
fn decode_text(index: usize, raw: Option<&[u8]>) -> Result<String, wire::DecodeError> {
    wire::decode_value::<crate::SimdText<'_>>(index, Text::PG_TYPE_REF, raw)
        .map(|text| text.0.to_owned())
}

macro_rules! define_type_markers {
    (@param $marker:ident, $input:ty, false) => {};
    (@param $marker:ident, $input:ty) => {
        impl<'a> Param<'a> for $input {
            type Marker = $marker;

            fn into_value(self) -> Self {
                self
            }
        }
    };
    ($(
        $marker:ident {
            pg_type: $pg:ident,
            oid: $oid:literal,
            input: $input:ty,
            $(infer: $infer:tt,)?
            output: $output:ty,
            size_hint: |$value:pat_param| $size_hint:expr,
            $(
                $(#[$attr:meta])*
                decode: $decode:path,
            )?
        }
    )+) => {
        $(
            #[doc = concat!("PostgreSQL `Type::", stringify!($pg), "` marker.")]
            #[doc = ""]
            #[doc = concat!("Bind as `", stringify!($input), "` and decode as `", stringify!($output), "`.")]
            pub struct $marker;

            impl $marker {
                pub fn bind<'a>(value: $input) -> Bound<'a, Self> {
                    <Self as ParameterType>::bind(value)
                }
            }

            define_type_markers!(@param $marker, $input $(, $infer)?);

            impl TypeRepr for $marker {
                const PG_TYPE: Type = Type::$pg;
                const PG_TYPE_REF: &'static Type = &Type::$pg;
                const OID: NonZeroU32 = NonZeroU32::new($oid).unwrap();
                type Input<'a> = $input;
                type Output = $output;

                $(
                    $(#[$attr])*
                    #[inline]
                    fn decode(index: usize, raw: Option<&[u8]>) -> Result<Self::Output, wire::DecodeError> {
                        $decode(index, raw)
                    }
                )?
            }

            impl ParameterType for $marker {
                const OID: NonZeroU32 = <Self as TypeRepr>::OID;
                type Value<'a> = <Self as TypeRepr>::Input<'a>;

                #[inline]
                fn encode(
                    value: &Self::Value<'_>,
                    buffer: &mut BytesMut,
                ) -> Result<IsNull, Box<dyn Error + Send + Sync>> {
                    value.to_sql(&Self::PG_TYPE, buffer)
                }

                #[inline]
                fn size_hint($value: &Self::Value<'_>) -> usize {
                    $size_hint
                }
            }

            #[cfg(test)]
            pastey::paste! {
                #[test]
                fn [<mapping_ $marker:snake>]() {
                    use $crate::params::{Array, tests::assert_builtin_type_mapping};

                    assert_builtin_type_mapping::<$marker>();
                    assert_builtin_type_mapping::<Array<$marker>>();
                }
            }
        )+
    };
}

use define_type_markers;

self::define_type_markers! {
    Bool {
        pg_type: BOOL,
        oid: 16,
        input: bool,
        output: bool,
        size_hint: |_| 1,
    }
    Int2 {
        pg_type: INT2,
        oid: 21,
        input: i16,
        output: i16,
        size_hint: |_| 2,
    }
    Int4 {
        pg_type: INT4,
        oid: 23,
        input: i32,
        output: i32,
        size_hint: |_| 4,
    }
    Int8 {
        pg_type: INT8,
        oid: 20,
        input: i64,
        output: i64,
        size_hint: |_| 8,
    }
    Float4 {
        pg_type: FLOAT4,
        oid: 700,
        input: f32,
        output: f32,
        size_hint: |_| 4,
    }
    Float8 {
        pg_type: FLOAT8,
        oid: 701,
        input: f64,
        output: f64,
        size_hint: |_| 8,
    }
    Text {
        pg_type: TEXT,
        oid: 25,
        input: &'a str,
        output: String,
        size_hint: |value| value.len(),
        #[cfg(feature = "simd-utf8")]
        decode: decode_text,
    }
    Bytea {
        pg_type: BYTEA,
        oid: 17,
        input: &'a [u8],
        output: Vec<u8>,
        size_hint: |value| value.len(),
    }
}

#[cfg(feature = "jiff")]
self::define_type_markers! {
    Date {
        pg_type: DATE,
        oid: 1082,
        input: ::jiff::civil::Date,
        output: ::jiff::civil::Date,
        size_hint: |_| 4,
    }
    Time {
        pg_type: TIME,
        oid: 1083,
        input: ::jiff::civil::Time,
        output: ::jiff::civil::Time,
        size_hint: |_| 8,
    }
    Timestamp {
        pg_type: TIMESTAMP,
        oid: 1114,
        input: ::jiff::civil::DateTime,
        output: ::jiff::civil::DateTime,
        size_hint: |_| 8,
    }
    Timestamptz {
        pg_type: TIMESTAMPTZ,
        oid: 1184,
        input: ::jiff::Timestamp,
        output: ::jiff::Timestamp,
        size_hint: |_| 8,
        decode: jiff::decode_timestamptz,
    }
}

/// A marker type for an optional value.
pub struct Nullable<T>(PhantomData<fn() -> T>);

impl<T: ParameterType> Nullable<T> {
    /// Binds an optional value, using SQL `NULL` for `None`.
    pub fn bind<'a>(value: Option<T::Value<'a>>) -> Bound<'a, Self> {
        <Self as ParameterType>::bind(value)
    }
}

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

    #[inline]
    fn size_hint(value: &Self::Value<'_>) -> usize {
        value.as_ref().map_or(0, T::size_hint)
    }
}

impl<T: TypeRepr> TypeRepr for Nullable<T> {
    const PG_TYPE: Type = T::PG_TYPE;
    const PG_TYPE_REF: &'static Type = T::PG_TYPE_REF;
    const OID: NonZeroU32 = T::OID;
    type Input<'a> = Option<T::Input<'a>>;
    type Output = Option<T::Output>;

    fn decode(index: usize, raw: Option<&[u8]>) -> Result<Self::Output, wire::DecodeError> {
        raw.map(|bytes| T::decode(index, Some(bytes))).transpose()
    }
}

impl<'a, T: Param<'a>> Param<'a> for Option<T> {
    type Marker = Nullable<T::Marker>;

    fn into_value(self) -> Option<<T::Marker as ParameterType>::Value<'a>> {
        self.map(T::into_value)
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

/// Parameter values in SQL placeholder order.
///
/// The client infers parameter types from the Rust types in the tuple.
/// To specify the PostgreSQL type of a single parameter, call [`ParameterType::bind`] on its marker.
///
/// ```no_run
/// use tinypg::params::{Nullable, Text};
/// use tinypg::{Client, QueryError};
///
/// async fn query(client: &Client) -> Result<(), QueryError> {
///     let ids = [1, 2, 3];
///     let params = (2, ids.as_slice(), Nullable::<Text>::bind(None));
///     let rows = client
///         .query("SELECT $1 = ANY($2), $3 IS NULL", params)
///         .decode_as::<(bool, bool)>()
///         .collect_all()
///         .await?;
///     assert_eq!(rows, [(true, true)]);
///     Ok(())
/// }
/// ```
pub trait Params<'a>: Sized + Send {
    type Types: ParameterTypes;

    /// Returns the values in the same order as the markers in [`Self::Types`].
    fn into_values(self) -> <Self::Types as ParameterTypes>::Values<'a>;
}

impl Params<'_> for () {
    type Types = ();

    fn into_values(self) {}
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
            size_hint: 0,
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
        impl<'a, $($marker: Param<'a>),+> Params<'a> for ($($marker,)+) {
            type Types = ($($marker::Marker,)+);

            fn into_values(self) -> <Self::Types as ParameterTypes>::Values<'a> {
                let ($($value,)+) = self;
                ($($value.into_value(),)+)
            }
        }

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
                    size_hint: 0usize$(.saturating_add($marker::size_hint($value)))+,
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
    P1:p1, P2:p2, P3:p3, P4:p4, P5:p5, P6:p6, P7:p7,
    P8:p8, P9:p9, P10:p10, P11:p11, P12:p12, P13:p13, P14:p14,
    P15:p15, P16:p16, P17:p17, P18:p18, P19:p19, P20:p20, P21:p21,
    P22:p22, P23:p23, P24:p24, P25:p25, P26:p26, P27:p27, P28:p28,
    P29:p29, P30:p30, P31:p31, P32:p32, P33:p33, P34:p34, P35:p35,
    P36:p36, P37:p37, P38:p38, P39:p39, P40:p40, P41:p41, P42:p42
);
