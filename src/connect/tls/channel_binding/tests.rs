use ring::digest;
use spki::AlgorithmIdentifierRef;
use spki::der::{Decode, asn1::AnyRef};

use super::{ID_RSASSA_PSS, binding_digest};

#[test]
fn pss_uses_the_signature_hash_even_when_the_mask_hash_defaults_to_sha1() {
    let sha512 = b"\x30\x0f\xa0\x0d\x30\x0b\x06\x09\x60\x86\x48\x01\x65\x03\x04\x02\x03";
    let signature = AlgorithmIdentifierRef {
        oid: ID_RSASSA_PSS,
        parameters: Some(AnyRef::from_der(sha512).unwrap()),
    };
    assert_eq!(binding_digest(signature), Some(&digest::SHA512));
}

#[test]
fn pss_requires_parameters_but_allows_an_omitted_hash_algorithm() {
    let defaults = AnyRef::from_der(b"\x30\x00").unwrap();
    for (parameters, expected) in [
        (Some(defaults), Some(&digest::SHA256)),
        (None, None),
        (Some(AnyRef::NULL), None),
    ] {
        let signature = AlgorithmIdentifierRef {
            oid: ID_RSASSA_PSS,
            parameters,
        };
        assert_eq!(binding_digest(signature), expected);
    }
}
