//! A key's owner's webhooks (`app/routes/api/v1/webhooks*.ts`). Nothing here calls the address: that is the queue's.

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::developer::{Dev, scope, v1};
use crate::endpoint::Endpoint;
use crate::fail::Fail;
use crate::js::{self, At, Json};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        v1(Method::GET, "/api/v1/webhooks", scope("manage:webhooks"), list),
        v1(Method::POST, "/api/v1/webhooks", scope("manage:webhooks").idempotent(), create),
        v1(Method::GET, "/api/v1/webhooks/$id", scope("manage:webhooks"), one),
        v1(Method::PATCH, "/api/v1/webhooks/$id", scope("manage:webhooks"), change),
        v1(Method::DELETE, "/api/v1/webhooks/$id", scope("manage:webhooks").idempotent(), remove),
    ]
}

/// `validateWebhookUrl`: why an address is not one to send to. It resolves no name: delivery guards that.
pub fn wrong_address(raw: &str) -> Option<&'static str> {
    let Ok(url) = url::Url::parse(raw) else { return Some("url must be a valid absolute URL.") };
    if url.scheme() != "https" {
        return Some("url must use https.");
    }
    let host = url.host_str().unwrap_or_default().to_lowercase();
    let in_172 = host
        .strip_prefix("172.")
        .and_then(|rest| rest.split_once('.'))
        .is_some_and(|(second, _)| second.len() == 2 && second.parse::<u8>().is_ok_and(|n| (16..=31).contains(&n)));
    let private = matches!(host.as_str(), "localhost" | "0.0.0.0" | "::1")
        || host.ends_with(".local")
        || ["127.", "10.", "192.168.", "169.254."].iter().any(|start| host.starts_with(start))
        || in_172;
    private.then_some("url must not point at a private or local address.")
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Hook {
    id: String,
    url: String,
    events: Vec<String>,
    description: Option<String>,
    enabled: bool,
    failure_count: i32,
    last_delivery_at: Option<At>,
    created_at: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    recent_deliveries: Option<Vec<Delivery>>,
    /// Told once, when the endpoint is made.
    #[serde(skip_serializing_if = "Option::is_none")]
    secret: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Delivery {
    id: String,
    event: String,
    status: String,
    attempts: i32,
    response_status: Option<i32>,
    error: Option<String>,
    created_at: At,
    delivered_at: Option<At>,
}

const HOOK: &str = r#"id, url, events, description, enabled, "failureCount", "lastDeliveryAt", "createdAt""#;

fn hook(row: &Row) -> Result<Hook, Fail> {
    Ok(Hook {
        id: row.try_get(0)?,
        url: row.try_get(1)?,
        events: row.try_get(2)?,
        description: row.try_get(3)?,
        enabled: row.try_get(4)?,
        failure_count: row.try_get(5)?,
        last_delivery_at: row.try_get(6)?,
        created_at: row.try_get(7)?,
        recent_deliveries: None,
        secret: None,
    })
}

#[derive(Serialize)]
struct Data {
    data: Vec<Hook>,
}

async fn list(dev: Dev) -> Result<Reply, Fail> {
    let sql = format!(r#"select {HOOK} from webhook_endpoint where "userId" = $1 order by "createdAt" desc, id asc"#);
    let rows = dev.db.all("v1.webhooks", &sql, &[&dev.user_id]).await?;
    dev.json(&Data { data: rows.iter().map(hook).collect::<Result<_, _>>()? })
}

/// `createSchema` and `patchSchema`, with Zod's words for the first thing wrong.
struct Asked {
    url: Option<String>,
    events: Option<Vec<String>>,
    /// The inner `None` for `null`.
    description: Option<Option<String>>,
    enabled: Option<bool>,
}

fn kind(value: Option<&Json>) -> &'static str {
    match value {
        None => "undefined",
        Some(Json::Null) => "null",
        Some(Json::Bool(_)) => "boolean",
        Some(Json::Number(n)) if n.is_infinite() => "Infinity",
        Some(Json::Number(_)) => "number",
        Some(Json::String(_)) => "string",
        Some(Json::Array(_)) => "array",
        Some(Json::Object(_)) => "object",
    }
}

fn expected(what: &str, value: Option<&Json>) -> String {
    format!("Invalid input: expected {what}, received {}", kind(value))
}

fn asked(body: &Json, creating: bool) -> Result<Asked, String> {
    if body.as_object().is_none() {
        return Err(expected("object", Some(body)));
    }
    let url = match body.get("url") {
        None if !creating => None,
        value => {
            let text = value.and_then(Json::as_str).ok_or_else(|| expected("string", value))?;
            // `z.string().url()` hands on the text trimmed and without tabs and line ends.
            let url: String = js::trim(text).chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
            if url::Url::parse(&url).is_err() {
                return Err("Invalid URL".to_owned());
            }
            Some(url)
        }
    };
    let events = match body.get("events") {
        None if !creating => None,
        value => {
            let list = value.and_then(Json::as_array).ok_or_else(|| expected("array", value))?;
            let texts = list
                .iter()
                .map(|item| item.as_str().map(str::to_owned).ok_or_else(|| expected("string", Some(item))))
                .collect::<Result<Vec<_>, _>>()?;
            if creating && texts.is_empty() {
                return Err("Too small: expected array to have >=1 items".to_owned());
            }
            Some(texts)
        }
    };
    let description = match body.get("description") {
        None => None,
        Some(Json::Null) if !creating => Some(None),
        value => {
            let text = value.and_then(Json::as_str).ok_or_else(|| expected("string", value))?;
            if js::points(text) > 200 {
                return Err("Too big: expected string to have <=200 characters".to_owned());
            }
            Some(Some(text.to_owned()))
        }
    };
    let enabled = match body.get("enabled").filter(|_| !creating) {
        None => None,
        Some(value) => Some(value.as_bool().ok_or_else(|| expected("boolean", Some(value)))?),
    };
    Ok(Asked { url, events, description, enabled })
}

/// `normalizeWebhookEvents`: the known ones and `*`, each once.
pub fn events_of(known: &[String], asked: &[String]) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for raw in asked {
        let name = js::trim(raw);
        if (name == "*" || known.iter().any(|event| event == name)) && !kept.iter().any(|one| one == name) {
            kept.push(name.to_owned());
        }
    }
    kept
}

const NO_EVENT: &str = r#"Provide at least one valid event name (or ["*"])."#;

fn invalid(dev: &Dev, why: &str) -> Result<Reply, Fail> {
    Ok(dev.error_as("invalid_request", why, 400))
}

async fn create(dev: Dev) -> Result<Reply, Fail> {
    let asked = match asked(&dev.read_json(), true) {
        Ok(asked) => asked,
        Err(why) => return invalid(&dev, &why),
    };
    let url = asked.url.unwrap_or_default();
    if let Some(why) = wrong_address(&url) {
        return invalid(&dev, why);
    }
    let events = events_of(&dev.build.developer.webhook_events, &asked.events.unwrap_or_default());
    if events.is_empty() {
        return invalid(&dev, NO_EVENT);
    }
    let sql = r#"select count(*) from webhook_endpoint where "userId" = $1"#;
    let count = dev.db.one("v1.webhooks.count", sql, &[&dev.user_id]).await?;
    if count.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 10 {
        return invalid(&dev, "You can register at most 10 webhook endpoints.");
    }
    let secret = new_secret()?;
    let description = asked.description.flatten();
    let sql = format!(
        r#"insert into webhook_endpoint (id, "userId", url, events, description, secret, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7) returning {HOOK}"#
    );
    let (id, now) = (crate::id::cuid(), At::now());
    let args: [&dyn Arg; 7] = [&id, &dev.user_id, &url, &events, &description, &secret, &now];
    let row = dev.db.one("v1.webhooks.create", &sql, &args).await?.ok_or_else(|| Fail::broke("no webhook"))?;
    dev.json_as(201, &Hook { secret: Some(secret), ..hook(&row)? })
}

/// `generateWebhookSecret`.
pub fn new_secret() -> Result<String, Fail> {
    use base64::Engine;
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).map_err(Fail::broke)?;
    Ok(format!("whsec_{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)))
}

fn no_webhook(dev: &Dev) -> Result<Reply, Fail> {
    Ok(dev.error_as("not_found", "Webhook not found.", 404))
}

/// The owner's endpoint. Another's is as missing as none.
async fn own(dev: &Dev) -> Result<Option<Hook>, Fail> {
    let id = dev.param("id").to_owned();
    let sql = format!(r#"select {HOOK} from webhook_endpoint where id = $1 and "userId" = $2"#);
    let args: [&dyn Arg; 2] = [&id, &dev.user_id];
    dev.db.one("v1.webhooks.one", &sql, &args).await?.as_ref().map(hook).transpose()
}

async fn one(dev: Dev) -> Result<Reply, Fail> {
    let Some(found) = own(&dev).await? else { return no_webhook(&dev) };
    let sql = r#"select id, event, status::text, attempts, "responseStatus", error, "createdAt", "deliveredAt"
        from webhook_delivery where "endpointId" = $1 order by "createdAt" desc, id asc limit 20"#;
    let deliveries = dev
        .db
        .all("v1.webhooks.deliveries", sql, &[&found.id])
        .await?
        .iter()
        .map(|row| {
            Ok(Delivery {
                id: row.try_get(0)?,
                event: row.try_get(1)?,
                status: row.try_get(2)?,
                attempts: row.try_get(3)?,
                response_status: row.try_get(4)?,
                error: row.try_get(5)?,
                created_at: row.try_get(6)?,
                delivered_at: row.try_get(7)?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    dev.json(&Hook { recent_deliveries: Some(deliveries), ..found })
}

async fn change(dev: Dev) -> Result<Reply, Fail> {
    if own(&dev).await?.is_none() {
        return no_webhook(&dev);
    }
    let asked = match asked(&dev.read_json(), false) {
        Ok(asked) => asked,
        Err(why) => return invalid(&dev, &why),
    };
    let mut sql = Sql::new("update webhook_endpoint set");
    let now = sql.arg(At::now());
    sql.push(&format!(r#" "updatedAt" = {now}"#));
    if let Some(url) = asked.url {
        if let Some(why) = wrong_address(&url) {
            return invalid(&dev, why);
        }
        let url = sql.arg(url);
        sql.push(&format!(", url = {url}"));
    }
    if let Some(events) = asked.events {
        let events = events_of(&dev.build.developer.webhook_events, &events);
        if events.is_empty() {
            return invalid(&dev, NO_EVENT);
        }
        let events = sql.arg(events);
        sql.push(&format!(", events = {events}"));
    }
    if let Some(description) = asked.description {
        let description = sql.arg(description);
        sql.push(&format!(", description = {description}"));
    }
    if let Some(enabled) = asked.enabled {
        let value = sql.arg(enabled);
        sql.push(&format!(", enabled = {value}"));
        if enabled {
            sql.push(r#", "failureCount" = 0"#);
        }
    }
    let (id, me) = (sql.arg(dev.param("id").to_owned()), sql.arg(dev.user_id.clone()));
    sql.push(&format!(r#" where id = {id} and "userId" = {me}"#));
    // What an admin switched off stays off: the condition is in the write.
    if asked.enabled == Some(true) {
        sql.push(r#" and "adminDisabledAt" is null"#);
    }
    sql.push(&format!(" returning {HOOK}"));
    match sql.one(&dev.db, "v1.webhooks.update").await? {
        Some(row) => dev.json(&hook(&row)?),
        None if asked.enabled == Some(true) => {
            Ok(dev.error_as("conflict", "An admin turned this webhook off. It stays off until they lift it.", 409))
        }
        None => no_webhook(&dev),
    }
}

async fn remove(dev: Dev) -> Result<Reply, Fail> {
    let id = dev.param("id").to_owned();
    let sql = r#"delete from webhook_endpoint where id = $1 and "userId" = $2 returning id"#;
    let args: [&dyn Arg; 2] = [&id, &dev.user_id];
    if dev.db.all("v1.webhooks.delete", sql, &args).await?.is_empty() {
        return no_webhook(&dev);
    }
    Ok(dev.no_content())
}
