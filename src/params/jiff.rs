#[cfg(test)]
mod tests;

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
