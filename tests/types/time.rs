use std::error::Error;

use ::time::Time;
use tinypg::{DecodeErrorKind, QueryError};

use crate::blocking;

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn accepts_the_last_microsecond_but_rejects_end_of_day() -> Result<(), Box<dyn Error>> {
    let mut client = blocking::connect()?;
    let last = Time::from_hms_micro(23, 59, 59, 999_999)?;
    let row = client
        .query("SELECT $1", (last,))
        .decode_as::<(Time,)>()
        .optional()?;
    assert_eq!(row, Some((last,)));

    let scalar = client
        .query("SELECT TIME '24:00:00'", ())
        .decode_as::<(Time,)>()
        .collect_all();
    let array = client
        .query("SELECT ARRAY[NULL, TIME '24:00:00']", ())
        .decode_as::<(Vec<Option<Time>>,)>()
        .collect_all();
    for error in [scalar.unwrap_err(), array.unwrap_err()] {
        assert!(matches!(error, QueryError::Decode(e) if e.kind() == DecodeErrorKind::ValueDecode));
    }
    Ok(())
}
