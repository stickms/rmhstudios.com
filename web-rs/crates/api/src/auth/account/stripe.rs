//! What `@better-auth/stripe` does to a customer when a member is made or their address changes (its `databaseHooks`).
//! Nothing here fails the request. Without `STRIPE_SECRET_KEY` nothing is sent.

use std::time::Duration;

use bytes::Bytes;
use http::Method;
use http_body_util::{BodyExt, Full, Limited};
use url::form_urlencoded;

use crate::App;
use crate::fail::Fail;
use crate::js::{At, Json};
use crate::session::User;

async fn call(key: &str, method: Method, path: &str, form: String) -> Result<Json, Fail> {
    let request = http::Request::builder()
        .method(method)
        .uri(format!("https://api.stripe.com/v1/{path}"))
        .header("authorization", format!("Bearer {key}"))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Full::new(Bytes::from(form)))
        .map_err(Fail::broke)?;
    let response = crate::outbound::send(request, Duration::from_secs(10)).await?;
    let status = response.status();
    let body = Limited::new(response.into_body(), 256 * 1024).collect().await.map_err(Fail::broke)?;
    if !status.is_success() {
        return Err(Fail::broke(format_args!("Stripe answered {}", status.as_u16())));
    }
    Json::parse(&body.to_bytes()).ok_or_else(|| Fail::broke("Stripe answered no JSON"))
}

fn key() -> Option<String> {
    std::env::var("STRIPE_SECRET_KEY").ok().filter(|key| !key.is_empty())
}

/// `user.update.after`: the customer's address is the member's.
pub async fn sync_email(user: &User) {
    let (Some(key), Some(customer), Some(email)) = (key(), &user.stripe_customer_id, &user.email) else { return };
    let path = format!("customers/{}", crate::js::encode_component(customer));
    let done = async {
        let found = call(&key, Method::GET, &path, String::new()).await?;
        let deleted = found.get("deleted").and_then(Json::as_bool) == Some(true);
        if !deleted && found.get("email").and_then(Json::as_str) != Some(email) {
            let form = form_urlencoded::Serializer::new(String::new()).append_pair("email", email).finish();
            call(&key, Method::POST, &path, form).await?;
        }
        Ok::<(), Fail>(())
    };
    if let Err(fail) = done.await {
        eprintln!("[auth] could not sync the address to Stripe: {fail:?}");
    }
}

/// `user.create.after` with `createCustomerOnSignUp`, for a member whose address is not confirmed: Node then adopts no
/// customer it finds, so one is made. (A member made with a confirmed address is linked to an unclaimed customer of
/// that address by Node, which this does not do.)
pub async fn create_customer(app: &App, user_id: &str, email: &str, name: &str) {
    let Some(key) = key() else { return };
    let form = form_urlencoded::Serializer::new(String::new())
        .append_pair("email", email)
        .append_pair("name", name)
        .append_pair("metadata[userId]", user_id)
        .append_pair("metadata[customerType]", "user")
        .finish();
    let done = async {
        let made = call(&key, Method::POST, "customers", form).await?;
        let id = made.get("id").and_then(Json::as_str).ok_or_else(|| Fail::broke("a customer without an id"))?;
        let sql = r#"update "user" set "stripeCustomerId" = $2, "updatedAt" = $3 where id = $1 returning 1"#;
        app.db.one("auth.user.stripe", sql, &[&user_id.to_owned(), &id.to_owned(), &At::now()]).await?;
        Ok::<(), Fail>(())
    };
    if let Err(fail) = done.await {
        eprintln!("[auth] failed to create a Stripe customer: {fail:?}");
    }
}
