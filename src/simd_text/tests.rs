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
