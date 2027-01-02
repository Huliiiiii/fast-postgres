use postgres_types::{FromSql, ToSql};

use super::{ParameterType, TypeRepr};

pub(super) fn assert_builtin_type_mapping<T: TypeRepr + ParameterType>()
where
    T::Value<'static>: ToSql,
{
    let pg_type = T::PG_TYPE_REF;
    assert_eq!(<T as ParameterType>::OID.get(), pg_type.oid());
    assert!(<T::Value<'static> as ToSql>::accepts(pg_type));
    assert!(<T::Output as FromSql>::accepts(pg_type));
}
