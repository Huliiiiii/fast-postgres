use super::*;
use crate::params::{Encode, Int4};

impl ColumnMeta {
    pub(crate) fn binary(name: &str, ty: &Type) -> Self {
        Self {
            name: name.to_owned(),
            type_oid: ty.oid(),
            format: BINARY_RESULT_FORMAT,
        }
    }
}

pub(crate) fn simple_query(sql: &str) -> Bytes {
    let mut buffer = BytesMut::new();
    frontend::query(sql, &mut buffer).unwrap();
    buffer.freeze()
}

#[test]
fn parameter_status_rejects_invalid_strings_and_trailing_bytes() {
    let cases: [&[u8]; 5] = [
        b"client_encoding",
        b"client_encoding\0UTF8",
        b"application_\xff\0name\0",
        b"application_name\0\xff\0",
        b"client_encoding\0UTF8\0extra\0",
    ];
    for body in cases {
        assert!(
            matches!(
                BackendMessage::decode(b'S', body),
                Err(BackendDecodeError::Protocol(_))
            ),
            "expected a ParameterStatus protocol error for {body:?}"
        );
    }
}

#[test]
fn parameter_status_accepts_the_unicode_alias_for_utf8() {
    assert!(BackendMessage::decode(b'S', b"client_encoding\0UNICODE\0").is_ok());
}

#[test]
fn parse_and_bind_enforce_the_limit_on_the_complete_message() {
    let max_bytes = 0x3fff_ffff;
    assert!(check_parse_length(1, max_bytes - 14, 1).is_ok());
    let bind_error = <_ as Encode<(Int4, Int4)>>::with_bindings(&(0, 0), |params| {
        let cases: &[(&[i16], usize)] = &[(&[], 23), (&[1], 25), (&[0, 1], 27)];
        for &(formats, overhead) in cases {
            let bindings = Bindings { formats, ..*params };
            assert_eq!(
                bind_value_budget(max_bytes - overhead, &bindings).unwrap(),
                0
            );
        }
        bind_value_budget(max_bytes - 24, params).unwrap_err()
    });

    for (error, expected_message) in [
        (
            check_parse_length(1, max_bytes - 13, 1).unwrap_err(),
            "Parse",
        ),
        (bind_error, "Bind"),
    ] {
        assert!(matches!(
            error,
            SubmitError::MessageTooLarge { message, max_bytes: limit }
                if message == expected_message && limit == max_bytes
        ));
    }
}

#[test]
fn error_response_preserves_optional_diagnostics() {
    let (error, _) =
        parse_error(b"C42703\0Mfailure\0Ddetail\0Hhint\0P12\0p7\0sapp\0titems\0cprice\0\0")
            .unwrap();
    assert_eq!(error.detail(), Some("detail"));
    assert_eq!(error.hint(), Some("hint"));
    assert_eq!(error.position(), Some(12));
    assert_eq!(error.schema(), Some("app"));
    assert_eq!(error.table(), Some("items"));
    assert_eq!(error.column(), Some("price"));
    assert_eq!(error.constraint(), None);
}

#[test]
fn error_response_rejects_malformed_fields_and_framing() {
    let cases: &[&[u8]] = &[
        b"C42601\0Mfailure\0P0\0\0",
        b"C42601\0Mfailure\0Pabc\0\0",
        b"Mfailure\0\0",
        b"C42601\0\0",
        b"C42601\0Mfailure\0",
        b"C42601\0Mfailure",
        b"C42601\0Mfailure\0\0extra",
        b"C\0Mfailure\0\0",
        b"C4260\0Mfailure\0\0",
        b"C426010\0Mfailure\0\0",
        b"Cp0001\0Mfailure\0\0",
        b"CP000!\0Mfailure\0\0",
        b"C\xff0001\0Mfailure\0\0",
    ];
    for body in cases {
        assert!(
            matches!(
                BackendMessage::decode(b'E', body),
                Err(BackendDecodeError::Protocol(_))
            ),
            "expected an ErrorResponse protocol error for {body:?}"
        );
    }
}
