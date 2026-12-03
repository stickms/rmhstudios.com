//! Stream tokens for private WebSocket channels, verified exactly as `lib/exchange/stream-token.server.ts`
//! mints them:
//!   token   = base64url(payload) + "." + base64url(HMAC-SHA256(key = secret, msg = base64url(payload)))
//!   payload = UTF-8 JSON `{"userId":"<id>","exp":<unix seconds>}`; base64url without padding; valid while now < exp.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use hmac::{Hmac, Mac};
use sha2::Sha256;

/// Constant-time equality for secrets.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn sign(secret: &str, payload_b64: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac takes any key");
    mac.update(payload_b64.as_bytes());
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

/// Mints a token (tests and tooling; production tokens come from the TS edge).
pub fn mint(user_id: &str, secret: &str, exp_secs: i64) -> String {
    // Same key order as the TS minter's JSON.stringify({ userId, exp }).
    let payload = format!(r#"{{"userId":{},"exp":{exp_secs}}}"#, serde_json::Value::from(user_id));
    let p = URL_SAFE_NO_PAD.encode(payload);
    let mac = sign(secret, &p);
    format!("{p}.{mac}")
}

/// The member a token names, or `None` when it is malformed, forged or expired.
pub fn verify(token: &str, secret: &str, now_ms: i64) -> Option<String> {
    if secret.is_empty() {
        return None;
    }
    let mut parts = token.split('.');
    let (payload, mac) = (parts.next()?, parts.next()?);
    if payload.is_empty() || mac.is_empty() || parts.next().is_some() {
        return None;
    }
    if !ct_eq(sign(secret, payload).as_bytes(), mac.as_bytes()) {
        return None;
    }
    let bytes = URL_SAFE_NO_PAD.decode(payload).ok()?;
    let claims: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let user = claims.get("userId")?.as_str()?;
    let exp = claims.get("exp")?.as_f64()?;
    ((now_ms as f64) / 1000.0 < exp).then(|| user.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_796_310_000_000;

    #[test]
    fn round_trip_forged_expired_malformed() {
        let t = mint("user_1", "s3cret", NOW / 1000 + 300);
        assert_eq!(verify(&t, "s3cret", NOW).as_deref(), Some("user_1"));
        assert_eq!(verify(&t, "other", NOW), None, "wrong secret");
        assert_eq!(verify(&t, "", NOW), None, "no secret");
        assert_eq!(verify(&t, "s3cret", NOW + 300_000), None, "expired at exp");
        let (p, m) = t.split_once('.').unwrap();
        let forged_payload = URL_SAFE_NO_PAD.encode(r#"{"userId":"admin","exp":9999999999}"#);
        assert_eq!(verify(&format!("{forged_payload}.{m}"), "s3cret", NOW), None);
        assert_eq!(verify(&format!("{p}.{m}.x"), "s3cret", NOW), None);
        assert_eq!(verify(p, "s3cret", NOW), None);
        assert_eq!(verify("", "s3cret", NOW), None);
    }

    /// The token Node's `mintStreamToken('user_1', 'test-secret', 1796310000000)` returns (same HMAC and
    /// base64url calls, run with `node -e`).
    const NODE_TOKEN: &str =
        "eyJ1c2VySWQiOiJ1c2VyXzEiLCJleHAiOjE3OTYzMTAzMDB9.4F_w8JEnOpVdwvm2WB9Wf7spQD-0XCgfPWj9p3YnayY";

    #[test]
    fn matches_the_ts_minter_byte_for_byte() {
        assert_eq!(mint("user_1", "test-secret", 1_796_310_300), NODE_TOKEN);
        assert_eq!(verify(NODE_TOKEN, "test-secret", NOW).as_deref(), Some("user_1"));
        assert_eq!(verify(NODE_TOKEN, "test-secret", 1_796_310_300_000), None);
    }
}
