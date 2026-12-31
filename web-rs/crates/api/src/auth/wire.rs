//! What Better Auth and the router under it (better-call) make of a request and of an answer: the body, the errors, the
//! cookies and the checks of what a body holds.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};

use crate::App;
use crate::client_ip::header as read_header;
use crate::fail::Fail;
use crate::js::{self, Json};
use crate::reply::Reply;
use crate::session::{self, Cookies};

/// Why a handler did not give its answer.
#[derive(Debug)]
pub enum Stop {
    /// `throw new APIError(status, { message, code })`, and `ctx.redirect`.
    Said(Box<Reply>),
    Broke(Fail),
}

impl From<Fail> for Stop {
    fn from(fail: Fail) -> Stop {
        Stop::Broke(fail)
    }
}

impl From<tokio_postgres::Error> for Stop {
    fn from(error: tokio_postgres::Error) -> Stop {
        Stop::Broke(error.into())
    }
}

impl From<serde_json::Error> for Stop {
    fn from(error: serde_json::Error) -> Stop {
        Stop::Broke(error.into())
    }
}

/// An answer of `status` whose body is `value` as `JSON.stringify` writes it.
pub fn answer<T: serde::Serialize + ?Sized>(status: u16, value: &T) -> Result<Reply, Stop> {
    let mut reply = Reply::json(value)?;
    reply.status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    Ok(reply)
}

/// `ctx.json(value)`.
pub fn ok<T: serde::Serialize + ?Sized>(value: &T) -> Result<Reply, Stop> {
    answer(200, value)
}

#[derive(serde::Serialize)]
struct Said<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'a str>,
}

/// `new APIError(status, { message, code })`: the body in that order.
pub fn refused(status: u16, code: &str, message: &str) -> Stop {
    said(status, Some(message), Some(code))
}

/// The same where one of the two is not there.
pub fn said(status: u16, message: Option<&str>, code: Option<&str>) -> Stop {
    let body = js::stringify(&Said { message, code }).unwrap_or_default();
    Stop::Said(Box::new(bare(status, body.into())))
}

/// `new APIError(status)` with no body.
pub fn empty(status: u16) -> Stop {
    Stop::Said(Box::new(bare(status, Bytes::new())))
}

/// An answer of JSON whose bytes are `body`.
pub fn bare(status: u16, body: Bytes) -> Reply {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let mut reply = Reply { status, headers: HeaderMap::new(), body, stream: None };
    reply.headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
    reply
}

/// `ctx.redirect(url)`: a 302 with no body.
pub fn redirect(url: &str) -> Reply {
    let mut reply = Reply { status: StatusCode::FOUND, headers: HeaderMap::new(), body: Bytes::new(), stream: None };
    if let Ok(value) = HeaderValue::from_bytes(url.as_bytes()) {
        reply.headers.insert(header::LOCATION, value);
    }
    reply
}

/// `ctx.getSignedCookie`, `ctx.getCookie` read these.
pub struct Request {
    pub method: Method,
    /// Behind `/api/auth`, with its slash.
    pub path: String,
    /// The parts of the path that vary, by their names in the route.
    pub params: Vec<(&'static str, String)>,
    /// `url.searchParams`, in order.
    pub query: Vec<(String, String)>,
    pub headers: Arc<HeaderMap>,
    /// The body as the router parsed it: `None` when there is none. A form is an object of texts.
    pub body: Option<Json>,
}

impl Request {
    /// The last of several, as a query object made by the router would hold a single one. Better Auth refuses a list
    /// where it wants a text, so a handler that cares asks `queries`.
    pub fn query(&self, name: &str) -> Option<&str> {
        self.query.iter().find(|(known, _)| known == name).map(|(_, value)| value.as_str())
    }

    pub fn queries(&self, name: &str) -> usize {
        self.query.iter().filter(|(known, _)| known == name).count()
    }

    pub fn param(&self, name: &str) -> &str {
        self.params.iter().find(|(known, _)| *known == name).map_or("", |(_, value)| value)
    }

    pub fn header(&self, name: &str) -> Option<String> {
        read_header(&self.headers, name)
    }

    /// A field of the body.
    pub fn field(&self, name: &str) -> Option<&Json> {
        self.body.as_ref().and_then(|body| body.get(name))
    }

    /// A field of the body that is a text.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.field(name).and_then(Json::as_str)
    }
}

/// How a cookie is set.
#[derive(Clone, Copy, Debug)]
pub struct CookieOptions {
    pub max_age: Option<i64>,
    /// `httpOnly`, which every cookie of Better Auth has but one that says otherwise.
    pub http_only: bool,
}

/// The `Set-Cookie` lines of an answer, in the order they are written. Each is the whole line after `name=`.
#[derive(Default, Debug)]
pub struct Jar(Vec<(String, String)>);

/// `serializeCookieValue` with the attributes every cookie of this site has: `Path=/`, `SameSite=Lax`, `Secure` on https.
fn line(value: &str, options: CookieOptions, secure: bool) -> String {
    let mut line = value.to_owned();
    if let Some(age) = options.max_age.filter(|age| *age >= 0) {
        line.push_str(&format!("; Max-Age={age}"));
    }
    line.push_str("; Path=/");
    if options.http_only {
        line.push_str("; HttpOnly");
    }
    if secure {
        line.push_str("; Secure");
    }
    line.push_str("; SameSite=Lax");
    line
}

impl Jar {
    /// `headers.append('set-cookie', …)`.
    pub fn set(&mut self, name: &str, encoded: &str, options: CookieOptions, secure: bool) {
        self.0.push((name.to_owned(), line(encoded, options, secure)));
    }

    /// `removeSetCookieEntries`: what is waiting under this name, or a part of it, is taken back.
    pub fn take_back(&mut self, name: &str) {
        self.0
            .retain(|(known, _)| known != name && !known.strip_prefix(name).is_some_and(|rest| rest.starts_with('.')));
    }

    /// The value last written under `name`, without its attributes (`parseSetCookieHeader`).
    pub fn last(&self, name: &str) -> Option<&str> {
        let (_, line) = self.0.iter().rev().find(|(known, _)| known == name)?;
        line.split(';').next()
    }

    /// A line for a cookie whose attributes are not the site's usual ones: all after `name=`.
    pub fn put(&mut self, name: &str, line: String) {
        self.0.push((name.to_owned(), line));
    }

    pub fn has(&self, name: &str) -> bool {
        self.0
            .iter()
            .any(|(known, _)| known == name || known.strip_prefix(name).is_some_and(|rest| rest.starts_with('.')))
    }

    pub fn write(&self, headers: &mut HeaderMap) {
        for (name, rest) in &self.0 {
            if let Ok(value) = HeaderValue::from_bytes(format!("{name}={rest}").as_bytes()) {
                headers.append(header::SET_COOKIE, value);
            }
        }
    }
}

/// One request and the answer as it grows.
pub struct Cx {
    pub app: Arc<App>,
    pub request: Request,
    /// The body as it came, for what must see a form's names twice (`request.clone().text()`).
    pub raw: Bytes,
    pub jar: Jar,
    /// Headers the answer has whatever it is (`ctx.setHeader`).
    pub headers: Vec<(HeaderName, String)>,
    cookies: Cookies,
    /// The session this request has read, so that it is read once (`ctx.context.session`).
    pub session: Option<super::session::Signed>,
    /// What the handler made of this request that the hooks behind it need.
    pub made: super::hooks::Made,
}

pub type Running<'a> = Pin<Box<dyn Future<Output = Result<Reply, Stop>> + Send + 'a>>;
pub type Run = for<'a> fn(&'a mut Cx) -> Running<'a>;

impl std::ops::Deref for Cx {
    type Target = App;
    fn deref(&self) -> &App {
        &self.app
    }
}

impl Cx {
    pub fn new(app: Arc<App>, request: Request) -> Cx {
        let cookies = Cookies::read(&request.header("cookie").unwrap_or_default());
        Cx {
            app,
            request,
            raw: Bytes::new(),
            jar: Jar::default(),
            headers: Vec::new(),
            cookies,
            session: None,
            made: Default::default(),
        }
    }

    pub fn set_header(&mut self, name: HeaderName, value: impl Into<String>) {
        let value = value.into();
        self.headers.retain(|(known, _)| *known != name);
        self.headers.push((name, value));
    }

    /// The name of a cookie of Better Auth's: `better-auth.<short>`, with `__Secure-` on https.
    pub fn cookie_name(&self, short: &str) -> String {
        format!("{}better-auth.{short}", if self.app.auth.secure { "__Secure-" } else { "" })
    }

    pub(crate) fn cookies(&self) -> &Cookies {
        &self.cookies
    }

    /// `ctx.getCookie`.
    pub fn cookie(&self, short: &str) -> Option<String> {
        self.cookies.get(&self.cookie_name(short)).filter(|value| !value.is_empty()).map(str::to_owned)
    }

    /// `ctx.getSignedCookie`: the value, if the signature is ours.
    pub fn signed_cookie(&self, short: &str) -> Option<String> {
        self.app.keys.signed_cookie(&self.cookies, &self.cookie_name(short))
    }

    /// `ctx.setCookie`: the value as `encodeURIComponent` writes it.
    pub fn set_cookie(&mut self, short: &str, value: &str, options: CookieOptions) {
        let name = self.cookie_name(short);
        let secure = self.app.auth.secure;
        self.jar.set(&name, &js::encode_component(value), options, secure);
    }

    /// `ctx.setSignedCookie`: `<value>.<signature>`.
    pub fn set_signed_cookie(&mut self, short: &str, value: &str, max_age: Option<i64>) {
        let signed = format!("{value}.{}", self.app.keys.signature(value));
        self.set_cookie(short, &signed, CookieOptions { max_age, http_only: true });
    }

    /// `expireCookie`.
    pub fn expire_cookie(&mut self, short: &str) {
        let name = self.cookie_name(short);
        self.jar.take_back(&name);
        self.set_cookie(short, "", CookieOptions { max_age: Some(0), http_only: true });
    }

    /// The request's parts of a cookie that was too long for one: `name`, `name.0`, `name.1`.
    pub fn cookie_parts(&self, short: &str) -> Vec<String> {
        let name = self.cookie_name(short);
        self.cookies.names().filter(|known| session::is_part(known, &name)).map(str::to_owned).collect()
    }
}

/// `[body.field] message; …`, a 400 `VALIDATION_ERROR` as zod's issues read. Each issue is (path below `body`, message).
pub fn invalid(issues: &[(String, String)]) -> Stop {
    let message = issues.iter().map(|(at, what)| format!("[{at}] {what}")).collect::<Vec<_>>().join("; ");
    refused(400, "VALIDATION_ERROR", &message)
}

/// zod's `received <type>`.
pub fn type_of(value: Option<&Json>) -> &'static str {
    match value {
        None => "undefined",
        Some(Json::Null) => "null",
        Some(value) => match value {
            Json::Null => "null",
            _ if value.as_str().is_some() => "string",
            _ if value.as_bool().is_some() => "boolean",
            _ if value.as_f64().is_some() => "number",
            _ if value.as_array().is_some() => "array",
            _ => "object",
        },
    }
}

/// What a `z.object` of texts and booleans says of a body, field by field in the order the schema names them.
#[derive(Default)]
pub struct Checks {
    issues: Vec<(String, String)>,
}

impl Checks {
    /// `z.object(…)` itself: a body that is not an object.
    pub fn object(request: &Request) -> Result<Checks, Stop> {
        match &request.body {
            Some(body) if body.as_object().is_some() => Ok(Checks::default()),
            other => Err(invalid(&[(
                "body".to_owned(),
                format!("Invalid input: expected object, received {}", type_of(other.as_ref())),
            )])),
        }
    }

    pub fn expected(&mut self, name: &str, kind: &str, value: Option<&Json>) {
        let what = format!("Invalid input: expected {kind}, received {}", type_of(value));
        self.issues.push((format!("body.{name}"), what));
    }

    pub fn issue(&mut self, name: &str, what: &str) {
        self.issues.push((format!("body.{name}"), what.to_owned()));
    }

    /// `z.string()`.
    pub fn string<'a>(&mut self, request: &'a Request, name: &str) -> &'a str {
        match request.field(name) {
            Some(value) if value.as_str().is_some() => value.as_str().unwrap_or_default(),
            other => {
                self.expected(name, "string", other);
                ""
            }
        }
    }

    /// `z.string().optional()`.
    pub fn optional_string<'a>(&mut self, request: &'a Request, name: &str) -> Option<&'a str> {
        let value = request.field(name)?;
        if value.as_str().is_none() {
            self.expected(name, "string", Some(value));
        }
        value.as_str()
    }

    /// `z.boolean().optional()`.
    pub fn optional_bool(&mut self, request: &Request, name: &str) -> Option<bool> {
        let value = request.field(name)?;
        if value.as_bool().is_none() {
            self.expected(name, "boolean", Some(value));
        }
        value.as_bool()
    }

    pub fn done(self) -> Result<(), Stop> {
        if self.issues.is_empty() { Ok(()) } else { Err(invalid(&self.issues)) }
    }
}
