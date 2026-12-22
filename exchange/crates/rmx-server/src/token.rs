//! Stream tokens for private WebSocket channels, verified exactly as `lib/exchange/stream-token.server.ts`
//! mints them:
//!   token   = base64url(payload) + "." + base64url(HMAC-SHA256(key = secret, msg = base64url(payload)))
//!   payload = UTF-8 JSON `{"userId":"<id>","exp":<unix seconds>,"colo":<bool>}`; base64url without padding;
//!   valid while now < exp.
//! `colo: true` entitles the connection to colocated order entry; the TS edge sets it only for members on a
//! qualifying subscription tier. Tokens without `colo` (the original format) mean `colo: false`.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use hmac::{Hmac, KeyInit, Mac};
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claims {
    pub user_id: String,
    pub colo: bool,
    /// Expiry, unix ms. Colocated order entry stops at this time even on an open connection.
    pub exp_ms: i64,
}

/// Mints a token (tests and tooling; production tokens come from the TS edge).
pub fn mint(user_id: &str, secret: &str, exp_secs: i64, colo: bool) -> String {
    // Same key order as the TS minter's JSON.stringify({ userId, exp, colo }).
    let payload = format!(
        r#"{{"userId":{},"exp":{exp_secs},"colo":{colo}}}"#,
        serde_json::Value::from(user_id)
    );
    sign_payload(&payload, secret)
}

/// Signs an arbitrary payload (tests: old-format tokens).
pub fn sign_payload(payload: &str, secret: &str) -> String {
    let p = URL_SAFE_NO_PAD.encode(payload);
    let mac = sign(secret, &p);
    format!("{p}.{mac}")
}

/// The token's claims, or `None` when it is malformed, forged or expired.
pub fn verify(token: &str, secret: &str, now_ms: i64) -> Option<Claims> {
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
    let colo = match claims.get("colo") {
        None => false,
        Some(v) => v.as_bool()?,
    };
    ((now_ms as f64) / 1000.0 < exp).then(|| Claims {
        user_id: user.to_string(),
        colo,
        exp_ms: (exp * 1000.0) as i64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_796_310_000_000;

    #[test]
    fn round_trip_forged_expired_malformed() {
        let t = mint("user_1", "s3cret", NOW / 1000 + 300, false);
        assert_eq!(
            verify(&t, "s3cret", NOW).map(|c| c.user_id).as_deref(),
            Some("user_1")
        );
        assert_eq!(verify(&t, "other", NOW), None, "wrong secret");
        assert_eq!(verify(&t, "", NOW), None, "no secret");
        assert_eq!(verify(&t, "s3cret", NOW + 300_000), None, "expired at exp");
        let (p, m) = t.split_once('.').unwrap();
        let forged_payload = URL_SAFE_NO_PAD.encode(r#"{"userId":"admin","exp":9999999999}"#);
        assert_eq!(
            verify(&format!("{forged_payload}.{m}"), "s3cret", NOW),
            None
        );
        assert_eq!(verify(&format!("{p}.{m}.x"), "s3cret", NOW), None);
        assert_eq!(verify(p, "s3cret", NOW), None);
        assert_eq!(verify("", "s3cret", NOW), None);
    }

    /// Tokens Node's `mintStreamToken('user_1', 'test-secret', 1796310000000, colo)` returns (same HMAC and
    /// base64url calls, run with `node -e`), and one in the original format without `colo`.
    const NODE_COLO: &str = "eyJ1c2VySWQiOiJ1c2VyXzEiLCJleHAiOjE3OTYzMTAzMDAsImNvbG8iOnRydWV9.geu6XgGLtSNxE8o1bQl3ewSdxfqpMnMuLs-Vo4vMZEM";
    const NODE_PLAIN: &str = "eyJ1c2VySWQiOiJ1c2VyXzEiLCJleHAiOjE3OTYzMTAzMDAsImNvbG8iOmZhbHNlfQ.SsxBLKyAvzpfu9Ae9U-o3e6LEfKtNNV8uWZ02wn02nw";
    const NODE_OLD_FORMAT: &str =
        "eyJ1c2VySWQiOiJ1c2VyXzEiLCJleHAiOjE3OTYzMTAzMDB9.4F_w8JEnOpVdwvm2WB9Wf7spQD-0XCgfPWj9p3YnayY";

    #[test]
    fn matches_the_ts_minter_byte_for_byte() {
        assert_eq!(
            mint("user_1", "test-secret", 1_796_310_300, true),
            NODE_COLO
        );
        assert_eq!(
            mint("user_1", "test-secret", 1_796_310_300, false),
            NODE_PLAIN
        );
        let c = |t| verify(t, "test-secret", NOW);
        assert_eq!(
            c(NODE_COLO),
            Some(Claims {
                user_id: "user_1".into(),
                colo: true,
                exp_ms: 1_796_310_300_000
            })
        );
        assert_eq!(
            c(NODE_PLAIN),
            Some(Claims {
                user_id: "user_1".into(),
                colo: false,
                exp_ms: 1_796_310_300_000
            })
        );
        assert_eq!(
            c(NODE_OLD_FORMAT),
            Some(Claims {
                user_id: "user_1".into(),
                colo: false,
                exp_ms: 1_796_310_300_000
            }),
            "old tokens still verify"
        );
        assert_eq!(verify(NODE_COLO, "test-secret", 1_796_310_300_000), None);
    }

    #[test]
    fn a_colo_claim_cannot_be_added_without_the_secret() {
        // Take a valid non-colo token's MAC and pair it with a payload claiming colo.
        let mac = NODE_PLAIN.split('.').nth(1).unwrap();
        let payload = URL_SAFE_NO_PAD.encode(r#"{"userId":"user_1","exp":1796310300,"colo":true}"#);
        assert_eq!(
            verify(&format!("{payload}.{mac}"), "test-secret", NOW),
            None
        );
        // A non-boolean colo is malformed, not truthy.
        let odd = sign_payload(
            r#"{"userId":"user_1","exp":1796310300,"colo":"yes"}"#,
            "test-secret",
        );
        assert_eq!(verify(&odd, "test-secret", NOW), None);
    }
}
