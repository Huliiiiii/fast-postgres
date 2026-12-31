use postgres_types::{FromSql, ToSql};

use super::{Array, ParameterType, TypeRepr};

fn assert_builtin_type_mapping<T: TypeRepr + ParameterType>()
where
    T::Value<'static>: ToSql,
{
    let pg_type = T::PG_TYPE_REF;
    assert_eq!(<T as ParameterType>::OID.get(), pg_type.oid());
    assert!(<T::Value<'static> as ToSql>::accepts(pg_type));
    assert!(<T::Output as FromSql>::accepts(pg_type));
}

macro_rules! test_mappings {
    ($($marker:ident $metadata:tt)+) => {
        $(
            pastey::paste! {
                #[test]
                fn [<mapping_ $marker:snake>]() {
                    assert_builtin_type_mapping::<super::$marker>();
                    assert_builtin_type_mapping::<Array<super::$marker>>();
                }
            }
        )+
    };
}

super::for_each_builtin_type!(test_mappings);
