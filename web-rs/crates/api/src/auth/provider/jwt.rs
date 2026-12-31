//! The `jwt` plugin with its defaults: Ed25519 keys in `jwks`, the private half sealed with `BETTER_AUTH_SECRET`
//! (`plugins/jwt`). A token signed by one server verifies with the other's keys.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha512};

use crate::App;
use crate::auth::secrets;
use crate::auth::session::random_id;
use crate::auth::wire::{self, Cx, Stop};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::reply::Reply;

struct Key {
    id: String,
    public: Json,
    private: String,
    created_at: At,
    expires_at: Option<At>,
    alg: Option<String>,
}

impl Key {
    /// `getKeyAlg`.
    fn alg(&self) -> &str {
        if let Some(alg) = self.alg.as_deref().filter(|alg| !alg.is_empty()) {
            return alg;
        }
        match (self.public.get("kty").and_then(Json::as_str), self.public.get("crv").and_then(Json::as_str)) {
            (Some("RSA"), _) => "RS256",
            (_, Some("P-256")) => "ES256",
            (_, Some("P-521")) => "ES512",
            _ => "EdDSA",
        }
    }

    fn verifying(&self) -> Option<VerifyingKey> {
        if self.alg() != "EdDSA" || self.public.get("crv").and_then(Json::as_str) != Some("Ed25519") {
            return None;
        }
        let x = URL_SAFE_NO_PAD.decode(self.public.get("x")?.as_str()?).ok()?;
        VerifyingKey::from_bytes(&x.try_into().ok()?).ok()
    }
}

async fn all(app: &App) -> Result<Vec<Key>, Stop> {
    let sql = r#"select id, "publicKey", "privateKey", "createdAt", "expiresAt", alg from jwks limit 100"#;
    let rows = app.db.all("auth.jwks.all", sql, &[]).await?;
    let mut keys = Vec::with_capacity(rows.len());
    for row in rows {
        let public: String = row.try_get(1)?;
        keys.push(Key {
            id: row.try_get(0)?,
            public: Json::parse(public.as_bytes()).ok_or_else(|| Fail::broke("a key of jwks is no JSON"))?,
            private: row.try_get(2)?,
            created_at: row.try_get(3)?,
            expires_at: row.try_get(4)?,
            alg: row.try_get(5)?,
        });
    }
    Ok(keys)
}

/// `createJwk`.
async fn create(app: &App) -> Result<(), Stop> {
    let seed = crate::id::random::<32>();
    let x = URL_SAFE_NO_PAD.encode(SigningKey::from_bytes(&seed).verifying_key().to_bytes());
    // As `jose` writes a JWK.
    let public = format!(r#"{{"kty":"OKP","crv":"Ed25519","x":"{x}"}}"#);
    let d = URL_SAFE_NO_PAD.encode(seed);
    let private = format!(r#"{{"kty":"OKP","crv":"Ed25519","x":"{x}","d":"{d}"}}"#);
    let sealed = String::from_utf8(js::stringify(&secrets::encrypt(&app.auth.secret, &private)?)?).unwrap_or_default();
    let sql = r#"insert into jwks (id, "publicKey", "privateKey", "createdAt", alg, crv)
        values ($1, $2, $3, $4, 'EdDSA', 'Ed25519')"#;
    app.db.all("auth.jwks.create", sql, &[&random_id(32), &public, &sealed, &At::now()]).await?;
    Ok(())
}

/// The key that signs now (`resolveSigningKey`), made if there is none.
pub struct Signing {
    kid: String,
    key: SigningKey,
}

fn newest(keys: Vec<Key>) -> Option<Key> {
    let now = At::now();
    let mut live: Vec<Key> = keys.into_iter().filter(|key| key.expires_at.is_none_or(|end| end > now)).collect();
    // A stable sort: of two made at once, the first of the table.
    live.sort_by_key(|key| std::cmp::Reverse(key.created_at));
    let own = live.iter().position(|key| key.alg() == "EdDSA").unwrap_or(0);
    (!live.is_empty()).then(|| live.swap_remove(own))
}

pub async fn signing(app: &App) -> Result<Signing, Stop> {
    let mut found = newest(all(app).await?);
    if found.is_none() {
        create(app).await?;
        found = newest(all(app).await?);
    }
    let key = found.filter(|key| key.alg() == "EdDSA").ok_or_else(|| Fail::broke("no Ed25519 key in jwks"))?;
    let sealed = Json::parse(key.private.as_bytes());
    let sealed = sealed.as_ref().and_then(Json::as_str).ok_or_else(|| Fail::broke("a private key is not sealed"))?;
    let private = secrets::decrypt(&app.auth.secret, sealed)?;
    let seed = Json::parse(private.as_bytes())
        .and_then(|jwk| URL_SAFE_NO_PAD.decode(jwk.get("d")?.as_str()?).ok())
        .and_then(|d| <[u8; 32]>::try_from(d).ok())
        .ok_or_else(|| Fail::broke("a private key is no Ed25519 key"))?;
    Ok(Signing { kid: key.id, key: SigningKey::from_bytes(&seed) })
}

impl Signing {
    /// A compact JWS. `kind`: the header's `typ`.
    pub fn sign(&self, kind: Option<&str>, payload: &Json) -> Result<String, Stop> {
        let mut head = Vec::new();
        if let Some(kind) = kind {
            head.push(("typ".to_owned(), Json::String(kind.to_owned())));
        }
        head.push(("alg".to_owned(), Json::String("EdDSA".to_owned())));
        head.push(("kid".to_owned(), Json::String(self.kid.clone())));
        let part = |json: &Json| js::stringify(json).map(|bytes| URL_SAFE_NO_PAD.encode(bytes));
        let text = format!("{}.{}", part(&Json::Object(head))?, part(payload)?);
        let signature = URL_SAFE_NO_PAD.encode(self.key.sign(text.as_bytes()).to_bytes());
        Ok(format!("{text}.{signature}"))
    }
}

/// `computeOidcHash` for EdDSA: the left half of SHA-512.
pub fn half_hash(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(&Sha512::digest(token.as_bytes())[..32])
}

/// What a token of ours says, after its signature.
pub enum Read {
    /// Signed by one of our keys, from us, and in time.
    Good(Json),
    /// Signed by us and over, or no object of claims.
    Over,
    /// Nothing of ours.
    Bad,
}

/// The claims of `token` if one of our published keys signed it. Nothing else of it is checked.
pub async fn verified(app: &App, token: &str) -> Result<Option<Vec<u8>>, Stop> {
    let parts: Vec<&str> = token.split('.').collect();
    let &[head, payload, signature] = parts.as_slice() else { return Ok(None) };
    let decode = |part: &str| URL_SAFE_NO_PAD.decode(part).ok();
    let Some(header) = decode(head).and_then(|bytes| Json::parse(&bytes)) else { return Ok(None) };
    let kid = header.get("kid").and_then(Json::as_str);
    if header.get("alg").and_then(Json::as_str) != Some("EdDSA") || header.get("crit").is_some() {
        return Ok(None);
    }
    let Some(kid) = kid else { return Ok(None) };
    let now = At::now();
    let key = all(app)
        .await?
        .into_iter()
        .filter(|key| key.expires_at.is_none_or(|end| end.0 + 30 * DAY > now.0))
        .find(|key| key.id == kid)
        .and_then(|key| key.verifying());
    let signature = decode(signature).and_then(|bytes| Signature::from_slice(&bytes).ok());
    let (Some(key), Some(signature), Some(payload)) = (key, signature, decode(payload)) else { return Ok(None) };
    let signed = &token[..head.len() + 1 + parts[1].len()];
    Ok(key.verify_strict(signed.as_bytes(), &signature).is_ok().then_some(payload))
}

/// `jwtVerify(token, keys, { issuer })`.
pub async fn read(app: &App, token: &str) -> Result<Read, Stop> {
    let Some(payload) = verified(app, token).await? else { return Ok(Read::Bad) };
    let Some(claims) = Json::parse(&payload).filter(|claims| claims.as_object().is_some()) else {
        return Ok(Read::Over);
    };
    if claims.get("iss").and_then(Json::as_str) != Some(app.auth.base().as_str()) {
        return Ok(Read::Bad);
    }
    let now = (At::now().0 / 1000) as f64;
    for name in ["iat", "nbf", "exp"] {
        if claims.get(name).is_some_and(|value| value.as_f64().is_none()) {
            return Ok(Read::Bad);
        }
    }
    if claims.get("nbf").and_then(Json::as_f64).is_some_and(|from| from > now) {
        return Ok(Read::Bad);
    }
    if claims.get("exp").and_then(Json::as_f64).is_some_and(|end| end <= now) {
        return Ok(Read::Over);
    }
    Ok(Read::Good(claims))
}

/// `GET /jwks`.
pub async fn jwks(cx: &mut Cx) -> Result<Reply, Stop> {
    let mut keys = all(&cx.app).await?;
    if keys.is_empty() {
        create(&cx.app).await?;
        keys = all(&cx.app).await?;
    }
    let now = At::now();
    let listed = keys
        .into_iter()
        .filter(|key| key.expires_at.is_none_or(|end| end.0 + 30 * DAY > now.0))
        .map(|key| {
            // `{ alg, ...publicKey, kid }`.
            let mut fields = vec![("alg".to_owned(), Json::String(key.alg().to_owned()))];
            let kid = ("kid".to_owned(), Json::String(key.id.clone()));
            for (name, value) in key.public.as_object().unwrap_or_default().iter().chain([&(kid.0, kid.1)]) {
                match fields.iter_mut().find(|(known, _)| known == name) {
                    Some(field) => field.1 = value.clone(),
                    None => fields.push((name.clone(), value.clone())),
                }
            }
            Json::Object(fields)
        })
        .collect();
    wire::ok(&Json::Object(vec![("keys".to_owned(), Json::Array(listed))]))
}
