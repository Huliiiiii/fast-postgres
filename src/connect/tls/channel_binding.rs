#[cfg(test)]
mod tests;

use const_oid::{
    ObjectIdentifier,
    db::rfc5912::{
        DSA_WITH_SHA_1, DSA_WITH_SHA_256, ECDSA_WITH_SHA_256, ECDSA_WITH_SHA_384,
        ECDSA_WITH_SHA_512, ID_MD_5, ID_RSASSA_PSS, ID_SHA_1, ID_SHA_256, ID_SHA_384, ID_SHA_512,
        MD_5_WITH_RSA_ENCRYPTION, SHA_1_WITH_RSA_ENCRYPTION, SHA_256_WITH_RSA_ENCRYPTION,
        SHA_384_WITH_RSA_ENCRYPTION, SHA_512_WITH_RSA_ENCRYPTION,
    },
};
use pkcs1::RsaPssParamsOwned;
use ring::digest;
use spki::AlgorithmIdentifierRef;
use spki::der::{Decode, SliceReader, asn1::SequenceRef};

// TODO: Remove this definition when a `const-oid` release includes this OID in `db::rfc5912`.
const ECDSA_WITH_SHA_1: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.2.840.10045.4.1");

fn binding_digest(signature: AlgorithmIdentifierRef<'_>) -> Option<&'static digest::Algorithm> {
    let digest_oid = match signature.oid {
        MD_5_WITH_RSA_ENCRYPTION => ID_MD_5,
        SHA_1_WITH_RSA_ENCRYPTION | DSA_WITH_SHA_1 | ECDSA_WITH_SHA_1 => ID_SHA_1,
        SHA_256_WITH_RSA_ENCRYPTION | DSA_WITH_SHA_256 | ECDSA_WITH_SHA_256 => ID_SHA_256,
        SHA_384_WITH_RSA_ENCRYPTION | ECDSA_WITH_SHA_384 => ID_SHA_384,
        SHA_512_WITH_RSA_ENCRYPTION | ECDSA_WITH_SHA_512 => ID_SHA_512,
        ID_RSASSA_PSS => {
            let params = signature
                .parameters?
                .decode_as::<RsaPssParamsOwned>()
                .ok()?;
            params.hash.oid
        }
        _ => return None,
    };

    match digest_oid {
        // RFC 5929 substitutes SHA-256 for MD5 and SHA-1 signatures.
        ID_MD_5 | ID_SHA_1 | ID_SHA_256 => Some(&digest::SHA256),
        ID_SHA_384 => Some(&digest::SHA384),
        ID_SHA_512 => Some(&digest::SHA512),
        _ => None,
    }
}

// RFC 5929 uses the certificate's signature algorithm to select the hash.
pub(super) fn tls_server_end_point(certificate: &[u8]) -> Option<Vec<u8>> {
    let outer = <&SequenceRef>::from_der(certificate).ok()?;
    let mut reader = SliceReader::new(outer.as_bytes()).ok()?;
    let _tbs = <&SequenceRef>::decode(&mut reader).ok()?;
    let signature = AlgorithmIdentifierRef::decode(&mut reader).ok()?;
    let algorithm = binding_digest(signature)?;

    Some(digest::digest(algorithm, certificate).as_ref().to_vec())
}
