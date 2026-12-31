//! The account itself: the name and picture, the session's own fields, deletion (which Better Auth is not set up for),
//! `/ok` and `/error`. Passwords are in `password`, addresses and their confirmation in `email`.

mod email;
pub(super) mod mail;
mod password;
pub(super) mod stripe;

use serde::Serialize;
use url::form_urlencoded;

use super::passwords::{NAME_MAX, bad_image, bad_input, bad_name, is_site_image, user_by_id};
use super::session::{self, User};
use super::wire::{Checks, Cx, Request, Stop, bare, empty, invalid, ok, redirect, said, type_of};
use super::{Route, origin, route};
use crate::js::{self, At, Json};
use crate::reply::Reply;

pub use email::send_verification_code;

pub fn routes() -> Vec<Route> {
    let mut routes = vec![
        route!(GET, "/ok", alive).ready(),
        route!(GET, "/error", error).ready(),
        route!(POST, "/update-user", update_user).ready(),
        route!(POST, "/update-session", update_session).ready(),
        route!(POST, "/delete-user", delete_user).ready(),
        route!(GET, "/delete-user/callback", delete_user_callback).ready(),
    ];
    routes.extend(password::routes());
    routes.extend(email::routes());
    routes
}

#[derive(Serialize)]
struct Status {
    status: bool,
}

/// `{ status: true }`.
fn done() -> Result<Reply, Stop> {
    ok(&Status { status: true })
}

/// `ctx.redirect`, as the router sends one that was thrown.
fn sent_to(url: &str) -> Reply {
    let mut reply = redirect(url);
    reply.headers.insert(http::header::CONTENT_TYPE, http::HeaderValue::from_static("application/json"));
    reply
}

/// The `z.string()`s and `z.string().optional()`s of a query, in the order of the schema: a name that is there twice is
/// an array to zod. `(name, needed)`.
fn query<const N: usize>(request: &Request, fields: [(&str, bool); N]) -> Result<[Option<String>; N], Stop> {
    let mut issues = Vec::new();
    let values = fields.map(|(name, needed)| {
        let found = match request.queries(name) {
            0 if !needed => return None,
            0 => "undefined",
            1 => return request.query(name).map(str::to_owned),
            _ => "array",
        };
        issues.push((format!("query.{name}"), format!("Invalid input: expected string, received {found}")));
        None
    });
    if issues.is_empty() { Ok(values) } else { Err(invalid(&issues)) }
}

async fn alive(_cx: &mut Cx) -> Result<Reply, Stop> {
    #[derive(Serialize)]
    struct Out {
        ok: bool,
    }
    ok(&Out { ok: true })
}

/// `/error`, in production: to the home page with the code. (Node's development server draws a page of its own.)
async fn error(cx: &mut Cx) -> Result<Reply, Stop> {
    let request = &cx.request;
    let given = |name: &str| request.query(name).filter(|value| !value.is_empty());
    let code = given("error")
        .filter(|code| code.chars().all(|c| c.is_ascii_alphanumeric() || "'_-".contains(c)))
        .unwrap_or("UNKNOWN");
    let mut params = form_urlencoded::Serializer::new(String::new());
    params.append_pair("error", code);
    if let Some(description) = given("error_description") {
        params.append_pair("error_description", description);
    }
    Ok(redirect(&format!("/?{}", params.finish())))
}

/// `hooks.before` for `/change-email`, which Node runs before anything else, the recent sign-in rule too: nobody may
/// claim an address that stands in for a provider that gives none.
pub(super) fn refuse_placeholder(request: &Request) -> Result<(), Stop> {
    if request.text("newEmail").is_some_and(super::effects::is_placeholder) {
        return Err(said(400, Some("Enter a valid email address."), None));
    }
    Ok(())
}

/// `assertAuthUserInput` for `/update-user` (`lib/auth/user-writes.server.ts`), which runs before anything else: a
/// name and a picture of the site, and no other field.
fn update_user_hook(request: &Request) -> Result<(), Stop> {
    let fields = match &request.body {
        None | Some(Json::Null) => return Ok(()),
        Some(body) => match body.as_object() {
            Some(fields) => fields,
            None => {
                let kind = type_of(Some(body));
                return Err(bad_name(&format!("Invalid input: expected object, received {kind}")));
            }
        },
    };
    if let Some(name) = request.field("name") {
        match name.as_str() {
            Some(name) if js::len(js::trim(name)) > NAME_MAX => {
                return Err(bad_name(&format!("Display name must be at most {NAME_MAX} characters")));
            }
            Some(name) if js::trim(name).is_empty() => return Err(bad_name("Display name cannot be empty")),
            Some(_) => {}
            None => return Err(bad_name(&format!("Invalid input: expected string, received {}", type_of(Some(name))))),
        }
    }
    if let Some(image) = request.field("image")
        && !image.is_null()
        && !image.as_str().is_some_and(is_site_image)
    {
        return Err(bad_image());
    }
    if fields.iter().any(|(name, _)| name != "name" && name != "image") {
        return Err(bad_input("FIELD_NOT_ALLOWED", "Only your name can be changed here."));
    }
    Ok(())
}

/// `z.record(z.string(), z.any())`.
fn record(request: &Request) -> Result<(), Stop> {
    match &request.body {
        Some(body) if body.as_object().is_some() => Ok(()),
        other => Err(invalid(&[(
            "body".to_owned(),
            format!("Invalid input: expected record, received {}", type_of(other.as_ref())),
        )])),
    }
}

fn nothing_to_update() -> Stop {
    said(400, Some("No fields to update"), None)
}

async fn update_user(cx: &mut Cx) -> Result<Reply, Stop> {
    update_user_hook(&cx.request)?;
    record(&cx.request)?;
    let signed = session::required(cx).await?;
    let name = cx.request.text("name").map(str::to_owned);
    // A null takes the picture away, and no field leaves it.
    let image = cx.request.field("image").map(|image| image.as_str().map(str::to_owned));
    if name.is_none() && image.is_none() {
        return Err(nothing_to_update());
    }
    let sql = r#"update "user" set name = coalesce($2, name), image = case when $3 then $4 else image end,
        "updatedAt" = $5 where id = $1 returning 1"#;
    cx.db
        .one(
            "auth.user.update",
            sql,
            &[&signed.user.id, &name, &image.is_some(), &image.clone().flatten(), &At::now()],
        )
        .await?;
    let user = match user_by_id(cx, &signed.user.id).await? {
        Some(user) => {
            stripe::sync_email(&user).await;
            user
        }
        // The member is gone: the cookie says what was asked, as Node's does.
        None => User {
            name: name.or_else(|| signed.user.name.clone()),
            image: image.unwrap_or_else(|| signed.user.image.clone()),
            ..signed.user.clone()
        },
    };
    session::set_cookies(cx, &signed.session, &user, None)?;
    done()
}

/// No field of a session is one a caller may set, so there is never anything to update.
async fn update_session(cx: &mut Cx) -> Result<Reply, Stop> {
    record(&cx.request)?;
    session::required(cx).await?;
    Err(nothing_to_update())
}

/// `user.deleteUser` is not enabled (the site deletes accounts through `/api/account`): checked, then not found.
async fn delete_user(cx: &mut Cx) -> Result<Reply, Stop> {
    let request = &cx.request;
    let mut checks = Checks::object(request)?;
    for field in ["callbackURL", "password", "token"] {
        checks.optional_string(request, field);
    }
    checks.done()?;
    session::required_from_row(cx).await?;
    Err(empty(404))
}

async fn delete_user_callback(cx: &mut Cx) -> Result<Reply, Stop> {
    let [_, callback] = query(&cx.request, [("token", true), ("callbackURL", false)])?;
    origin::require_may_go(&cx.app.auth, callback.as_deref().unwrap_or_default(), "callbackURL")?;
    Ok(bare(404, r#"{"message":"Not found","code":"NOT_FOUND"}"#.into()))
}
