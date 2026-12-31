//! AWS Signature Version 4, as `signV4` in `lib/storage/s3-client.server.ts` makes it.

use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use crate::js::At;

pub struct Credentials {
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hmac(key: &[u8], data: &str) -> Vec<u8> {
    Hmac::<Sha256>::new_from_slice(key)
        .map(|mac| mac.chain_update(data.as_bytes()).finalize().into_bytes().to_vec())
        .unwrap_or_default()
}

/// RFC 3986: everything but letters, digits and `-_.~`.
pub fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The headers to send: those given, the two of AWS, and `authorization`. `path` and `query` are encoded already, and
/// `headers` have small names, `host` among them.
pub fn sign(
    method: &str,
    path: &str,
    query: &str,
    mut headers: Vec<(String, String)>,
    body: &[u8],
    with: &Credentials,
    now: At,
) -> Vec<(String, String)> {
    let iso = String::from_utf8_lossy(&crate::js::stringify(&now).unwrap_or_default()).into_owned();
    // "2026-01-02T03:04:05.678Z" to 20260102T030405Z.
    let time: String = iso.trim_matches('"').chars().filter(|c| !matches!(c, '-' | ':')).collect();
    let time = format!("{}Z", time.split('.').next().unwrap_or_default());
    let day = time.get(..8).unwrap_or_default().to_owned();
    let scope = format!("{day}/{}/s3/aws4_request", with.region);
    let payload = hex(&Sha256::digest(body));
    headers.push(("x-amz-content-sha256".to_owned(), payload.clone()));
    headers.push(("x-amz-date".to_owned(), time.clone()));
    headers.sort_by(|a, b| a.0.cmp(&b.0));
    let names = headers.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(";");
    let mut canonical = format!("{method}\n{path}\n{query}\n");
    for (name, value) in &headers {
        let value = value.trim().split(' ').filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ");
        canonical.push_str(&format!("{name}:{value}\n"));
    }
    canonical.push_str(&format!("\n{names}\n{payload}"));
    let mut key = hmac(format!("AWS4{}", with.secret_key).as_bytes(), &day);
    for part in [with.region.as_str(), "s3", "aws4_request"] {
        key = hmac(&key, part);
    }
    let text = format!("AWS4-HMAC-SHA256\n{time}\n{scope}\n{}", hex(&Sha256::digest(canonical.as_bytes())));
    let signature = hex(&hmac(&key, &text));
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={names}, Signature={signature}",
        with.access_key
    );
    headers.push(("authorization".to_owned(), authorization));
    headers
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `signV4` of `lib/storage/s3-client.server.ts` says of the same request.
    #[test]
    fn signed_as_node_signs() {
        let with = Credentials { region: "auto".into(), access_key: "AKID".into(), secret_key: "SECRET".into() };
        let headers = vec![("content-type".into(), "image/png".into()), ("host".into(), "s3.example.test:9000".into())];
        let now = At::parse("2026-01-02T03:04:05.678Z").unwrap();
        let signed = sign("PUT", "/bucket/a%20b/%C3%A9.png", "list-type=2&prefix=x%2F", headers, b"hello", &with, now);
        assert_eq!(
            signed.last().map(|(_, value)| value.as_str()),
            Some(
                "AWS4-HMAC-SHA256 Credential=AKID/20260102/auto/s3/aws4_request, SignedHeaders=content-type;host;x-amz-content-sha256;x-amz-date, Signature=0caa283246d695c677f27ec14d1591b4fd75a12e657fea3d9e4cd3926fa4a448"
            )
        );
    }
}
