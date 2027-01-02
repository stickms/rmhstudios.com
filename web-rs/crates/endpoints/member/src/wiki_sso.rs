//! Signing in to the wiki with the site's account (`lib/wiki/sso.server.ts`). The pass must be byte for byte what
//! `deploy/mediawiki/extensions/RMHStudiosLogin/includes/Pass.php` takes.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use http::{Method, StatusCode, header};
use serde::Serialize;
use sha2::Sha256;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::READ;
use crate::reply::Reply;

const LABEL: &str = "rmhstudios wiki sign-in v1";
const PASS_SECONDS: i64 = 120;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/wiki/sso", sso).for_whom(Who::Anybody).limit(READ)]
}

struct State(String);

impl Input for State {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let state = given
            .query
            .last("state")
            .filter(|state| state.len() == 32 && state.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
        state.map(|state| State(state.to_owned())).ok_or(Invalid::Query)
    }
}

fn mac(key: &[u8], message: &[u8]) -> Result<Vec<u8>, Fail> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(Fail::broke)?;
    mac.update(message);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn redirect(location: &str) -> Reply {
    Reply { stream: None, status: StatusCode::FOUND, headers: http::HeaderMap::new(), body: bytes::Bytes::new() }
        .header(header::LOCATION, location)
        .header(header::CACHE_CONTROL, "no-store")
}

/// The wiki's page that takes the answer.
fn wiki_login(query: &str) -> String {
    let base = std::env::var("WIKI_PUBLIC_URL").ok().filter(|url| !url.is_empty());
    let base = base.unwrap_or_else(|| "https://wiki.rmhstudios.com".to_owned());
    format!("{}/wiki/Special:RMHStudiosLogin?{query}", base.trim_end_matches('/'))
}

#[derive(Serialize)]
struct Claims<'a> {
    v: u8,
    sub: &'a str,
    name: &'a str,
    admin: bool,
    state: &'a str,
    exp: i64,
}

fn pass(claims: &Claims<'_>, secret: &str) -> Result<String, Fail> {
    let key: String = mac(secret.as_bytes(), LABEL.as_bytes())?.iter().map(|byte| format!("{byte:02x}")).collect();
    let body = URL_SAFE_NO_PAD.encode(js::stringify(claims)?);
    let signature = URL_SAFE_NO_PAD.encode(mac(key.as_bytes(), body.as_bytes())?);
    Ok(format!("{body}.{signature}"))
}

async fn sso(ctx: Ctx, State(state): State) -> Result<Reply, Fail> {
    let back = format!("/api/wiki/sso?state={state}");
    let login = || redirect(&format!("/login?callbackURL={}", js::encode_component(&back)));
    let Some(member) = ctx.member().map(|user| user.id.clone()) else { return Ok(login()) };
    let sql = r#"select id, handle, username, "isAdmin", "bannedUntil" from "user" where id = $1"#;
    let Some(row) = ctx.db.one("wiki.sso.user", sql, &[&member]).await? else { return Ok(login()) };
    if row.try_get::<_, Option<At>>(4)?.is_some_and(|until| until > At::now()) {
        return Ok(redirect(&wiki_login("error=banned")));
    }
    let named = |name: Option<String>| name.filter(|name| !name.is_empty());
    let Some(name) = named(row.try_get(1)?).or(named(row.try_get(2)?)) else {
        return Ok(redirect(&wiki_login("error=noname")));
    };
    let Some(secret) = std::env::var("BETTER_AUTH_SECRET").ok().filter(|secret| !secret.is_empty()) else {
        crate::metrics::error("GET /api/wiki/sso", "BETTER_AUTH_SECRET is not set", None);
        return Ok(Reply::json(&NotConfigured { error: "not_configured" })?.status(StatusCode::SERVICE_UNAVAILABLE));
    };
    let id: String = row.try_get(0)?;
    let claims = Claims {
        v: 1,
        sub: &id,
        name: &name,
        admin: row.try_get(3)?,
        state: &state,
        exp: At::now().0.div_euclid(1000) + PASS_SECONDS,
    };
    Ok(redirect(&wiki_login(&format!("pass={}", js::encode_component(&pass(&claims, &secret)?)))))
}

#[derive(Serialize)]
struct NotConfigured {
    error: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same claims, key and clock as `lib/wiki/__tests__/sso.server.test.ts` gives TypeScript.
    #[test]
    fn a_pass_has_two_parts_of_url_safe_base64() {
        let claims = Claims { v: 1, sub: "u1", name: "n", admin: false, state: "ab", exp: 120 };
        let pass = pass(&claims, "secret").unwrap();
        let (body, signature) = pass.split_once('.').unwrap();
        let said = URL_SAFE_NO_PAD.decode(body).unwrap();
        assert_eq!(said, br#"{"v":1,"sub":"u1","name":"n","admin":false,"state":"ab","exp":120}"#);
        assert_eq!(URL_SAFE_NO_PAD.decode(signature).unwrap().len(), 32);
    }
}
