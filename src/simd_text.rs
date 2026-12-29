use std::error::Error;

use postgres_types::{FromSql, Type};

/// Borrowed text that uses SIMD to validate UTF-8 for built-in PostgreSQL string types.
#[derive(Debug)]
pub struct SimdText<'row>(pub &'row str);

impl<'row> FromSql<'row> for SimdText<'row> {
    #[inline]
    fn from_sql(ty: &Type, raw: &'row [u8]) -> Result<Self, Box<dyn Error + Sync + Send>> {
        let text = if matches!(
            *ty,
            Type::VARCHAR | Type::TEXT | Type::BPCHAR | Type::NAME | Type::UNKNOWN
        ) {
            // On failure, use the standard validator to report the byte offset in a std::str::Utf8Error.
            simdutf8::basic::from_utf8(raw).or_else(|_| str::from_utf8(raw))?
        } else {
            <&str as FromSql>::from_sql(ty, raw)?
        };
        Ok(Self(text))
    }

    fn accepts(ty: &Type) -> bool {
        <&str as FromSql>::accepts(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use postgres_types::Kind;

    #[test]
    fn invalid_utf8_preserves_the_standard_error() {
        let mut raw = [b'a'; 256];
        raw[129] = 0xff;

        let error = SimdText::from_sql(&Type::TEXT, &raw).unwrap_err();
        let error = error.downcast_ref::<std::str::Utf8Error>().unwrap();
        assert_eq!(error.valid_up_to(), 129);
    }

    #[test]
    fn ltree_decoding_checks_and_removes_the_version_byte() {
        let ty = Type::new("ltree".into(), 17_000, Kind::Simple, "public".into());

        assert_eq!(
            SimdText::from_sql(&ty, b"\x01root.branch").unwrap().0,
            "root.branch"
        );
        assert!(SimdText::from_sql(&ty, b"\x02root.branch").is_err());
    }
}
