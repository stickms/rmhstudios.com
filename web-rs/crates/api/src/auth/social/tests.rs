//! The ways back from another site, against a server that stands in for the providers, and beside Node's where one is
//! given: no provider is reached. Skipped without a database.
//!
//!   RUST_AUTH_DB=1 (with DATABASE_URL, BETTER_AUTH_SECRET, BETTER_AUTH_URL)
//!   RUST_AUTH_NODE=http://127.0.0.1:<port>  a Node server with the credentials below (`fake-discord`, ...) whose `fetch`
//!                                           sends the providers' hosts to RUST_AUTH_MOCK as `/<host>/<path>`
//!   RUST_AUTH_MOCK=127.0.0.1:<port>         where the stand-in listens

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Method, Request, Response, header};
use http_body_util::{BodyExt, Full};
use hyper_util::rt::TokioIo;

use super::super::{Router, answer};
use super::state::challenge;
use super::{secrets, session};
use crate::js::Json;
use crate::{App, Build};

static MOCK: OnceLock<String> = OnceLock::new();

pub fn mock() -> Option<&'static str> {
    MOCK.get().map(String::as_str)
}

/// What the stand-in knows: who a code is, and what it was asked.
#[derive(Default)]
struct Providers {
    who: Mutex<HashMap<String, (String, String)>>,
    asked: Mutex<HashMap<String, HashMap<String, String>>>,
}

fn form(text: &str) -> HashMap<String, String> {
    url::form_urlencoded::parse(text.as_bytes()).into_owned().collect()
}

impl Providers {
    fn answer(&self, path: &str, query: &str, headers: &HeaderMap, body: &str) -> (u16, String) {
        let who = self.who.lock().unwrap().clone();
        let bearer = headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer at-"))
            .unwrap_or_default()
            .to_owned();
        let profile = |part: fn(&(String, String)) -> &String| {
            who.get(&bearer).map_or((401, "{}".to_owned()), |known| (200, part(known).clone()))
        };
        match path {
            "/discord.com/api/oauth2/token" | "/github.com/login/oauth/access_token" => {
                let asked = form(body);
                let refresh = asked.get("refresh_token").and_then(|token| token.strip_prefix("rt-"));
                let code = asked.get("code").map(String::as_str).or(refresh).unwrap_or_default().to_owned();
                self.asked.lock().unwrap().insert(code.clone(), asked.clone());
                if !who.contains_key(&code) {
                    let status = if path.starts_with("/github") { 200 } else { 400 };
                    return (status, r#"{"error":"invalid_grant"}"#.to_owned());
                }
                let new = if asked.contains_key("refresh_token") { "new" } else { "" };
                let scope = if path.starts_with("/github") { "read:user,user:email" } else { "identify email" };
                (
                    200,
                    format!(
                        r#"{{"access_token":"at-{code}{new}","token_type":"Bearer","refresh_token":"rt-{code}","expires_in":3600,"scope":"{scope}"}}"#
                    ),
                )
            }
            "/discord.com/api/users/%40me" => profile(|known| &known.0),
            "/api.github.com/user" => profile(|known| &known.0),
            "/api.github.com/user/emails" => profile(|known| &known.1),
            "/steamcommunity.com/openid/login" => {
                let asked = form(body);
                let id = asked.get("openid.claimed_id").and_then(|id| id.rsplit('/').next()).unwrap_or_default();
                let valid = asked.get("openid.mode").map(String::as_str) == Some("check_authentication")
                    && who.contains_key(id);
                (200, format!("ns:http://specs.openid.net/auth/2.0\nis_valid:{valid}\n"))
            }
            "/api.steampowered.com/ISteamUser/GetPlayerSummaries/v2/" => {
                let id = form(query).get("steamids").cloned().unwrap_or_default();
                who.get(&id).map_or((200, r#"{"response":{"players":[]}}"#.to_owned()), |known| (200, known.0.clone()))
            }
            _ => (404, "{}".to_owned()),
        }
    }
}

async fn stand_in(address: &str, providers: Arc<Providers>) -> String {
    let listener = tokio::net::TcpListener::bind(address).await.expect("the stand-in's port");
    let here = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else { return };
            let providers = providers.clone();
            tokio::spawn(async move {
                let service = hyper::service::service_fn(move |request: Request<hyper::body::Incoming>| {
                    let providers = providers.clone();
                    async move {
                        let (head, body) = request.into_parts();
                        let body = body.collect().await.map(|all| all.to_bytes()).unwrap_or_default();
                        let body = String::from_utf8_lossy(&body);
                        let query = head.uri.query().unwrap_or_default();
                        let (status, text) = providers.answer(head.uri.path(), query, &head.headers, &body);
                        let mut response = Response::new(Full::new(Bytes::from(text)));
                        *response.status_mut() = http::StatusCode::from_u16(status).unwrap();
                        response.headers_mut().insert("content-type", HeaderValue::from_static("application/json"));
                        Ok::<_, std::convert::Infallible>(response)
                    }
                });
                let _ =
                    hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(stream), service).await;
            });
        }
    });
    here
}

fn app() -> Arc<App> {
    let secret = std::env::var("BETTER_AUTH_SECRET").unwrap();
    let site = std::env::var("BETTER_AUTH_URL").unwrap();
    let db = crate::db::Db::open(&std::env::var("DATABASE_URL").unwrap(), "NOT_SET").unwrap();
    let pair = |name: &str| Some((format!("fake-{name}"), format!("fake-{name}-secret")));
    let auth = super::Config {
        discord: pair("discord"),
        github: pair("github"),
        steam_key: Some("fake-steam".to_owned()),
        email: false,
        ..super::Config::from_environment(&secret, &site).unwrap()
    };
    Arc::new(App {
        read: db.clone(),
        db,
        redis: None,
        cache: crate::cache::Cache::new(None),
        limiter: crate::limit::Limiter::new(None, Some("1")),
        build: Build::default(),
        keys: crate::session::Keys::new(&secret, auth.secure),
        auth,
        origins: Vec::new(),
        trusted_hops: 1,
        micro: crate::Micro::new(None),
    })
}

/// Rust in this process, or Node over HTTP.
struct Side {
    app: Arc<App>,
    router: Router,
    node: Option<String>,
}

#[derive(Debug)]
struct Got {
    status: u16,
    /// Without the site's origin.
    location: String,
    body: String,
    /// Name and attributes of each cookie set, in order.
    cookies: Vec<String>,
}

/// The cookies of one browser.
#[derive(Default, Clone)]
struct Browser {
    cookies: Vec<(String, String)>,
}

impl Browser {
    fn header(&self) -> String {
        self.cookies.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>().join("; ")
    }

    fn take(&mut self, line: &str) {
        let (pair, rest) = line.split_once(';').unwrap_or((line, ""));
        let Some((name, value)) = pair.split_once('=') else { return };
        self.cookies.retain(|(known, _)| known != name);
        if !rest.contains("Max-Age=0") {
            self.cookies.push((name.to_owned(), value.to_owned()));
        }
    }
}

impl Side {
    async fn send(&self, browser: &mut Browser, method: Method, path: &str, body: Option<&str>) -> Got {
        let site = self.app.auth.site.clone();
        let ip = crate::id::random::<3>();
        let mut headers = HeaderMap::new();
        let mut put = |name: &'static str, value: &str| {
            headers.insert(name, HeaderValue::from_str(value).unwrap());
        };
        put("origin", &site);
        put("user-agent", "rust-auth-compare");
        put("x-forwarded-for", &format!("10.{}.{}.{}", ip[0], ip[1], ip[2].max(1)));
        if !browser.cookies.is_empty() {
            put("cookie", &browser.header());
        }
        if body.is_some() {
            put("content-type", "application/json");
        }
        let full = Full::new(Bytes::from(body.unwrap_or_default().to_owned()));
        let (status, out, body) = match &self.node {
            None => {
                let (path, query) = path.split_once('?').unwrap_or((path, ""));
                let path = format!("/api/auth{path}");
                let reply = answer(self.app.clone(), &self.router, method, &path, query, headers.into(), full).await;
                (reply.status.as_u16(), reply.headers, reply.body)
            }
            Some(node) => {
                let mut request = Request::builder().method(method).uri(format!("{node}/api/auth{path}"));
                *request.headers_mut().unwrap() = headers;
                let response = crate::outbound::send(request.body(full).unwrap(), std::time::Duration::from_secs(30))
                    .await
                    .expect("Node answers");
                let (head, body) = response.into_parts();
                (head.status.as_u16(), head.headers, body.collect().await.unwrap().to_bytes())
            }
        };
        let mut cookies = Vec::new();
        for line in out.get_all(header::SET_COOKIE) {
            let line = line.to_str().unwrap();
            browser.take(line);
            let name = line.split('=').next().unwrap();
            let attributes = line.split_once(';').map_or("", |(_, rest)| rest);
            cookies.push(format!("{name};{attributes}"));
        }
        let location = out.get(header::LOCATION).and_then(|value| value.to_str().ok()).unwrap_or_default();
        Got {
            status,
            location: location.strip_prefix(&site).unwrap_or(location).to_owned(),
            body: String::from_utf8_lossy(&body).into_owned(),
            cookies,
        }
    }

    /// Starts a flow and gives its state.
    async fn start(&self, browser: &mut Browser, path: &str, body: &str) -> (String, HashMap<String, String>) {
        let got = self.send(browser, Method::POST, path, Some(body)).await;
        assert_eq!(got.status, 200, "{path}: {}", got.body);
        let url = Json::parse(got.body.as_bytes()).unwrap().get("url").and_then(Json::as_str).unwrap().to_owned();
        let query = form(url.split_once('?').unwrap().1);
        let state = match query.get("state") {
            Some(state) => state.clone(),
            None => query["openid.return_to"].split_once("state=").unwrap().1.to_owned(),
        };
        (state, query)
    }

    async fn rows(&self, sql: &str, value: &str) -> Vec<String> {
        let sql = format!("select row_to_json(t)::text from ({sql}) t");
        let rows = self.app.db.all("test.rows", &sql, &[&value.to_owned()]).await.unwrap();
        rows.iter().map(|row| row.get(0)).collect()
    }

    /// A member's rows with everything that differs between two runs left out.
    async fn member(&self, email: &str) -> Vec<String> {
        let mut all = self
            .rows(
                r#"select name, email, "emailVerified", image, "twoFactorEnabled", "isAdmin", "isVerified",
                handle is not null as handled from "user" where email = $1"#,
                email,
            )
            .await;
        let of = r#"(select id from "user" where email = $1)"#;
        all.extend(
            self.rows(
                &format!(
                    r#"select "providerId", "accountId", scope, "idToken", password is not null as password,
                    "accessToken" ~ '^[0-9a-f]+$' as access_sealed, "refreshToken" ~ '^[0-9a-f]+$' as refresh_sealed,
                    round(extract(epoch from "accessTokenExpiresAt" - "updatedAt") / 60) as minutes,
                    "refreshTokenExpiresAt" from account where "userId" = {of} order by "providerId""#
                ),
                email,
            )
            .await,
        );
        all.extend(
            self.rows(
                &format!(
                    r#"select kind, detail, device, "sessionId" is not null as session from security_event
                    where "userId" = {of} order by kind, detail::text"#
                ),
                email,
            )
            .await,
        );
        all.extend(
            self.rows(&format!(r#"select count(*) as sessions from session where "userId" = {of}"#), email).await,
        );
        // What the account was told (`notifySignInChange`, the new-device alert): the session's id is each run's own.
        all.extend(
            self.rows(
                &format!(
                    r#"select type::text, preview, regexp_replace(link, 'revoke=.*', 'revoke=') as link
                    from notification where "userId" = {of} order by 1, 2, 3"#
                ),
                email,
            )
            .await,
        );
        all
    }

    async fn token(&self, email: &str, provider: &str) -> String {
        let sql = r#"select "accessToken" from account where "providerId" = $2
            and "userId" = (select id from "user" where email = $1)"#;
        let row = self.app.db.one("test.token", sql, &[&email.to_owned(), &provider.to_owned()]).await.unwrap();
        secrets::decrypt(&self.app.auth.secret, &row.unwrap().get::<_, String>(0)).unwrap()
    }

    /// A member with a password, made straight in the table.
    async fn insert_member(&self, email: &str, verified: bool) -> String {
        let id = session::random_id(32);
        let sql = r#"insert into "user" (id, name, email, "emailVerified", handle, "createdAt", "updatedAt")
            values ($1, 'Held', $2, $3, $4, now() - interval '1 day', now())"#;
        let handle = format!("h{}", id[..12].to_lowercase());
        self.app.db.all("test.user", sql, &[&id, &email.to_owned(), &verified, &handle]).await.unwrap();
        let sql = r#"insert into account (id, "userId", "accountId", "providerId", password, "createdAt", "updatedAt")
            values ($1, $2, $2, 'credential', 'x:y', now(), now())"#;
        self.app.db.all("test.account", sql, &[&session::random_id(32), &id]).await.unwrap();
        id
    }
}

/// What the hooks write beside an answer.
async fn settle() {
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
}

fn discord(id: &str, email: &str, verified: bool, name: &str) -> (String, String) {
    let text = format!(
        r#"{{"id":"{id}","username":"u{id}","global_name":"{name}","avatar":"abc","discriminator":"0","email":"{email}","verified":{verified}}}"#
    );
    (text, String::new())
}

/// The whole story on one side. What it returns must be the same of both.
async fn story(side: &Side, providers: &Providers) -> Vec<String> {
    let run = session::random_id(10).to_lowercase();
    let number = |n: u8| format!("9{n}{}", u64::from_le_bytes(crate::id::random::<8>()) % 1_000_000_000_000);
    let know = |key: &str, who: (String, String)| providers.who.lock().unwrap().insert(key.to_owned(), who);
    let mut seen: Vec<String> = Vec::new();
    let mut note = |what: &str, got: &Got| {
        seen.push(format!("{what}: {} {} {:?}", got.status, got.location, got.cookies));
    };
    let back =
        r#"{"provider":"discord","callbackURL":"/in?a=1","newUserCallbackURL":"/new","errorCallbackURL":"/err"}"#;

    // A new member through Discord.
    let (id, email) = (number(1), format!("d-{run}@example.test"));
    let code = format!("c1{run}");
    know(&code, discord(&id, &email.to_uppercase(), true, "Dis Cord"));
    let mut browser = Browser::default();
    let (state, _) = side.start(&mut browser, "/sign-in/social", back).await;
    let kept = browser.clone();
    let path = format!("/callback/discord?code={code}&state={state}");
    let got = side.send(&mut browser, Method::GET, &path, None).await;
    assert_eq!((got.status, got.location.as_str()), (302, "/new"), "{got:?}");
    note("new", &got);
    let asked = providers.asked.lock().unwrap()[&code].clone();
    let mut asked: Vec<String> = asked.into_iter().map(|(name, value)| format!("{name}={value}")).collect();
    asked.sort();
    note("replayed", &side.send(&mut kept.clone(), Method::GET, &path, None).await);
    settle().await;
    let mut rows = side.member(&email).await;
    assert!(rows.len() >= 4, "{rows:?}");
    assert_eq!(side.token(&email, "discord").await, format!("at-{code}"));
    let asked = asked.join("&").replace(&run, "<run>").replace(&side.app.auth.site, "<site>");

    // The same account again, with another name and address: the name follows, the address stays.
    let code = format!("c2{run}");
    know(&code, discord(&id, &format!("moved-{run}@example.test"), true, "Renamed"));
    let mut browser = Browser::default();
    let (state, _) = side.start(&mut browser, "/sign-in/social", back).await;
    let got = side.send(&mut browser, Method::GET, &format!("/callback/discord?code={code}&state={state}"), None).await;
    note("again", &got);
    settle().await;
    rows.extend(side.member(&email).await);
    let signed_in = browser.clone();

    // A state from another browser, one that ran out, and a provider's own refusal.
    let mut browser = Browser::default();
    let (state, _) = side.start(&mut browser, "/sign-in/social", back).await;
    let path = format!("/callback/discord?code={code}&state={state}");
    note("no cookie", &side.send(&mut Browser::default(), Method::GET, &path, None).await);
    let mut other = Browser::default();
    side.start(&mut other, "/sign-in/social", back).await;
    note("foreign cookie", &side.send(&mut other, Method::GET, &path, None).await);
    let denied = format!("/callback/discord?error=access_denied&error_description=No+thanks&state={state}");
    note("denied", &side.send(&mut browser, Method::GET, &denied, None).await);
    for (what, query) in [("no code", ""), ("bad code", "code=nothing&")] {
        let (state, _) = side.start(&mut browser, "/sign-in/social", back).await;
        note(
            what,
            &side.send(&mut browser, Method::GET, &format!("/callback/discord?{query}state={state}"), None).await,
        );
    }
    let (state, _) = side.start(&mut browser, "/sign-in/social", back).await;
    note("unknown", &side.send(&mut browser, Method::GET, &format!("/callback/nope?code=a&state={state}"), None).await);
    let (state, _) = side.start(&mut browser, "/sign-in/social", back).await;
    let sql = r#"update verification set value = regexp_replace(value, '"expiresAt":\d+', '"expiresAt":1')
        where identifier = $1 returning id"#;
    side.app.db.all("test.old", sql, &[&format!("auth-state:{state}")]).await.unwrap();
    note(
        "run out",
        &side.send(&mut browser, Method::GET, &format!("/callback/discord?code={code}&state={state}"), None).await,
    );

    // An address that has an account: joined only where both sides have confirmed it.
    for (what, ours, theirs) in
        [("unconfirmed here", false, true), ("unconfirmed there", true, false), ("joined", true, true)]
    {
        let email = format!("{}-{run}@example.test", what.replace(' ', "-"));
        side.insert_member(&email, ours).await;
        let code = format!("{}{run}", what.replace(' ', ""));
        know(&code, discord(&number(2), &email, theirs, "Held New"));
        let mut browser = Browser::default();
        let (state, _) = side.start(&mut browser, "/sign-in/social", back).await;
        note(
            what,
            &side.send(&mut browser, Method::GET, &format!("/callback/discord?code={code}&state={state}"), None).await,
        );
        settle().await;
        rows.extend(side.member(&email).await);
    }

    // GitHub, with PKCE and the address from its list.
    let (email, code) = (format!("g-{run}@example.test"), format!("g1{run}"));
    let profile =
        format!(r#"{{"id":{},"login":"ghost","name":null,"email":null,"avatar_url":"https://a.test/i"}}"#, number(3));
    let emails = format!(
        r#"[{{"email":"x@example.test","primary":false,"verified":false}},{{"email":"{email}","primary":true,"verified":true}}]"#
    );
    know(&code, (profile, emails));
    let mut browser = Browser::default();
    let (state, query) = side.start(&mut browser, "/sign-in/social", r#"{"provider":"github"}"#).await;
    let got = side.send(&mut browser, Method::GET, &format!("/callback/github?code={code}&state={state}"), None).await;
    note("github", &got);
    let verifier = providers.asked.lock().unwrap()[&code]["code_verifier"].clone();
    assert_eq!(challenge(&verifier), query["code_challenge"]);
    settle().await;
    rows.extend(side.member(&email).await);

    // Signing in on the way to an app: what the app asked goes over in the state, and the answer is the app's.
    let expires = crate::js::At::now().0 / 1000 + 600;
    let asked_by_app = format!("client_id=nothing&exp={expires}&response_type=code");
    let sig = side.app.keys.signature(&asked_by_app);
    let signed = url::form_urlencoded::Serializer::new(asked_by_app).append_pair("sig", &sig).finish();
    let code = format!("a1{run}");
    know(&code, discord(&id, &format!("d-{run}@example.test"), true, "Renamed"));
    let mut app_browser = Browser::default();
    let body = format!(r#"{{"provider":"discord","callbackURL":"/in","oauth_query":"{signed}"}}"#);
    let (state, _) = side.start(&mut app_browser, "/sign-in/social", &body).await;
    let path = format!("/callback/discord?code={code}&state={state}");
    let mut got = side.send(&mut app_browser, Method::GET, &path, None).await;
    // The signature and the time of the answer are each run's own.
    got.body = got.body.split("sig=").next().unwrap_or_default().to_owned();
    got.location = got.location.split("sig=").next().unwrap_or_default().to_owned();
    note("to an app", &got);
    let body = got.body;
    seen.push(format!("to an app, body: {body}"));
    let mut note = |what: &str, got: &Got| {
        seen.push(format!("{what}: {} {} {:?}", got.status, got.location, got.cookies));
    };
    settle().await;

    // Connecting from Settings.
    let member = format!("d-{run}@example.test");
    let mut browser = signed_in.clone();
    let linking = r#"{"provider":"github","callbackURL":"/s","errorCallbackURL":"/s?x=1"}"#;
    let (profile, other) = (number(4), format!("other-{run}@example.test"));
    let code = format!("l1{run}");
    know(
        &code,
        (
            format!(r#"{{"id":{profile},"login":"second","email":"{other}","avatar_url":"https://a.test/j"}}"#),
            format!(r#"[{{"email":"{other}","primary":true,"verified":true}}]"#),
        ),
    );
    for what in ["connect", "connect again"] {
        let (state, _) = side.start(&mut browser, "/link-social", linking).await;
        note(
            what,
            &side.send(&mut browser, Method::GET, &format!("/callback/github?code={code}&state={state}"), None).await,
        );
    }
    settle().await;
    rows.extend(side.member(&member).await);
    // Somebody else's.
    let mut theirs = Browser::default();
    let code2 = format!("o1{run}");
    know(&code2, discord(&number(5), &format!("o-{run}@example.test"), true, "Other"));
    let (state, _) = side.start(&mut theirs, "/sign-in/social", back).await;
    side.send(&mut theirs, Method::GET, &format!("/callback/discord?code={code2}&state={state}"), None).await;
    let (state, _) = side.start(&mut theirs, "/link-social", linking).await;
    note(
        "taken",
        &side.send(&mut theirs, Method::GET, &format!("/callback/github?code={code}&state={state}"), None).await,
    );
    // The session that asked has ended.
    let (state, _) = side.start(&mut theirs, "/link-social", linking).await;
    let sql = r#"delete from session where "userId" = (select id from "user" where email = $1) returning id"#;
    side.app.db.all("test.end", sql, &[&format!("o-{run}@example.test")]).await.unwrap();
    note(
        "ended",
        &side.send(&mut theirs, Method::GET, &format!("/callback/github?code={code}&state={state}"), None).await,
    );

    // The tokens: read, refreshed, and the profile behind them.
    let listed = side.send(&mut browser, Method::GET, "/list-accounts", None).await;
    let listed = Json::parse(listed.body.as_bytes()).unwrap();
    let account = |provider: &str| {
        let found = listed
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one.get("providerId").and_then(Json::as_str) == Some(provider));
        found.and_then(|one| one.get("id")).and_then(Json::as_str).unwrap().to_owned()
    };
    let ask = format!(r#"{{"accountId":"{}"}}"#, account("discord"));
    let mut body = |what: &str, got: Got| {
        // Times and the run's own names differ.
        let parts = got.body.split('"');
        let timed = |part: &str| part.len() == 24 && part.ends_with('Z') && part.starts_with("20");
        let mut text = parts.map(|part| if timed(part) { "<time>" } else { part }).collect::<Vec<_>>().join("\"");
        text = text.replace(&run, "<run>");
        for one in listed.as_array().unwrap() {
            text = text.replace(one.get("id").and_then(Json::as_str).unwrap(), "<account>");
        }
        for one in [&id, &profile] {
            text = text.replace(one.as_str(), "<subject>");
        }
        rows.push(format!("{what}: {} {text}", got.status));
    };
    body("token", side.send(&mut browser, Method::POST, "/get-access-token", Some(&ask)).await);
    body("refresh", side.send(&mut browser, Method::POST, "/refresh-token", Some(&ask)).await);
    let sql = r#"update account set "accessTokenExpiresAt" = now() at time zone 'utc' where id = $1 returning id"#;
    side.app.db.all("test.stale", sql, &[&account("discord")]).await.unwrap();
    body("stale token", side.send(&mut browser, Method::POST, "/get-access-token", Some(&ask)).await);
    let info = format!("/account-info?accountId={}", account("github"));
    body("info", side.send(&mut browser, Method::GET, &info, None).await);
    let info = format!("/account-info?accountId={}", account("discord"));
    body("info discord", side.send(&mut browser, Method::GET, &info, None).await);
    let gone = format!(r#"{{"accountId":"{}"}}"#, account("github"));
    body("unlink", side.send(&mut browser, Method::POST, "/unlink-account", Some(&gone)).await);
    settle().await;
    rows.extend(side.member(&member).await);

    // Steam: a new member, a forged answer, and connecting.
    let steam_id = |n: u8| format!("7656119{n}{:09}", u64::from_le_bytes(crate::id::random::<8>()) % 1_000_000_000);
    let assertion = |state: &str, id: &str| {
        let claimed = format!("https://steamcommunity.com/openid/id/{id}");
        let return_to = format!("{}/steam/callback?state={state}", side.app.auth.base());
        let query = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs([
                ("state", state),
                ("openid.ns", "http://specs.openid.net/auth/2.0"),
                ("openid.mode", "id_res"),
                ("openid.op_endpoint", "https://steamcommunity.com/openid/login"),
                ("openid.claimed_id", claimed.as_str()),
                ("openid.identity", claimed.as_str()),
                ("openid.return_to", return_to.as_str()),
                ("openid.response_nonce", "n"),
                ("openid.assoc_handle", "1"),
                ("openid.signed", "op_endpoint,claimed_id,identity,return_to,response_nonce,assoc_handle"),
                ("openid.sig", "c2ln"),
            ])
            .finish();
        format!("/steam/callback?{query}")
    };
    let (mine, forged) = (steam_id(1), steam_id(2));
    let player = format!(
        r#"{{"response":{{"players":[{{"steamid":"{mine}","personaname":"  Gabe  ","avatarfull":"https://a.test/g"}}]}}}}"#
    );
    know(&mine, (player, String::new()));
    let flow = r#"{"callbackURL":"/in","newUserCallbackURL":"/new","errorCallbackURL":"/err?error=old&b=2"}"#;
    let mut steam = Browser::default();
    for (what, id) in [("steam new", &mine), ("steam again", &mine), ("steam forged", &forged)] {
        let (state, _) = side.start(&mut steam, "/sign-in/steam", flow).await;
        note(what, &side.send(&mut steam, Method::GET, &assertion(&state, id), None).await);
    }
    let (state, _) = side.start(&mut steam, "/sign-in/steam", flow).await;
    note(
        "cancelled",
        &side.send(&mut steam, Method::GET, &format!("/steam/callback?state={state}&openid.mode=cancel"), None).await,
    );
    settle().await;
    rows.extend(side.member(&format!("{mine}@steam.placeholder.invalid")).await);
    let linked = steam_id(3);
    know(&linked, (String::from("{}"), String::new()));
    for (what, id) in [("steam connect", &linked), ("steam taken", &mine)] {
        let (state, _) =
            side.start(&mut browser, "/link/steam", r#"{"callbackURL":"/s","errorCallbackURL":"/e"}"#).await;
        note(what, &side.send(&mut browser, Method::GET, &assertion(&state, id), None).await);
    }
    settle().await;
    rows.extend(side.member(&member).await);

    let mut all = seen;
    all.push(asked);
    all.extend(rows);
    all.into_iter()
        .map(|line| {
            let mut line = line.replace(&run, "<run>");
            for one in [&id, &mine, &linked, &profile] {
                line = line.replace(one.as_str(), "<subject>");
            }
            // Any other number of the run.
            let mut out = String::new();
            let mut digits = String::new();
            for c in line.chars().chain(['\n']) {
                if c.is_ascii_digit() {
                    digits.push(c);
                    continue;
                }
                out.push_str(if digits.len() > 10 { "<number>" } else { &digits });
                digits.clear();
                if c != '\n' {
                    out.push(c);
                }
            }
            // Ids.
            let ids = out.split('"').map(|part| {
                let id = part.len() == 32 && part.bytes().all(|b| b.is_ascii_alphanumeric());
                if id { "<id>" } else { part }
            });
            ids.collect::<Vec<_>>().join("\"")
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_ways_back_do_what_nodes_do() {
    if std::env::var("RUST_AUTH_DB").is_err() {
        return;
    }
    let providers = Arc::new(Providers::default());
    let address = std::env::var("RUST_AUTH_MOCK").unwrap_or_else(|_| "127.0.0.1:0".to_owned());
    MOCK.set(stand_in(&address, providers.clone()).await).unwrap();
    let side = |node: Option<String>| Side {
        app: app(),
        router: Router { routes: super::routes(), counts: Mutex::default() },
        node,
    };
    let rust = story(&side(None), &providers).await;
    crate::settled().await;
    let Ok(node) = std::env::var("RUST_AUTH_NODE") else {
        println!("{}", rust.join("\n"));
        return;
    };
    let node = story(&side(Some(node)), &providers).await;
    for (at, (rust, node)) in rust.iter().zip(&node).enumerate() {
        assert_eq!(rust, node, "line {at}");
    }
    assert_eq!(rust.len(), node.len());
    println!("{}", rust.join("\n"));
}
