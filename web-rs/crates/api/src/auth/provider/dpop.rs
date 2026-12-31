//! DPoP (RFC 9449) as `@better-auth/core/oauth2` checks it: a proof that the caller holds the key a token was bound to.
//! ES512, which Node also takes, is refused: there is no P-521 here.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::ecdsa::signature::Verifier;
use sha2::{Digest, Sha256};

use crate::App;
use crate::auth::wire::Stop;
use crate::js::{self, At, Json};

pub const ALGORITHMS: &str = "EdDSA ES256 ES512 PS256 RS256";

/// A proof that passed: the thumbprint of its key, and what keeps it from being used twice.
pub struct Proof {
    pub jkt: String,
    replay: String,
    expires: At,
}

pub enum Failed {
    /// `invalid_dpop_proof`, with why.
    Proof(&'static str),
    Broke(Stop),
}

fn digest(text: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(text))
}

fn field<'a>(json: &'a Json, name: &str) -> Option<&'a str> {
    json.get(name).and_then(Json::as_str).filter(|value| !value.is_empty())
}

fn bytes(jwk: &Json, name: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(field(jwk, name)?).ok()
}

/// `calculateJwkThumbprint` (RFC 7638).
fn thumbprint(jwk: &Json) -> Option<String> {
    let kty = field(jwk, "kty")?;
    let names: &[&str] = match kty {
        "OKP" => &["crv", "kty", "x"],
        "EC" => &["crv", "kty", "x", "y"],
        "RSA" => &["e", "kty", "n"],
        _ => return None,
    };
    let mut fields = Vec::new();
    for name in names {
        fields.push(((*name).to_owned(), Json::String(field(jwk, name)?.to_owned())));
    }
    Some(digest(&js::stringify(&Json::Object(fields)).ok()?))
}

fn signed_by(jwk: &Json, alg: &str, text: &[u8], signature: &[u8]) -> Option<bool> {
    match alg {
        "EdDSA" => {
            if field(jwk, "kty") != Some("OKP") || field(jwk, "crv") != Some("Ed25519") {
                return None;
            }
            let key = ed25519_dalek::VerifyingKey::from_bytes(&bytes(jwk, "x")?.try_into().ok()?).ok()?;
            let signature = ed25519_dalek::Signature::from_slice(signature).ok()?;
            Some(key.verify_strict(text, &signature).is_ok())
        }
        "ES256" => {
            if field(jwk, "kty") != Some("EC") || field(jwk, "crv") != Some("P-256") {
                return None;
            }
            let point = [vec![4], bytes(jwk, "x")?, bytes(jwk, "y")?].concat();
            let key = p256::ecdsa::VerifyingKey::from_sec1_bytes(&point).ok()?;
            let signature = p256::ecdsa::Signature::from_slice(signature).ok()?;
            Some(key.verify(text, &signature).is_ok())
        }
        "RS256" | "PS256" => {
            if field(jwk, "kty") != Some("RSA") {
                return None;
            }
            let modulus = bytes(jwk, "n")?;
            // jose takes no modulus under 2048 bits.
            if modulus.iter().skip_while(|b| **b == 0).count() < 256 {
                return None;
            }
            let number = rsa::BoxedUint::from_be_slice_vartime;
            let key = rsa::PublicKey::new(number(&modulus), number(&bytes(jwk, "e")?)).ok()?;
            let hashed = Sha256::digest(text);
            Some(if alg == "RS256" {
                key.verify(rsa::Pkcs1v15Sign::new::<Sha256>(), &hashed, signature).is_ok()
            } else {
                key.verify(rsa::Pss::<Sha256>::new(), &hashed, signature).is_ok()
            })
        }
        _ => None,
    }
}

/// `normalizeDpopHtu`.
fn target(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    url.fragment().is_none().then(|| format!("{}{}", url.origin().ascii_serialization(), url.path()))
}

/// `verifyDpopProof`, but for the reservation: `Proof::spend` does that. `token`: the access token the proof must name.
pub fn verify(
    proof: &str,
    method: &str,
    url: &str,
    token: Option<&str>,
    expected: Option<&str>,
) -> Result<Proof, Failed> {
    let no = Failed::Proof;
    let parts: Vec<&str> = proof.split('.').collect();
    let &[head, payload, signature] = parts.as_slice() else { return Err(no("DPoP proof must be a compact JWT")) };
    let decode = |part: &str| URL_SAFE_NO_PAD.decode(part).ok();
    let json = |part: &str| decode(part).and_then(|bytes| Json::parse(&bytes)).filter(|j| j.as_object().is_some());
    let header = json(head).ok_or(no("DPoP proof header is invalid"))?;
    if field(&header, "typ") != Some("dpop+jwt") {
        return Err(no("DPoP proof typ must be \"dpop+jwt\""));
    }
    let alg = field(&header, "alg").unwrap_or_default();
    if alg.is_empty() || alg == "none" || alg.starts_with("HS") {
        return Err(no("DPoP proof must use an asymmetric JWS algorithm"));
    }
    if !["EdDSA", "ES256", "PS256", "RS256"].contains(&alg) || header.get("crit").is_some() {
        return Err(no("DPoP proof uses an unsupported JWS algorithm"));
    }
    let jwk = header
        .get("jwk")
        .filter(|jwk| jwk.as_object().is_some())
        .ok_or(no("DPoP proof header must include a public jwk"))?;
    if field(jwk, "kty") == Some("oct") {
        return Err(no("DPoP proof jwk must be asymmetric"));
    }
    if ["d", "p", "q", "dp", "dq", "qi", "oth", "k", "priv"].iter().any(|name| jwk.get(name).is_some()) {
        return Err(no("DPoP proof jwk must not contain private key material"));
    }
    let text = &proof[..head.len() + 1 + payload.len()];
    let good = decode(signature).and_then(|signature| signed_by(jwk, alg, text.as_bytes(), &signature));
    let claims = json(payload).filter(|_| good == Some(true)).ok_or(no("signature verification failed"))?;
    let now = At::now().0 / 1000;
    let whole = |name: &str| claims.get(name).and_then(Json::as_f64);
    if claims.get("exp").is_some() && whole("exp").is_none_or(|end| end <= now as f64) {
        return Err(no("\"exp\" claim timestamp check failed"));
    }
    if claims.get("nbf").is_some() && whole("nbf").is_none_or(|from| from > now as f64) {
        return Err(no("\"nbf\" claim timestamp check failed"));
    }
    let (Some(htm), Some(htu), Some(jti), Some(iat)) =
        (field(&claims, "htm"), field(&claims, "htu"), field(&claims, "jti"), whole("iat"))
    else {
        return Err(no("DPoP proof must include htm, htu, jti, and iat claims"));
    };
    if js::len(jti) > 512 {
        return Err(no("DPoP proof jti is too large"));
    }
    let htm = htm.to_uppercase();
    if htm != method {
        return Err(no("DPoP proof htm does not match the request method"));
    }
    let ours = target(url);
    if target(htu) != ours || ours.is_none() {
        return Err(no("DPoP proof htu does not match the request URL"));
    }
    if iat > (now + 5) as f64 || now as f64 - iat > 300.0 {
        return Err(no("DPoP proof iat is outside the accepted window"));
    }
    if let Some(token) = token {
        let ath = field(&claims, "ath").ok_or(no("DPoP proof must include an ath claim"))?;
        if ath != digest(token.as_bytes()) {
            return Err(no("DPoP proof ath does not match the access token"));
        }
    }
    let jkt = thumbprint(jwk).ok_or(no("DPoP proof jwk is invalid"))?;
    if expected.is_some_and(|expected| expected != jkt) {
        return Err(no("DPoP proof key does not match the bound token"));
    }
    let replay = digest(format!("{jkt}\n{htm}\n{}\n{jti}", ours.unwrap_or_default()).as_bytes());
    Ok(Proof { jkt, replay, expires: At(((iat + 301.0) * 1000.0) as i64) })
}

impl Proof {
    /// `reserveVerificationValue`: one of two who bring the same proof, on either server, gets through.
    pub async fn spend(&self, app: &App) -> Result<(), Failed> {
        let identifier = format!("dpop-proof:{}", self.replay);
        let id = digest(format!("reserve:{identifier}").as_bytes());
        let now = At::now();
        let sql = r#"insert into verification (id, identifier, value, "expiresAt", "createdAt", "updatedAt")
            values ($1, $2, $3, $4, $5, $5) on conflict (id) do nothing returning id"#;
        let made = app
            .db
            .one("auth.oauth.proof", sql, &[&id, &identifier, &self.replay, &self.expires, &now])
            .await
            .map_err(|fail| Failed::Broke(fail.into()))?;
        match made {
            Some(_) => Ok(()),
            None => Err(Failed::Proof("DPoP proof jti has already been used")),
        }
    }
}
