//! Who is calling, by the access token of an app they signed in to (`lib/auth/oauth-token.server.ts`). For the few
//! endpoints an app may use, which name the scope they need. No other endpoint looks here.

use http::HeaderMap;
use sha2::{Digest, Sha256};

use base64::Engine;

use crate::App;
use crate::client_ip::header;
use crate::fail::Fail;
use crate::js::At;

/// `/^Bearer ([\w.~+/=-]{16,512})$/i`.
fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = header(headers, "authorization")?;
    let (word, token) = value.split_at_checked(7)?;
    let is_token = |c: u8| c.is_ascii_alphanumeric() || b"_.~+/=-".contains(&c);
    (word.eq_ignore_ascii_case("bearer ") && (16..=512).contains(&token.len()) && token.bytes().all(is_token))
        .then(|| token.to_owned())
}

/// The member whose token the request carries, if it is in force and has `scope`.
pub async fn of(app: &App, headers: &HeaderMap, scope: &str) -> Result<Option<String>, Fail> {
    let Some(token) = bearer(headers) else { return Ok(None) };
    let hash = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()));
    let sql = r#"select "userId", "expiresAt", revoked is not null, scopes from oauth_access_token where token = $1"#;
    let Some(row) = app.db.one("oauthAccessToken.byToken", sql, &[&hash]).await? else { return Ok(None) };
    let user: Option<String> = row.try_get(0)?;
    let expires: At = row.try_get(1)?;
    let revoked: bool = row.try_get(2)?;
    let scopes: Vec<String> = row.try_get(3)?;
    let good = !revoked && expires > At::now() && scopes.iter().any(|known| known == scope);
    Ok(user.filter(|user| good && !user.is_empty()))
}

/// Whether a ban is in force (`getActiveBan`), for a caller who has no session to read it from.
pub async fn is_banned(app: &App, member: &str) -> Result<bool, Fail> {
    let sql = r#"select "bannedUntil" from "user" where id = $1"#;
    let row = app.db.one("user.ban", sql, &[&member]).await?;
    let until: Option<At> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    Ok(until.is_some_and(|until| until > At::now()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_read_as_node_reads_it() {
        let of = |value: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(http::header::AUTHORIZATION, value.parse().unwrap());
            bearer(&headers)
        };
        assert_eq!(of("bEaReR abcdefghij.~+/=-_").as_deref(), Some("abcdefghij.~+/=-_"));
        for wrong in
            ["Bearer short", "Basic abcdefghijklmnopqrst", "Bearer  abcdefghijklmnopqrst", "Bearer abcdefghijklm nop"]
        {
            assert_eq!(of(wrong), None, "{wrong}");
        }
    }
}
