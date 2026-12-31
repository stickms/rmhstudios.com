//! Who a request comes from: Better Auth's session (`lib/auth.ts`, and `getSession` in better-auth itself), read as Node
//! reads it. Whatever is wrong with a cookie makes it nobody's.
//!
//! The browser holds two signed cookies. `session_token` names a row of `session`. `session_data` is a copy of that row
//! and its member, good for five minutes, which spares a read its query. A write never believes the copy: a session that
//! was ended, and a ban, count at once.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use sha2::Sha256;

use crate::App;
use crate::entitle::{self, Tier};
use crate::fail::Fail;
use crate::js::{At, DAY, decode_component, trim};

/// How long a session lives, and how old it must be to be given that long again.
const EXPIRES_IN: i64 = 7 * DAY;
const UPDATE_AGE: i64 = DAY;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub name: Option<String>,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
    pub image: Option<String>,
    pub created_at: At,
    pub updated_at: At,
    pub two_factor_enabled: Option<bool>,
    pub stripe_customer_id: Option<String>,
    pub username: Option<String>,
    pub handle: Option<String>,
    pub is_admin: bool,
    pub is_verified: bool,
    pub banned_until: Option<At>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub user_id: String,
    pub token: String,
    pub expires_at: At,
    pub created_at: At,
    pub updated_at: At,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

/// A session with its member, and what they have paid for.
#[derive(Clone, Debug)]
pub struct Known {
    pub session: Session,
    pub user: User,
    pub tier: Tier,
}

/// What signs the cookies, and what they are called.
pub struct Keys {
    secret: Vec<u8>,
    token: String,
    data: String,
    forget: String,
}

impl Keys {
    /// `secure`: the site is on https, and its cookies' names say so.
    pub fn new(secret: &str, secure: bool) -> Keys {
        let name = |name: &str| format!("{}better-auth.{name}", if secure { "__Secure-" } else { "" });
        Keys {
            secret: secret.into(),
            token: name("session_token"),
            data: name("session_data"),
            forget: name("dont_remember"),
        }
    }

    fn signed(&self, text: &str, signature: &[u8]) -> bool {
        Hmac::<Sha256>::new_from_slice(&self.secret)
            .is_ok_and(|mac| mac.chain_update(text.as_bytes()).verify_slice(signature).is_ok())
    }

    /// The signature of a cookie's value, as better-call writes it: base64 of HMAC-SHA256, 44 characters.
    pub(crate) fn signature(&self, value: &str) -> String {
        STANDARD.encode(self.hmac(value.as_bytes()))
    }

    pub(crate) fn hmac(&self, text: &[u8]) -> Vec<u8> {
        Hmac::<Sha256>::new_from_slice(&self.secret)
            .map(|mac| mac.chain_update(text).finalize().into_bytes().to_vec())
            .unwrap_or_default()
    }

    /// The value of a cookie that carries its signature: `<value>.<44 characters of base64>`.
    pub(crate) fn signed_cookie(&self, cookies: &Cookies, name: &str) -> Option<String> {
        let cookie = cookies.get(name)?;
        let (value, signature) = cookie.rsplit_once('.')?;
        if value.is_empty() || signature.len() != 44 {
            return None;
        }
        self.signed(value, &STANDARD.decode(signature).ok()?).then(|| value.to_owned())
    }

    /// The copy of the session, if it is whole, ours, of `token` and not too old.
    pub(crate) fn copy(&self, cookies: &Cookies, token: &str, now: At) -> Option<(Session, User)> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Envelope<'a> {
            #[serde(borrow)]
            session: &'a RawValue,
            #[serde(borrow, rename = "expiresAt")]
            expires_at: &'a RawValue,
            signature: String,
        }
        #[derive(Deserialize)]
        struct Copy {
            session: Session,
            user: User,
            version: String,
        }
        impl Copy {
            /// Better Auth does not believe a copy whose member lacks these. It also takes a text that looks like a date
            /// for one, and then says something else than the row does: the row is asked instead.
            fn is_whole(&self) -> bool {
                let Copy { session, user, .. } = self;
                let texts = [
                    Some(&session.id),
                    Some(&session.user_id),
                    Some(&session.token),
                    session.ip_address.as_ref(),
                    session.user_agent.as_ref(),
                    user.name.as_ref(),
                    user.email.as_ref(),
                    user.image.as_ref(),
                    user.stripe_customer_id.as_ref(),
                    user.username.as_ref(),
                    user.handle.as_ref(),
                ];
                user.name.is_some()
                    && user.email.is_some()
                    && user.email_verified.is_some()
                    && !texts.into_iter().flatten().any(|text| looks_like_a_date(text))
            }
        }
        let cookie = cookies.whole(&self.data)?;
        let text = URL_SAFE_NO_PAD.decode(&cookie).or_else(|_| URL_SAFE.decode(&cookie)).ok()?;
        let text = std::str::from_utf8(&text).ok()?;
        let envelope: Envelope = serde_json::from_str(text).ok()?;
        // The signature is of the copy's own fields with `expiresAt` as one more behind them.
        let (inner, expires) = (envelope.session.get(), envelope.expires_at.get());
        if expires.is_empty() || !expires.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let signed = format!(r#"{},"expiresAt":{expires}}}"#, inner.strip_suffix('}')?);
        if !self.signed(&signed, &URL_SAFE_NO_PAD.decode(&envelope.signature).ok()?) {
            return None;
        }
        let mut copy: Copy = serde_json::from_str(inner).ok()?;
        copy.user.email = copy.user.email.map(|email| email.to_lowercase());
        let good = copy.version == "1"
            && copy.is_whole()
            && copy.session.token == token
            && copy.session.user_id == copy.user.id
            && expires.parse::<i64>().ok()? >= now.0
            && copy.session.expires_at >= now;
        good.then_some((copy.session, copy.user))
    }
}

/// `2026-01-01T00:00:00` and whatever follows.
fn looks_like_a_date(text: &str) -> bool {
    let shape = b"0000-00-00T00:00:00";
    text.len() >= shape.len()
        && text.bytes().zip(shape).all(|(b, of)| if *of == b'0' { b.is_ascii_digit() } else { b == *of })
}

/// Whether a request carries anything that could name a session (`lib/session-cookie.ts`).
pub fn may_be_known(cookie: &str) -> bool {
    cookie.contains("session_token") || cookie.contains("session_data")
}

/// A `Cookie` header as better-call reads it: the first of two with one name counts.
pub(crate) struct Cookies(Vec<(String, String)>);

impl Cookies {
    pub(crate) fn read(header: &str) -> Cookies {
        let mut all: Vec<(String, String)> = Vec::new();
        for (name, value) in header.split(';').filter_map(|pair| pair.split_once('=')) {
            let (name, value) = (trim(name), trim(value));
            if all.iter().any(|(known, _)| known == name) {
                continue;
            }
            // `value.slice(1, -1)`, whatever the last one is.
            let value = value.strip_prefix('"').map_or(value, |rest| {
                let mut rest = rest.chars();
                rest.next_back();
                rest.as_str()
            });
            let value = if value.contains('%') { decode_component(value) } else { None }.unwrap_or(value.to_owned());
            all.push((name.to_owned(), value));
        }
        Cookies(all)
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(name, _)| name.as_str())
    }

    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str())
    }

    /// A cookie too long for one is in several: `name.0`, `name.1` and so on.
    pub(crate) fn whole(&self, name: &str) -> Option<String> {
        if let Some(value) = self.get(name).filter(|value| !value.is_empty()) {
            return Some(value.to_owned());
        }
        let mut parts: Vec<(usize, &str)> = self
            .0
            .iter()
            .filter_map(|(known, value)| {
                let number = known.strip_prefix(name)?.strip_prefix('.')?;
                // `01` and `+1` are no numbers of a part.
                let at: usize = number.parse().ok().filter(|at: &usize| at.to_string() == number)?;
                Some((at, value.as_str()))
            })
            .collect();
        parts.sort_unstable_by_key(|(at, _)| *at);
        (!parts.is_empty()).then(|| parts.into_iter().map(|(_, value)| value).collect())
    }
}

/// Whether `known` is the cookie `name` or a part of it (`name.0`): `01` and `+1` are no numbers of a part.
pub(crate) fn is_part(known: &str, name: &str) -> bool {
    known == name
        || known
            .strip_prefix(name)
            .and_then(|rest| rest.strip_prefix('.'))
            .is_some_and(|number| number.parse::<usize>().is_ok_and(|at| at.to_string() == number))
}

pub(crate) const COLUMNS: &str = r#"s.id, s."userId", s.token, s."expiresAt", s."createdAt", s."updatedAt", s."ipAddress",
    s."userAgent", u.name, u.email, u."emailVerified", u.image, u."createdAt", u."updatedAt", u."twoFactorEnabled",
    u."stripeCustomerId", u.username, u.handle, u."isAdmin", u."isVerified", u."bannedUntil""#;

pub(crate) fn read(row: &tokio_postgres::Row) -> Result<(Session, User), Fail> {
    let user_id: String = row.try_get(1)?;
    let session = Session {
        id: row.try_get(0)?,
        user_id: user_id.clone(),
        token: row.try_get(2)?,
        expires_at: row.try_get(3)?,
        created_at: row.try_get(4)?,
        updated_at: row.try_get(5)?,
        ip_address: row.try_get(6)?,
        user_agent: row.try_get(7)?,
    };
    let user = User {
        id: user_id,
        name: row.try_get(8)?,
        email: row.try_get(9)?,
        email_verified: row.try_get(10)?,
        image: row.try_get(11)?,
        created_at: row.try_get(12)?,
        updated_at: row.try_get(13)?,
        two_factor_enabled: row.try_get(14)?,
        stripe_customer_id: row.try_get(15)?,
        username: row.try_get(16)?,
        handle: row.try_get(17)?,
        is_admin: row.try_get(18)?,
        is_verified: row.try_get(19)?,
        banned_until: row.try_get(20)?,
    };
    Ok((session, user))
}

/// `auth.api.getSession`. `reads`: the request only reads, so the copy in its cookie will do. An error is a session that
/// could not be looked up, which is not the same as none.
pub async fn of(app: &App, cookie: &str, reads: bool) -> Result<Option<Known>, Fail> {
    if !may_be_known(cookie) {
        return Ok(None);
    }
    let cookies = Cookies::read(cookie);
    let Some(token) = app.keys.signed_cookie(&cookies, &app.keys.token) else { return Ok(None) };
    let now = At::now();
    let copy = if reads { app.keys.copy(&cookies, &token, now) } else { None };
    let (session, user) = match copy {
        Some(known) => known,
        None => {
            let stay = app.keys.signed_cookie(&cookies, &app.keys.forget).is_none();
            let Some(known) = look_up(app, &token, stay, now).await? else { return Ok(None) };
            known
        }
    };
    let tier = entitle::tier(app, &user.id).await?;
    Ok(Some(Known { session, user, tier }))
}

async fn look_up(app: &App, token: &str, stay: bool, now: At) -> Result<Option<(Session, User)>, Fail> {
    let sql = format!(r#"select {COLUMNS} from session s join "user" u on u.id = s."userId" where s.token = $1"#);
    let Some(row) = app.db.one("session.byToken", &sql, &[&token]).await? else { return Ok(None) };
    let (mut session, user) = read(&row)?;
    // It is nobody's from now on. The row is left to Node, which also takes back what was granted under it.
    if session.expires_at < now {
        return Ok(None);
    }
    if stay && session.expires_at.0 - EXPIRES_IN + UPDATE_AGE <= now.0 {
        let sql = r#"update session set "expiresAt" = $2, "updatedAt" = $3 where token = $1 returning id"#;
        let until = now.plus(EXPIRES_IN);
        if app.db.one("session.extend", sql, &[&token, &until, &now]).await?.is_none() {
            return Err(Fail::broke("the session ended while it was extended"));
        }
        (session.expires_at, session.updated_at) = (until, now);
    }
    Ok(Some((session, user)))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";
    const NOW: At = At(1_800_000_000_000);

    fn mac(text: &str) -> Vec<u8> {
        Hmac::<Sha256>::new_from_slice(SECRET.as_bytes()).unwrap().chain_update(text).finalize().into_bytes().to_vec()
    }

    fn token(value: &str) -> String {
        format!(
            "better-auth.session_token={value}.{}",
            STANDARD.encode(mac(value)).replace('+', "%2B").replace('=', "%3D")
        )
    }

    /// As `setCookieCache` writes it.
    fn data(token: &str, expires: i64, version: &str) -> String {
        let at = "2027-01-01T00:00:00.000Z";
        let ends = At(NOW.0 + 5000);
        let session = format!(
            r#"{{"session":{{"id":"s","createdAt":"{at}","updatedAt":"{at}","userId":"u","expiresAt":"{ends}","token":"{token}","ipAddress":"","userAgent":"x"}},"user":{{"id":"u","createdAt":"{at}","updatedAt":"{at}","email":"a@b.c","emailVerified":true,"name":"É","image":null,"twoFactorEnabled":false,"stripeCustomerId":null,"username":null,"handle":"h","isAdmin":true,"isVerified":false,"bannedUntil":null}},"updatedAt":1,"version":"{version}""#
        );
        let signature = URL_SAFE_NO_PAD.encode(mac(&format!(r#"{session},"expiresAt":{expires}}}"#)));
        URL_SAFE_NO_PAD.encode(format!(r#"{{"session":{session}}},"expiresAt":{expires},"signature":"{signature}"}}"#))
    }

    fn keys() -> Keys {
        Keys::new(SECRET, false)
    }

    fn named(cookie: &str) -> Option<String> {
        keys().signed_cookie(&Cookies::read(cookie), "better-auth.session_token")
    }

    #[test]
    fn a_token_counts_only_with_its_signature() {
        let good = token("abc");
        assert_eq!(named(&good).as_deref(), Some("abc"));
        assert_eq!(named(&format!("a=1; {good}; b=2")).as_deref(), Some("abc"));
        assert_eq!(named(&good.replace("abc.", "abd.")), None);
        assert_eq!(named("better-auth.session_token=abc"), None);
        assert_eq!(named("better-auth.session_token=abc."), None);
        assert_eq!(named(&format!("better-auth.session_token=.{}%3D", "A".repeat(43))), None);
        // The first of two counts, as in Node: a second one cannot slip behind a check of the first.
        assert_eq!(named(&format!("better-auth.session_token=x; {good}")), None);
        // On https only the cookie that https alone can set counts.
        let secure = Keys::new(SECRET, true);
        assert_eq!(secure.signed_cookie(&Cookies::read(&good), &secure.token), None);
    }

    #[test]
    fn a_quoted_cookie_loses_its_ends_and_a_part_has_a_plain_number() {
        let cookies = Cookies::read(r#"a="abc"; b="abcd; c="; d.0=x; d.1=y; d.01=z; d.+2=w"#);
        assert_eq!(["a", "b", "c"].map(|name| cookies.get(name)), [Some("abc"), Some("abc"), Some("")]);
        assert_eq!(cookies.whole("d").as_deref(), Some("xy"));
    }

    #[test]
    fn a_copy_that_better_auth_would_not_believe_is_not_believed() {
        let good = data("abc", NOW.0 + 1, "1");
        let text = String::from_utf8(URL_SAFE_NO_PAD.decode(&good).unwrap()).unwrap();
        let signed = |from: &str, to: &str| {
            let (inner, _) = text
                .replace(from, to)
                .split_once("},\"expiresAt\"")
                .map(|(a, b)| (a.to_owned(), b.to_owned()))
                .unwrap();
            let inner = inner.strip_prefix("{\"session\":").unwrap().to_owned();
            let expires = NOW.0 + 1;
            let signature = URL_SAFE_NO_PAD.encode(mac(&format!(r#"{inner},"expiresAt":{expires}}}"#)));
            copied(
                "abc",
                &URL_SAFE_NO_PAD
                    .encode(format!(r#"{{"session":{inner}}},"expiresAt":{expires},"signature":"{signature}"}}"#)),
            )
        };
        assert_eq!(signed("a@b.c", "A@b.C").unwrap().1.email.as_deref(), Some("a@b.c"));
        for (from, to) in [
            (r#""name":"É""#, r#""name":null"#),
            (r#""email":"a@b.c""#, r#""email":null"#),
            (r#""emailVerified":true"#, r#""emailVerified":null"#),
            (r#""name":"É""#, r#""name":"2026-01-01T00:00:00Z""#),
            (r#""userAgent":"x""#, r#""userAgent":"2026-01-01T00:00:00.5+01:00""#),
        ] {
            assert!(signed(from, to).is_none(), "{to}");
        }
    }

    fn copied(token: &str, data: &str) -> Option<(Session, User)> {
        keys().copy(&Cookies::read(&format!("better-auth.session_data={data}")), token, NOW)
    }

    #[test]
    fn a_copy_counts_only_whole_signed_and_young() {
        let (session, user) = copied("abc", &data("abc", NOW.0 + 1, "1")).unwrap();
        assert_eq!((session.token.as_str(), user.name.as_deref(), user.is_admin), ("abc", Some("É"), true));
        assert!(copied("other", &data("abc", NOW.0 + 1, "1")).is_none());
        assert!(copied("abc", &data("abc", NOW.0 - 1, "1")).is_none());
        assert!(copied("abc", &data("abc", NOW.0 + 1, "2")).is_none());
        let text = String::from_utf8(URL_SAFE_NO_PAD.decode(data("abc", NOW.0 + 1, "1")).unwrap()).unwrap();
        for (from, to) in [
            ("\"handle\":\"h\"", "\"handle\":\"i\""),
            (&format!("{}", NOW.0 + 1), "9999999999999"),
            ("\"a@b.c\"", "\"b@b.c\""),
        ] {
            let changed = text.replace(from, to);
            assert_ne!(changed, text);
            assert!(copied("abc", &URL_SAFE_NO_PAD.encode(changed)).is_none(), "{from}");
        }
        for junk in ["", "x", "e30", &URL_SAFE_NO_PAD.encode("{\"session\":{},\"expiresAt\":1,\"signature\":\"\"}")] {
            assert!(copied("abc", junk).is_none(), "{junk}");
        }
    }

    #[test]
    fn a_long_copy_is_put_together_again() {
        let whole = data("abc", NOW.0 + 1, "1");
        let (a, b) = whole.split_at(100);
        let cookies = format!("better-auth.session_data.1={b}; better-auth.session_data.0={a}");
        assert!(keys().copy(&Cookies::read(&cookies), "abc", NOW).is_some());
    }
}
