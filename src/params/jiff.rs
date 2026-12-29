use super::{Timestamptz, TypeRepr};
use crate::wire;

#[inline]
pub(super) fn decode_timestamptz(
    index: usize,
    raw: Option<&[u8]>,
) -> Result<jiff::Timestamp, wire::DecodeError> {
    const PG_EPOCH_UNIX_MICROS: i64 = 946_684_800_000_000;

    if let Some(raw) = raw
        && let Ok(bytes) = raw.try_into()
        && let Some(micros) = i64::from_be_bytes(bytes).checked_add(PG_EPOCH_UNIX_MICROS)
        && let Ok(timestamp) = jiff::Timestamp::from_microsecond(micros)
    {
        return Ok(timestamp);
    }

    wire::decode_value(index, Timestamptz::PG_TYPE_REF, raw)
}

#[cfg(test)]
mod tests {
    use postgres_types::{FromSql, Type};

    use super::{Timestamptz, TypeRepr};
    use crate::wire;

    #[test]
    fn timestamptz_matches_postgres_types_at_range_limits() {
        let epoch = "2000-01-01T00:00:00Z".parse::<jiff::Timestamp>().unwrap();
        let min = jiff::Timestamp::MIN.as_microsecond() - epoch.as_microsecond();
        let max = jiff::Timestamp::MAX.as_microsecond() - epoch.as_microsecond();

        for micros in [i64::MIN, min - 1, min, -1, max, max + 1, i64::MAX] {
            let raw = micros.to_be_bytes();
            let expected = jiff::Timestamp::from_sql(&Type::TIMESTAMPTZ, &raw)
                .map_err(|_| (wire::DecodeErrorKind::ValueDecode, Some(1)));
            let decoded = Timestamptz::decode(1, Some(&raw))
                .map_err(|error| (error.kind(), error.column_index()));
            assert_eq!(decoded, expected, "{micros} µs");
        }
    }
}
