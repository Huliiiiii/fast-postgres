#[cfg(test)]
mod tests;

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
