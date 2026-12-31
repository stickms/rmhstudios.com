//! What `@simplewebauthn/server` checks of a passkey's answer, as `@better-auth/passkey` calls it: the user must be
//! present and need not be verified (`requireUserVerification` is false), and every algorithm the library lists.
//!
//! Where this differs it refuses more and never less: of the attestation statements only `none` and `packed` without a
//! certificate are read (the site asks for `none`, which is what a browser then sends), P-521 and RSA with SHA-1 have
//! nothing to verify them with, and bytes must be written the one canonical way.

use base64::Engine;
use base64::alphabet::URL_SAFE;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, STANDARD};
use base64::engine::{DecodePaddingMode, general_purpose::URL_SAFE_NO_PAD};
use ciborium::Value;
use p256::ecdsa::signature::hazmat::PrehashVerifier;
use sha2::{Digest, Sha256, Sha384, Sha512};

use crate::js::Json;

/// `supportedCOSEAlgorithmIdentifiers`: what a new key may be.
const SUPPORTED: [i128; 10] = [-8, -7, -36, -37, -38, -39, -257, -258, -259, -65535];

/// `COSEALG`: what `isCOSEAlg` knows.
const KNOWN: [i128; 12] = [-7, -8, -35, -36, -37, -38, -39, -47, -257, -258, -259, -65535];

/// Why an answer was refused: the library throws.
#[derive(Debug, PartialEq, Eq)]
pub struct Bad(pub &'static str);

fn need<T>(value: Option<T>, why: &'static str) -> Result<T, Bad> {
    value.ok_or(Bad(why))
}

fn ensure(holds: bool, why: &'static str) -> Result<(), Bad> {
    if holds { Ok(()) } else { Err(Bad(why)) }
}

/// A value JavaScript takes for one.
fn truthy(value: &Json) -> bool {
    !value.is_null() && value.as_bool() != Some(false) && value.as_str() != Some("") && value.as_f64() != Some(0.0)
}

/// `isoBase64URL.toBuffer`, with or without its padding.
pub fn from_base64url(text: &str) -> Option<Vec<u8>> {
    const ENGINE: GeneralPurpose = GeneralPurpose::new(
        &URL_SAFE,
        GeneralPurposeConfig::new()
            .with_decode_padding_mode(DecodePaddingMode::Indifferent)
            .with_decode_allow_trailing_bits(true),
    );
    ENGINE.decode(text).ok()
}

pub fn base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// `clientDataJSON` as it was sent, and what it says.
pub fn client_data(encoded: &str) -> Option<(Vec<u8>, Json)> {
    let bytes = from_base64url(encoded)?;
    // `TextDecoder` takes a byte order mark away.
    let text = String::from_utf8_lossy(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).into_owned();
    let data = Json::parse(text.as_bytes())?;
    Some((bytes, data))
}

/// What this site expects of a ceremony.
pub struct Expected<'a> {
    pub challenge: &'a str,
    pub origins: &'a [String],
    pub rp_id: &'a str,
}

/// The checks that registration and sign-in share. The answer is the parts of `response.response` and the hash of
/// `clientDataJSON`.
fn ceremony<'a>(
    response: &'a Json,
    kind: &str,
    binding: [&str; 3],
    expected: &Expected,
) -> Result<(&'a Json, [u8; 32]), Bad> {
    let id = need(response.get("id").and_then(Json::as_str).filter(|id| !id.is_empty()), "Missing credential ID")?;
    ensure(response.get("rawId").and_then(Json::as_str) == Some(id), "Credential ID was not base64url-encoded")?;
    ensure(response.get("type").and_then(Json::as_str) == Some("public-key"), "Unexpected credential type")?;
    let inner = need(response.get("response"), "Credential missing response")?;
    let encoded = need(inner.get("clientDataJSON").and_then(Json::as_str), "clientDataJSON was not a string")?;
    let (bytes, data) = need(client_data(encoded), "clientDataJSON could not be read")?;
    ensure(data.get("type").and_then(Json::as_str) == Some(kind), "Unexpected response type")?;
    ensure(data.get("challenge").and_then(Json::as_str) == Some(expected.challenge), "Unexpected challenge")?;
    let origin = data.get("origin").and_then(Json::as_str);
    ensure(origin.is_some_and(|origin| expected.origins.iter().any(|one| one == origin)), "Unexpected origin")?;
    if let Some(token) = data.get("tokenBinding").filter(|token| truthy(token)) {
        let status = token.get("status").and_then(Json::as_str);
        ensure(status.is_some_and(|status| binding.contains(&status)), "Unexpected tokenBinding status")?;
    }
    Ok((inner, Sha256::digest(&bytes).into()))
}

/* ── CBOR ───────────────────────────────────────────────────────────────── */

fn no_key_twice(value: &Value) -> bool {
    match value {
        Value::Map(map) => map
            .iter()
            .enumerate()
            .all(|(at, (key, value))| !map[..at].iter().any(|(known, _)| known == key) && no_key_twice(value)),
        Value::Array(list) => list.iter().all(no_key_twice),
        Value::Tag(_, value) => no_key_twice(value),
        _ => true,
    }
}

/// `isoCBOR.decodeFirst`: the first item, and how many bytes it is.
fn first(bytes: &[u8]) -> Result<(Value, usize), Bad> {
    let mut rest = bytes;
    let value: Value = ciborium::de::from_reader(&mut rest).map_err(|_| Bad("not CBOR"))?;
    ensure(no_key_twice(&value), "a key stands twice")?;
    Ok((value, bytes.len() - rest.len()))
}

/// The first item, written as it would be written again, so that its length is what the library reckons with.
fn canonical(bytes: &[u8]) -> Result<(Value, &[u8]), Bad> {
    let (value, length) = first(bytes)?;
    let mut again = Vec::new();
    ciborium::ser::into_writer(&value, &mut again).map_err(|_| Bad("not CBOR"))?;
    ensure(again == bytes[..length], "CBOR that is not written the canonical way")?;
    Ok((value, &bytes[..length]))
}

fn at(map: &Value, key: i128) -> Option<&Value> {
    let map = map.as_map()?;
    map.iter().find(|(known, _)| known.as_integer().map(i128::from) == Some(key)).map(|(_, value)| value)
}

fn under<'a>(map: &'a Value, key: &str) -> Option<&'a Value> {
    let map = map.as_map()?;
    map.iter().find(|(known, _)| known.as_text() == Some(key)).map(|(_, value)| value)
}

fn integer(value: Option<&Value>) -> Option<i128> {
    value.and_then(Value::as_integer).map(i128::from)
}

fn bytes_at(map: &Value, key: i128) -> Option<&[u8]> {
    at(map, key).and_then(Value::as_bytes).map(Vec::as_slice)
}

/* ── Authenticator data ─────────────────────────────────────────────────── */

const UP: u8 = 1;
const BE: u8 = 1 << 3;
const BS: u8 = 1 << 4;
const AT: u8 = 1 << 6;
const ED: u8 = 1 << 7;

struct Attested {
    aaguid: [u8; 16],
    id: Vec<u8>,
    /// The COSE key as it is stored.
    key: Vec<u8>,
}

struct Data {
    rp_id_hash: [u8; 32],
    flags: u8,
    counter: u32,
    attested: Option<Attested>,
}

/// `parseAuthenticatorData`.
fn authenticator_data(bytes: &[u8]) -> Result<Data, Bad> {
    ensure(bytes.len() >= 37, "Authenticator data was too short")?;
    let rp_id_hash = need(bytes[..32].try_into().ok(), "short")?;
    let flags = bytes[32];
    let counter = u32::from_be_bytes(need(bytes[33..37].try_into().ok(), "short")?);
    let mut rest = &bytes[37..];
    let mut attested = None;
    if flags & AT != 0 {
        ensure(rest.len() >= 18, "Authenticator data was too short")?;
        let aaguid = need(rest[..16].try_into().ok(), "short")?;
        let length = usize::from(u16::from_be_bytes([rest[16], rest[17]]));
        rest = &rest[18..];
        ensure(rest.len() >= length, "Authenticator data was too short")?;
        let id = rest[..length].to_vec();
        rest = &rest[length..];
        // Firefox 117 said "three pairs" before an EdDSA key of four, which the library puts right.
        const BAD_EDDSA: &[u8] = b"\xa3\x01\x63OKP\x03\x27\x20\x67Ed25519";
        let mut whole = rest.to_vec();
        if whole.starts_with(BAD_EDDSA) {
            whole[0] = 0xa4;
        }
        let key = canonical(&whole)?.1.to_vec();
        rest = &rest[key.len()..];
        attested = Some(Attested { aaguid, id, key });
    }
    if flags & ED != 0 {
        let (extensions, written) = canonical(rest)?;
        ensure(extensions.is_map(), "Error decoding authenticator extensions")?;
        rest = &rest[written.len()..];
    }
    ensure(rest.is_empty(), "Leftover bytes detected while parsing authenticator data")?;
    Ok(Data { rp_id_hash, flags, counter, attested })
}

/// `parseBackupFlags`: what kind of device, and whether the key is copied elsewhere.
fn backup(flags: u8) -> Result<(&'static str, bool), Bad> {
    let backed_up = flags & BS != 0;
    if flags & BE != 0 {
        return Ok(("multiDevice", backed_up));
    }
    ensure(!backed_up, "Single-device credential indicated that it was backed up")?;
    Ok(("singleDevice", false))
}

/// `matchExpectedRPID` and the user's presence.
fn of_this_site(data: &Data, expected: &Expected) -> Result<(), Bad> {
    ensure(data.rp_id_hash[..] == Sha256::digest(expected.rp_id.as_bytes())[..], "Unexpected RP ID hash")?;
    ensure(data.flags & UP != 0, "User presence was required, but user was not present")
}

/* ── Signatures ─────────────────────────────────────────────────────────── */

/// `mapCoseAlgToWebCryptoAlg`: the bytes of the hash.
fn hash_of(alg: i128) -> Result<usize, Bad> {
    match alg {
        -65535 => Ok(20),
        -7 | -37 | -257 => Ok(32),
        -35 | -38 | -258 => Ok(48),
        -36 | -39 | -259 | -8 => Ok(64),
        _ => Err(Bad("Could not map COSE alg value")),
    }
}

fn digest(length: usize, data: &[u8]) -> Result<Vec<u8>, Bad> {
    Ok(match length {
        32 => Sha256::digest(data).to_vec(),
        48 => Sha384::digest(data).to_vec(),
        64 => Sha512::digest(data).to_vec(),
        _ => return Err(Bad("SHA-1 is not verified")),
    })
}

/// A field element from a DER `INTEGER`'s bytes (`toNormalizedBytes`).
fn component(bytes: &[u8], length: usize) -> Result<Vec<u8>, Bad> {
    if bytes.len() <= length {
        let mut whole = vec![0; length - bytes.len()];
        whole.extend_from_slice(bytes);
        return Ok(whole);
    }
    ensure(bytes.len() == length + 1 && bytes[0] == 0 && bytes[1] & 0x80 != 0, "Invalid signature component length")?;
    Ok(bytes[1..].to_vec())
}

/// `SEQUENCE { r INTEGER, s INTEGER }` and nothing more, as `r || s` (`unwrapEC2Signature`).
fn unwrap_ecdsa(signature: &[u8], length: usize) -> Result<Vec<u8>, Bad> {
    fn item(bytes: &[u8], tag: u8) -> Result<(&[u8], &[u8]), Bad> {
        ensure(bytes.len() >= 2 && bytes[0] == tag, "not a DER signature")?;
        let (size, start) = match bytes[1] {
            size @ 0..=0x7f => (usize::from(size), 2),
            0x81 if bytes.len() >= 3 && bytes[2] >= 0x80 => (usize::from(bytes[2]), 3),
            _ => return Err(Bad("not a DER signature")),
        };
        ensure(bytes.len() >= start + size, "not a DER signature")?;
        Ok((&bytes[start..start + size], &bytes[start + size..]))
    }
    let (body, rest) = item(signature, 0x30)?;
    ensure(rest.is_empty(), "not a DER signature")?;
    let (r, rest) = item(body, 0x02)?;
    let (s, rest) = item(rest, 0x02)?;
    ensure(rest.is_empty() && !r.is_empty() && !s.is_empty(), "not a DER signature")?;
    Ok([component(r, length)?, component(s, length)?].concat())
}

/// `verifySignature` under a COSE key. `hash`: what an attestation statement names instead of the key's own.
fn verify(key: &[u8], signature: &[u8], data: &[u8], hash: Option<i128>) -> Result<bool, Bad> {
    let (key, _) = first(key)?;
    let alg = integer(at(&key, 3)).filter(|alg| *alg != 0);
    match integer(at(&key, 1)) {
        // EC2
        Some(2) => {
            let curve = integer(at(&key, -1));
            let length = match curve {
                Some(1) => 32,
                Some(2) => 48,
                _ => return Err(Bad("Unexpected COSE crv value (EC2)")),
            };
            let signature = unwrap_ecdsa(signature, length)?;
            let alg = need(alg, "Public key was missing alg (EC2)")?;
            let x = need(bytes_at(&key, -2).filter(|x| x.len() == length), "Public key was missing x (EC2)")?;
            let y = need(bytes_at(&key, -3).filter(|y| y.len() == length), "Public key was missing y (EC2)")?;
            let point = [&[4u8], x, y].concat();
            let mut size = hash_of(alg)?;
            if let Some(hash) = hash {
                size = hash_of(hash)?;
            }
            let hashed = digest(size, data)?;
            if length == 32 {
                let key = p256::ecdsa::VerifyingKey::from_sec1_bytes(&point).map_err(|_| Bad("no such point"))?;
                Ok(p256::ecdsa::Signature::from_slice(&signature)
                    .is_ok_and(|signature| key.verify_prehash(&hashed, &signature).is_ok()))
            } else {
                let key = p384::ecdsa::VerifyingKey::from_sec1_bytes(&point).map_err(|_| Bad("no such point"))?;
                // A hash of less than half the field is not taken for this curve.
                Ok(p384::ecdsa::Signature::from_slice(&signature)
                    .is_ok_and(|signature| key.verify_prehash(&hashed, &signature).is_ok()))
            }
        }
        // RSA
        Some(3) => {
            let alg = need(alg.filter(|alg| KNOWN.contains(alg)), "Public key had invalid alg (RSA)")?;
            let n = need(bytes_at(&key, -1), "Public key was missing n (RSA)")?;
            let e = need(bytes_at(&key, -2), "Public key was missing e (RSA)")?;
            let pss = match alg {
                -37 | -38 | -39 => true,
                -257 | -258 | -259 => false,
                _ => return Err(Bad("Unexpected RSA key algorithm")),
            };
            let mut size = hash_of(alg)?;
            if let Some(hash) = hash {
                size = hash_of(hash)?;
            }
            let number = rsa::BoxedUint::from_be_slice_vartime;
            let key = rsa::PublicKey::new(number(n), number(e)).map_err(|_| Bad("no RSA key"))?;
            let hashed = digest(size, data)?;
            let done = match (pss, size) {
                (false, 32) => key.verify(rsa::Pkcs1v15Sign::new::<Sha256>(), &hashed, signature),
                (false, 48) => key.verify(rsa::Pkcs1v15Sign::new::<Sha384>(), &hashed, signature),
                (false, _) => key.verify(rsa::Pkcs1v15Sign::new::<Sha512>(), &hashed, signature),
                (true, 32) => key.verify(rsa::Pss::<Sha256>::new(), &hashed, signature),
                (true, 48) => key.verify(rsa::Pss::<Sha384>::new(), &hashed, signature),
                (true, _) => key.verify(rsa::Pss::<Sha512>::new(), &hashed, signature),
            };
            Ok(done.is_ok())
        }
        // OKP
        Some(1) => {
            ensure(alg.is_some_and(|alg| KNOWN.contains(&alg)), "Public key had invalid alg (OKP)")?;
            ensure(integer(at(&key, -1)) == Some(6), "Unexpected COSE crv value (OKP)")?;
            let x: [u8; 32] =
                need(bytes_at(&key, -2).and_then(|x| x.try_into().ok()), "Public key was missing x (OKP)")?;
            let key = ed25519_dalek::VerifyingKey::from_bytes(&x).map_err(|_| Bad("no such point"))?;
            Ok(ed25519_dalek::Signature::from_slice(signature)
                .is_ok_and(|signature| key.verify_strict(data, &signature).is_ok()))
        }
        _ => Err(Bad("Signature verification with public key of this kty is not supported")),
    }
}

/* ── Registration ───────────────────────────────────────────────────────── */

#[derive(Debug)]
pub struct Registered {
    /// base64url, as `credentialID` keeps it.
    pub id: String,
    /// base64, as `publicKey` keeps it.
    pub public_key: String,
    pub counter: u32,
    /// As a UUID is written.
    pub aaguid: String,
    pub device_type: &'static str,
    pub backed_up: bool,
}

/// `verifyRegistrationResponse`.
pub fn register(response: &Json, expected: &Expected) -> Result<Registered, Bad> {
    let (inner, client_hash) =
        ceremony(response, "webauthn.create", ["present", "supported", "not-supported"], expected)?;
    let object = need(inner.get("attestationObject").and_then(Json::as_str), "no attestationObject")?;
    let object = need(from_base64url(object), "no attestationObject")?;
    let (object, _) = first(&object)?;
    let format = need(under(&object, "fmt").and_then(Value::as_text), "no fmt")?;
    let auth_data = need(under(&object, "authData").and_then(Value::as_bytes), "no authData")?;
    let statement = need(under(&object, "attStmt").filter(|value| value.is_map()), "no attStmt")?;

    let data = authenticator_data(auth_data)?;
    of_this_site(&data, expected)?;
    let attested = need(data.attested, "No credential ID was provided by authenticator")?;
    let (key, _) = first(&attested.key)?;
    let alg = need(integer(at(&key, 3)), "Credential public key was missing numeric alg")?;
    ensure(SUPPORTED.contains(&alg), "Unexpected public key alg")?;

    match format {
        "none" => ensure(statement.as_map().is_some_and(Vec::is_empty), "None attestation had unexpected statement")?,
        // Self attestation: signed by the new key itself. A certificate chain is not read here.
        "packed" => {
            ensure(under(statement, "x5c").is_none(), "Attestation certificates are not verified")?;
            let signature = need(under(statement, "sig").and_then(Value::as_bytes), "No attestation signature")?;
            let claimed = integer(under(statement, "alg")).filter(|alg| KNOWN.contains(alg));
            let claimed = need(claimed, "Attestation statement contained invalid alg")?;
            let signed = [auth_data.as_slice(), &client_hash].concat();
            ensure(verify(&attested.key, signature, &signed, Some(claimed))?, "Attestation signature does not hold")?;
        }
        _ => return Err(Bad("Unsupported Attestation Format")),
    }

    let (device_type, backed_up) = backup(data.flags)?;
    let hex = super::secrets::hex(&attested.aaguid);
    Ok(Registered {
        id: base64url(&attested.id),
        public_key: STANDARD.encode(&attested.key),
        counter: data.counter,
        aaguid: format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]),
        device_type,
        backed_up,
    })
}

/* ── Sign-in ────────────────────────────────────────────────────────────── */

/// `verifyAuthenticationResponse`: the new counter, or None for a signature that does not hold (`verified: false`).
/// `public_key` and `counter`: what the row has.
pub fn authenticate(response: &Json, expected: &Expected, public_key: &str, counter: i64) -> Result<Option<u32>, Bad> {
    let (inner, client_hash) = ceremony(response, "webauthn.get", ["present", "supported", "notSupported"], expected)?;
    let decoded = |name: &str| inner.get(name).and_then(Json::as_str).and_then(from_base64url);
    let auth_data = need(decoded("authenticatorData"), "authenticatorData was not a base64url string")?;
    let signature = need(decoded("signature"), "signature was not a base64url string")?;
    let handle = inner.get("userHandle").filter(|handle| truthy(handle));
    ensure(handle.is_none_or(|handle| handle.as_str().is_some()), "userHandle was not a string")?;

    let data = authenticator_data(&auth_data)?;
    of_this_site(&data, expected)?;
    let new = i64::from(data.counter);
    // One of the two counts, and it has not gone up: another copy of the authenticator.
    ensure(!((new > 0 || counter > 0) && new <= counter), "Response counter value was lower than expected")?;
    backup(data.flags)?;

    let key = need(STANDARD.decode(public_key).ok(), "the stored key could not be read")?;
    let signed = [auth_data.as_slice(), &client_hash].concat();
    Ok(verify(&key, &signature, &signed, None)?.then_some(data.counter))
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::Signer;

    use super::*;

    const ORIGIN: &str = "https://example.test";

    fn written(value: &Value) -> Vec<u8> {
        let mut bytes = Vec::new();
        ciborium::ser::into_writer(value, &mut bytes).unwrap();
        bytes
    }

    fn number(value: i64) -> Value {
        Value::Integer(value.into())
    }

    fn ed25519() -> (ed25519_dalek::SigningKey, Vec<u8>) {
        let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]);
        let cose = Value::Map(vec![
            (number(1), number(1)),
            (number(3), number(-8)),
            (number(-1), number(6)),
            (number(-2), Value::Bytes(key.verifying_key().to_bytes().to_vec())),
        ]);
        (key, written(&cose))
    }

    fn auth_data(flags: u8, counter: u32, attested: Option<&[u8]>) -> Vec<u8> {
        let mut data = Sha256::digest(b"example.test").to_vec();
        data.push(flags);
        data.extend_from_slice(&counter.to_be_bytes());
        if let Some(cose) = attested {
            data.extend_from_slice(&[0; 16]);
            data.extend_from_slice(&[0, 2, 9, 9]);
            data.extend_from_slice(cose);
        }
        data
    }

    fn client(kind: &str) -> String {
        base64url(format!(r#"{{"type":"{kind}","challenge":"abc","origin":"{ORIGIN}"}}"#).as_bytes())
    }

    fn answer(fields: &str) -> Json {
        let text = format!(r#"{{"id":"CQk","rawId":"CQk","type":"public-key","response":{{{fields}}}}}"#);
        Json::parse(text.as_bytes()).unwrap()
    }

    fn expected(origins: &[String]) -> Expected<'_> {
        Expected { challenge: "abc", origins, rp_id: "example.test" }
    }

    fn attestation(format: &str, statement: Vec<(Value, Value)>, data: Vec<u8>) -> Json {
        let object = Value::Map(vec![
            (Value::Text("fmt".into()), Value::Text(format.into())),
            (Value::Text("attStmt".into()), Value::Map(statement)),
            (Value::Text("authData".into()), Value::Bytes(data)),
        ]);
        let client = client("webauthn.create");
        answer(&format!(r#""clientDataJSON":"{client}","attestationObject":"{}""#, base64url(&written(&object))))
    }

    #[test]
    fn a_new_key_is_taken_without_a_statement_or_with_its_own() {
        let (key, cose) = ed25519();
        let origins = [ORIGIN.to_owned()];
        let data = auth_data(UP | AT, 0, Some(&cose));
        let none = attestation("none", Vec::new(), data.clone());
        let done = register(&none, &expected(&origins)).unwrap();
        assert_eq!((done.id.as_str(), done.device_type, done.backed_up), ("CQk", "singleDevice", false));
        assert_eq!(done.public_key, STANDARD.encode(&cose));
        assert_eq!(done.aaguid, "00000000-0000-0000-0000-000000000000");

        let hash = Sha256::digest(from_base64url(&client("webauthn.create")).unwrap());
        let signature = key.sign(&[data.as_slice(), &hash].concat()).to_bytes().to_vec();
        let statement = |signature: Vec<u8>| {
            vec![
                (Value::Text("alg".into()), number(-8)),
                (Value::Text("sig".into()), Value::Bytes(signature)),
            ]
        };
        register(&attestation("packed", statement(signature.clone()), data.clone()), &expected(&origins)).unwrap();
        let mut wrong = signature;
        wrong[0] ^= 1;
        assert!(register(&attestation("packed", statement(wrong), data.clone()), &expected(&origins)).is_err());
        for format in ["fido-u2f", "tpm", "apple", "android-key", "android-safetynet", "made-up"] {
            assert!(register(&attestation(format, Vec::new(), data.clone()), &expected(&origins)).is_err(), "{format}");
        }
        for flags in [AT, UP | AT | BS, UP] {
            let data = auth_data(flags, 0, (flags & AT != 0).then_some(cose.as_slice()));
            assert!(register(&attestation("none", Vec::new(), data), &expected(&origins)).is_err(), "{flags}");
        }
        assert!(register(&none, &expected(&["https://evil.test".to_owned()])).is_err());
    }

    #[test]
    fn a_sign_in_needs_the_signature_and_a_counter_that_went_up() {
        let (key, cose) = ed25519();
        let origins = [ORIGIN.to_owned()];
        let public_key = STANDARD.encode(&cose);
        let sign_in = |counter: u32, flip: u8| {
            let data = auth_data(UP, counter, None);
            let client = client("webauthn.get");
            let hash = Sha256::digest(from_base64url(&client).unwrap());
            let mut signature = key.sign(&[data.as_slice(), &hash].concat()).to_bytes().to_vec();
            signature[0] ^= flip;
            answer(&format!(
                r#""clientDataJSON":"{client}","authenticatorData":"{}","signature":"{}""#,
                base64url(&data),
                base64url(&signature)
            ))
        };
        let check = |response: &Json, counter| authenticate(response, &expected(&origins), &public_key, counter);
        assert_eq!(check(&sign_in(0, 0), 0), Ok(Some(0)));
        assert_eq!(check(&sign_in(5, 0), 4), Ok(Some(5)));
        assert_eq!(check(&sign_in(5, 1), 4), Ok(None));
        assert!(check(&sign_in(5, 0), 5).is_err());
        assert!(check(&sign_in(0, 0), 5).is_err());
    }

    #[test]
    fn a_signature_is_der_and_nothing_more() {
        let good = [0x30, 6, 2, 1, 1, 2, 1, 2];
        assert_eq!(unwrap_ecdsa(&good, 2).unwrap(), [0, 1, 0, 2]);
        assert!(unwrap_ecdsa(&[0x30, 6, 2, 1, 1, 2, 1, 2, 0], 2).is_err());
        assert!(unwrap_ecdsa(&[0x31, 6, 2, 1, 1, 2, 1, 2], 2).is_err());
        assert!(component(&[1, 2, 3], 2).is_err());
        assert_eq!(component(&[0, 0x80, 0], 2).unwrap(), [0x80, 0]);
    }
}
