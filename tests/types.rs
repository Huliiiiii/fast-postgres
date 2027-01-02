#![cfg(feature = "serde-json")]

mod fixtures;

use std::error::Error;
use std::net::TcpStream;

use tinypg::{blocking, params};

fn connect() -> Result<blocking::Client<TcpStream>, Box<dyn Error>> {
    let socket = TcpStream::connect(("127.0.0.1", fixtures::fixture_port()))?;
    Ok(fixtures::startup_config().connect_blocking_on(socket)?)
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn values_bind_as_jsonb_unless_marked_as_json() -> Result<(), Box<dyn Error>> {
    use params::{Array, Json};
    use serde_json::json;

    let mut client = connect()?;
    let value = json!(42);
    let values = [&value];
    let (types,) = client
        .query(
            "SELECT ARRAY[pg_typeof($1), pg_typeof($2), pg_typeof($3), pg_typeof($4)]::text[]",
            (
                &value,
                Json::bind(&value),
                values.as_slice(),
                Array::<Json>::bind(&values),
            ),
        )
        .decode_as::<(Vec<String>,)>()
        .optional()?
        .unwrap();

    assert_eq!(types, ["jsonb", "json", "jsonb[]", "json[]"]);
    Ok(())
}

#[test]
#[ignore = "requires a PostgreSQL fixture"]
fn values_decode_both_json_formats_and_distinguish_sql_null() -> Result<(), Box<dyn Error>> {
    use serde_json::{Value, json};

    let mut client = connect()?;
    let (json_null, sql_null, value, json_array, jsonb_array) = client
        .query(
            "SELECT 'null'::json, NULL::json, '42'::jsonb,
                    ARRAY['null'::json, NULL], ARRAY['null'::jsonb, NULL]",
            (),
        )
        .decode_as::<(
            Option<Value>,
            Option<Value>,
            Value,
            Vec<Option<Value>>,
            Vec<Option<Value>>,
        )>()
        .optional()?
        .unwrap();

    assert_eq!(json_null, Some(Value::Null));
    assert_eq!(sql_null, None);
    assert_eq!(value, json!(42));
    assert_eq!(json_array, [Some(Value::Null), None]);
    assert_eq!(jsonb_array, [Some(Value::Null), None]);
    Ok(())
}
