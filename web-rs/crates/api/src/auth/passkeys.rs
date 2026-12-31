//! `/passkey/*` (`@better-auth/passkey`, set up in `lib/auth.ts`). `webauthn.rs` checks what an authenticator
//! answers. A challenge is a row of `verification` named by a signed cookie, and a passkey a row of `passkey`, so
//! either ceremony may begin on one server and end on the other.

use serde::Serialize;

use super::webauthn::{self, Expected, Registered};
use super::wire::{Checks, Cx, Stop, invalid, ok, refused, said, type_of};
use super::{Route, route, session, verification};
use crate::js::{self, At, Json};
use crate::reply::Reply;

/// `createAuthCookie(webAuthnChallengeCookie)`, and how long a challenge holds, in seconds.
const COOKIE: &str = "better-auth-passkey";
const MAX_AGE: i64 = 300;
/// The adapter's `findMany` without a limit of its own.
const MOST: i64 = 100;

/// `rpName`.
const RP_NAME: &str = "RMH Studios";

pub fn routes() -> Vec<Route> {
    vec![
        route!(GET, "/passkey/generate-register-options", register_options).ready(),
        route!(GET, "/passkey/generate-authenticate-options", authenticate_options).ready(),
        route!(GET, "/passkey/list-user-passkeys", list).ready(),
        route!(POST, "/passkey/update-passkey", update).ready(),
        route!(POST, "/passkey/verify-registration", verify_registration).ready(),
        route!(POST, "/passkey/delete-passkey", delete).ready(),
        route!(POST, "/passkey/verify-authentication", verify_authentication).ready(),
    ]
}

/* ── What both ceremonies need ──────────────────────────────────────────── */

/// `getRpID`.
fn rp_id(cx: &Cx) -> String {
    cx.auth.passkey_rp_id.clone().unwrap_or_else(|| {
        url::Url::parse(&cx.auth.site).ok().and_then(|url| url.host_str().map(str::to_owned)).unwrap_or_default()
    })
}

/// `getExpectedOrigins`: where a ceremony may have happened. The configuration decides; without `PASSKEY_ORIGIN` the
/// site's own, and the one the credential reports when it is trusted to the letter.
fn expected_origins(cx: &Cx, response: Option<&Json>) -> Result<Vec<String>, Stop> {
    if !cx.auth.passkey_origins.is_empty() {
        let given: Vec<String> = cx.auth.passkey_origins.iter().filter(|origin| !origin.is_empty()).cloned().collect();
        if given.is_empty() {
            let text = "Passkey origin is not configured. Set the `origin` option of the passkey plugin or \
                        configure `baseURL`.";
            return Err(refused(500, "ORIGIN_NOT_CONFIGURED", text));
        }
        return Ok(given);
    }
    let mut origins = vec![cx.auth.site.clone()];
    let reported = response
        .and_then(|response| response.get("response")?.get("clientDataJSON")?.as_str())
        .and_then(webauthn::client_data)
        .and_then(|(_, data)| data.get("origin")?.as_str().map(str::to_owned));
    if let Some(reported) = reported
        && !origins.contains(&reported)
        && cx.auth.trusted.contains(&reported)
    {
        origins.push(reported);
    }
    Ok(origins)
}

/// The row of a challenge, and the cookie that names it.
async fn keep_challenge<T: Serialize>(cx: &mut Cx, value: &T) -> Result<(), Stop> {
    let token = session::random_of(b"abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-_", 32);
    let value = String::from_utf8_lossy(&js::stringify(value)?).into_owned();
    verification::create(&cx.app, &token, &value, At::now().plus(MAX_AGE * 1000)).await?;
    cx.set_signed_cookie(COOKIE, &token, Some(MAX_AGE));
    Ok(())
}

fn challenge_not_found() -> Stop {
    refused(400, "CHALLENGE_NOT_FOUND", "Challenge not found")
}

/// The challenge the cookie names, which works once.
async fn take_challenge(cx: &Cx, ceremony: &str) -> Result<Json, Stop> {
    let token = cx.signed_cookie(COOKIE).filter(|token| !token.is_empty()).ok_or_else(challenge_not_found)?;
    let row = verification::consume(&cx.app, &token).await?.ok_or_else(challenge_not_found)?;
    let data = Json::parse(row.value.as_bytes())
        .ok_or_else(|| Stop::Broke(crate::fail::Fail::broke("a challenge that is no JSON")))?;
    if data.get("type").and_then(Json::as_str) != Some(ceremony) {
        return Err(challenge_not_found());
    }
    Ok(data)
}

#[derive(Serialize)]
struct Known {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    transports: Option<Vec<String>>,
    r#type: &'static str,
}

/// `excludeCredentials` and `allowCredentials`: the member's passkeys as the browser is told of them.
async fn credentials(cx: &Cx, user_id: &str) -> Result<Vec<Known>, Stop> {
    rows(cx, user_id)
        .await?
        .into_iter()
        .map(|row| {
            let id = row.credential_id.replace('=', "");
            if webauthn::from_base64url(&id).is_none() {
                return Err(Stop::Broke(crate::fail::Fail::broke("a credential id that is no base64url")));
            }
            let transports = row.transports.map(|list| list.split(',').map(str::to_owned).collect());
            Ok(Known { id, transports, r#type: "public-key" })
        })
        .collect()
}

/* ── The row ────────────────────────────────────────────────────────────── */

/// A passkey as the adapter gives it back: the fields in the order of the plugin's schema.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Passkey {
    name: Option<String>,
    public_key: String,
    user_id: String,
    #[serde(rename = "credentialID")]
    credential_id: String,
    counter: i32,
    device_type: String,
    backed_up: bool,
    transports: Option<String>,
    created_at: Option<At>,
    aaguid: Option<String>,
    id: String,
}

const COLUMNS: &str = r#"name, "publicKey", "userId", "credentialID", counter, "deviceType", "backedUp", transports,
    "createdAt", aaguid, id"#;

fn read(row: &tokio_postgres::Row) -> Result<Passkey, Stop> {
    Ok(Passkey {
        name: row.try_get(0)?,
        public_key: row.try_get(1)?,
        user_id: row.try_get(2)?,
        credential_id: row.try_get(3)?,
        counter: row.try_get(4)?,
        device_type: row.try_get(5)?,
        backed_up: row.try_get(6)?,
        transports: row.try_get(7)?,
        created_at: row.try_get(8)?,
        aaguid: row.try_get(9)?,
        id: row.try_get(10)?,
    })
}

async fn rows(cx: &Cx, user_id: &str) -> Result<Vec<Passkey>, Stop> {
    let sql = format!(r#"select {COLUMNS} from passkey where "userId" = $1 limit $2"#);
    let found = cx.db.all("auth.passkey.ofUser", &sql, &[&user_id.to_owned(), &MOST]).await?;
    found.iter().map(read).collect()
}

/* ── Registration ───────────────────────────────────────────────────────── */

#[derive(Serialize)]
struct Person<'a> {
    id: &'a str,
    name: &'a str,
    #[serde(rename = "displayName")]
    display_name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Challenge<'a, T> {
    r#type: &'static str,
    expected_challenge: &'a str,
    user_data: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    context: Option<Option<&'a str>>,
}

/// `z.object({ authenticatorAttachment, name, context })` of the query.
fn register_query(cx: &Cx) -> Result<[Option<String>; 3], Stop> {
    let mut issues = Vec::new();
    let found = ["authenticatorAttachment", "name", "context"].map(|name| {
        let several = cx.request.queries(name) > 1;
        let value = cx.request.query(name).map(str::to_owned);
        let what = if name == "authenticatorAttachment" {
            let known = value.as_deref().is_none_or(|value| matches!(value, "platform" | "cross-platform"));
            (several || !known).then_some(r#"Invalid option: expected one of "platform"|"cross-platform""#)
        } else {
            several.then_some("Invalid input: expected string, received array")
        };
        if let Some(what) = what {
            issues.push((format!("query.{name}"), what.to_owned()));
        }
        value
    });
    if issues.is_empty() { Ok(found) } else { Err(invalid(&issues)) }
}

/// `GET /passkey/generate-register-options`. The router has asked for a sign-in of the last ten minutes.
async fn register_options(cx: &mut Cx) -> Result<Reply, Stop> {
    #[derive(Serialize)]
    struct Party<'a> {
        name: &'a str,
        id: &'a str,
    }
    #[derive(Serialize)]
    struct Parameter {
        alg: i32,
        r#type: &'static str,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Selection<'a> {
        resident_key: &'static str,
        user_verification: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        authenticator_attachment: Option<&'a str>,
        require_resident_key: bool,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Extensions {
        cred_props: bool,
    }
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Options<'a> {
        challenge: &'a str,
        rp: Party<'a>,
        user: Person<'a>,
        pub_key_cred_params: [Parameter; 3],
        timeout: u32,
        attestation: &'static str,
        exclude_credentials: Vec<Known>,
        authenticator_selection: Selection<'a>,
        extensions: Extensions,
        hints: [&'static str; 0],
    }

    let [attachment, name, context] = register_query(cx)?;
    session::required_from_row(cx).await?;
    let user = session::required_fresh(cx).await?.user;
    let session_name = user.email.as_deref().filter(|email| !email.is_empty()).unwrap_or(&user.id);
    let exclude_credentials = credentials(cx, &user.id).await?;
    let handle = session::random_of(b"abcdefghijklmnopqrstuvwxyz0123456789", 32);
    let handle = webauthn::base64url(handle.as_bytes());
    let challenge = webauthn::base64url(&crate::id::random::<32>());
    let rp_id = rp_id(cx);
    let options = Options {
        challenge: &challenge,
        rp: Party { name: RP_NAME, id: &rp_id },
        user: Person {
            id: &handle,
            name: name.as_deref().filter(|name| !name.is_empty()).unwrap_or(session_name),
            display_name: session_name,
        },
        pub_key_cred_params: [-8, -7, -257].map(|alg| Parameter { alg, r#type: "public-key" }),
        timeout: 60_000,
        attestation: "none",
        exclude_credentials,
        authenticator_selection: Selection {
            resident_key: "preferred",
            user_verification: "preferred",
            authenticator_attachment: attachment.as_deref(),
            require_resident_key: false,
        },
        extensions: Extensions { cred_props: true },
        hints: [],
    };
    let kept = Challenge {
        r#type: "registration",
        expected_challenge: &challenge,
        user_data: Person { id: &user.id, name: session_name, display_name: session_name },
        context: Some(context.as_deref()),
    };
    keep_challenge(cx, &kept).await?;
    ok(&options)
}

fn not_registered(status: u16) -> Stop {
    refused(status, "FAILED_TO_VERIFY_REGISTRATION", "Failed to verify registration")
}

/// `resp.response.transports?.join(",") ?? ""`. None for what has no `join`.
fn transports(response: &Json) -> Option<String> {
    let list = match response.get("response").and_then(|inner| inner.get("transports")) {
        None | Some(Json::Null) => return Some(String::new()),
        Some(list) => list.as_array()?,
    };
    let parts: Option<Vec<String>> = list
        .iter()
        .map(|part| match part {
            Json::Null => Some(String::new()),
            part if part.as_str().is_some() => part.as_str().map(str::to_owned),
            part if part.as_array().is_some() || part.as_object().is_some() => None,
            part => js::stringify(part).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned()),
        })
        .collect();
    Some(parts?.join(","))
}

async fn insert(cx: &Cx, user_id: &str, name: Option<String>, made: Registered, transports: String) -> Option<Passkey> {
    let id = session::random_id(32);
    let counter = i32::try_from(made.counter).ok()?;
    // One row for a credential: of two who register the same at once, the second waits and finds it.
    let row = async {
        let tx = cx.db.begin().await?;
        let sql = "select pg_advisory_xact_lock(hashtextextended($1, 0))";
        tx.all("auth.passkey.lock", sql, &[&made.id]).await?;
        let sql = r#"select 1 from passkey where "credentialID" = $1 limit 1"#;
        if tx.one("auth.passkey.taken", sql, &[&made.id]).await?.is_some() {
            return Ok(None);
        }
        let sql = format!(
            r#"insert into passkey (id, name, "userId", "credentialID", "publicKey", counter, "deviceType", transports,
                "backedUp", "createdAt", aaguid)
            values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) returning {COLUMNS}"#
        );
        let row = tx
            .one(
                "auth.passkey.create",
                &sql,
                &[
                    &id,
                    &name,
                    &user_id.to_owned(),
                    &made.id,
                    &made.public_key,
                    &counter,
                    &made.device_type.to_owned(),
                    &transports,
                    &made.backed_up,
                    &At::now(),
                    &made.aaguid,
                ],
            )
            .await?;
        tx.commit().await?;
        Ok::<_, crate::fail::Fail>(row)
    };
    match row.await {
        Ok(row) => read(&row?).ok(),
        Err(fail) => {
            eprintln!("[passkey] failed to verify registration: {fail:?}");
            None
        }
    }
}

/// `POST /passkey/verify-registration`.
async fn verify_registration(cx: &mut Cx) -> Result<Reply, Stop> {
    let mut checks = Checks::object(&cx.request)?;
    // `response: z.any()`, which may be anything but has to be there.
    if cx.request.field("response").is_none() {
        checks.issue("response", "Invalid input: expected nonoptional, received undefined");
    }
    let name = checks.optional_string(&cx.request, "name").map(|name| js::trim(name).to_owned());
    let create_session = checks.optional_bool(&cx.request, "createSession") == Some(true);
    checks.done()?;
    session::required_from_row(cx).await?;
    let signed = session::required_fresh(cx).await?;

    let response = cx.request.field("response").cloned().unwrap_or(Json::Null);
    let origins = expected_origins(cx, Some(&response))?;
    let data = take_challenge(cx, "registration").await?;
    let member = data.get("userData").and_then(|user| user.get("id")).and_then(Json::as_str).unwrap_or_default();
    if member != signed.user.id {
        let text = "You are not allowed to register this passkey";
        return Err(refused(401, "YOU_ARE_NOT_ALLOWED_TO_REGISTER_THIS_PASSKEY", text));
    }
    let challenge = data.get("expectedChallenge").and_then(Json::as_str).ok_or_else(|| not_registered(400))?;
    let rp_id = rp_id(cx);
    let expected = Expected { challenge, origins: &origins, rp_id: &rp_id };
    let made = webauthn::register(&response, &expected).map_err(|why| {
        eprintln!("[passkey] failed to verify registration: {}", why.0);
        not_registered(400)
    })?;

    let transports = transports(&response).ok_or_else(|| not_registered(500))?;
    let name = name.filter(|name| !name.is_empty());
    let user_id = signed.user.id;
    let row = insert(cx, &user_id, name, made, transports).await.ok_or_else(|| not_registered(500))?;
    if !create_session {
        return ok(&row);
    }

    // Node writes the two in one transaction: a passkey that came without its session is taken back.
    let made = match session::create(cx, &user_id, false).await {
        Ok(made) => session::find(&cx.app, &made.token).await.ok().flatten(),
        Err(_) => None,
    };
    let Some((session, user)) = made else {
        cx.db.all("auth.passkey.takeBack", "delete from passkey where id = $1", &[&row.id]).await?;
        return Err(not_registered(500));
    };
    session::set_cookies(cx, &session, &user, None)?;

    #[derive(Serialize)]
    struct Both<'a> {
        #[serde(flatten)]
        passkey: Passkey,
        session: session::SessionRow<'a>,
        user: session::UserRow<'a>,
    }
    ok(&Both { passkey: row, session: session::SessionRow::of(&session), user: session::UserRow::of(&user) })
}

/* ── Sign-in ────────────────────────────────────────────────────────────── */

/// `GET /passkey/generate-authenticate-options`. Somebody signed in is asked for one of their own.
async fn authenticate_options(cx: &mut Cx) -> Result<Reply, Stop> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Options<'a> {
        rp_id: &'a str,
        challenge: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        allow_credentials: Option<Vec<Known>>,
        timeout: u32,
        user_verification: &'static str,
    }
    #[derive(Serialize)]
    struct Who<'a> {
        id: &'a str,
    }

    let signed = session::current(cx, false).await?;
    let user_id = signed.map(|signed| signed.user.id).unwrap_or_default();
    let allow = if user_id.is_empty() { Vec::new() } else { credentials(cx, &user_id).await? };
    let challenge = webauthn::base64url(&crate::id::random::<32>());
    let rp_id = rp_id(cx);
    let options = Options {
        rp_id: &rp_id,
        challenge: &challenge,
        allow_credentials: (!allow.is_empty()).then_some(allow),
        timeout: 60_000,
        user_verification: "preferred",
    };
    let kept = Challenge {
        r#type: "authentication",
        expected_challenge: &challenge,
        user_data: Who { id: &user_id },
        context: None,
    };
    keep_challenge(cx, &kept).await?;
    ok(&options)
}

fn not_authenticated(status: u16) -> Stop {
    refused(status, "AUTHENTICATION_FAILED", "Authentication failed")
}

/// `POST /passkey/verify-authentication`: a sign-in.
async fn verify_authentication(cx: &mut Cx) -> Result<Reply, Stop> {
    Checks::object(&cx.request)?;
    let response = match cx.request.field("response") {
        Some(response) if response.as_object().is_some() => response.clone(),
        other => {
            let what = format!("Invalid input: expected record, received {}", type_of(other));
            return Err(invalid(&[("body.response".to_owned(), what)]));
        }
    };
    let origins = expected_origins(cx, Some(&response))?;
    let data = take_challenge(cx, "authentication").await?;

    let id = response.get("id").and_then(Json::as_str);
    let found = match id {
        Some(id) => {
            let sql = format!(r#"select {COLUMNS} from passkey where "credentialID" = $1 limit 1"#);
            cx.db.one("auth.passkey.byCredential", &sql, &[&id.to_owned()]).await?
        }
        None => None,
    };
    let Some(row) = found else { return Err(refused(401, "PASSKEY_NOT_FOUND", "Passkey not found")) };
    let row = read(&row)?;

    // From here on what goes wrong is one answer.
    let challenge = data.get("expectedChallenge").and_then(Json::as_str).ok_or_else(|| not_authenticated(400))?;
    let rp_id = rp_id(cx);
    let expected = Expected { challenge, origins: &origins, rp_id: &rp_id };
    let counter = webauthn::authenticate(&response, &expected, &row.public_key, i64::from(row.counter))
        .map_err(|why| {
            eprintln!("[passkey] failed to verify authentication: {}", why.0);
            not_authenticated(400)
        })?
        .ok_or_else(|| not_authenticated(401))?;
    let counter = i32::try_from(counter).map_err(|_| not_authenticated(400))?;
    cx.db
        .all("auth.passkey.counter", "update passkey set counter = $2 where id = $1", &[&row.id, &counter])
        .await
        .map_err(|_| not_authenticated(400))?;

    let made = session::create(cx, &row.user_id, false).await.map_err(|_| not_authenticated(400))?;
    let Ok(Some((session, user))) = session::find(&cx.app, &made.token).await else {
        return Err(said(500, Some("User not found"), Some("USER_NOT_FOUND")));
    };
    session::set_cookies(cx, &session, &user, None)?;

    #[derive(Serialize)]
    struct Signed<'a> {
        session: session::SessionRow<'a>,
        user: session::UserRow<'a>,
    }
    ok(&Signed { session: session::SessionRow::of(&session), user: session::UserRow::of(&user) })
}

/* ── The member's list ──────────────────────────────────────────────────── */

/// `GET /passkey/list-user-passkeys`.
async fn list(cx: &mut Cx) -> Result<Reply, Stop> {
    let user = session::required(cx).await?.user;
    ok(&rows(cx, &user.id).await?)
}

/// `requireResourceOwnership`: the passkey of `id`, if it is the member's.
async fn owned(cx: &Cx, id: &str, user_id: &str, not_theirs: Stop) -> Result<Passkey, Stop> {
    if id.is_empty() {
        return Err(said(400, Some("Missing required parameter: id"), None));
    }
    let sql = format!("select {COLUMNS} from passkey where id = $1 limit 1");
    let row = cx.db.one("auth.passkey.byId", &sql, &[&id.to_owned()]).await?;
    let Some(row) = row else { return Err(refused(404, "PASSKEY_NOT_FOUND", "Passkey not found")) };
    let row = read(&row)?;
    if row.user_id != user_id {
        return Err(not_theirs);
    }
    Ok(row)
}

/// `POST /passkey/delete-passkey`.
async fn delete(cx: &mut Cx) -> Result<Reply, Stop> {
    #[derive(Serialize)]
    struct Done {
        status: bool,
    }
    let mut checks = Checks::object(&cx.request)?;
    let id = checks.string(&cx.request, "id").to_owned();
    checks.done()?;
    let user = session::required(cx).await?.user;
    let row = owned(cx, &id, &user.id, super::wire::empty(401)).await?;
    cx.db.all("auth.passkey.delete", "delete from passkey where id = $1", &[&row.id]).await?;
    ok(&Done { status: true })
}

/// `POST /passkey/update-passkey`: the name of one.
async fn update(cx: &mut Cx) -> Result<Reply, Stop> {
    #[derive(Serialize)]
    struct Done {
        passkey: Passkey,
    }
    let mut checks = Checks::object(&cx.request)?;
    let id = checks.string(&cx.request, "id").to_owned();
    let name = match cx.request.field("name").and_then(Json::as_str) {
        Some(name) => {
            let name = js::trim(name).to_owned();
            if name.is_empty() {
                checks.issue("name", "Too small: expected string to have >=1 characters");
            }
            name
        }
        None => checks.string(&cx.request, "name").to_owned(),
    };
    checks.done()?;
    let user = session::required(cx).await?.user;
    let text = "You are not allowed to register this passkey";
    let not_theirs = refused(401, "YOU_ARE_NOT_ALLOWED_TO_REGISTER_THIS_PASSKEY", text);
    let row = owned(cx, &id, &user.id, not_theirs).await?;
    let sql = format!("update passkey set name = $2 where id = $1 returning {COLUMNS}");
    let Some(row) = cx.db.one("auth.passkey.rename", &sql, &[&row.id, &name]).await? else {
        return Err(refused(500, "FAILED_TO_UPDATE_PASSKEY", "Failed to update passkey"));
    };
    ok(&Done { passkey: read(&row)? })
}
