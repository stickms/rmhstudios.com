//! Cloud sync of a Dunesday marathon plan (`lib/dunesday/api`, `lib/dunesday/sync.server.ts`): the owner's copy, what it
//! posts to Discord and stopping. A plan is whoever holds its edit token. Turning sync on and saving a plan read it as the
//! page does, with the clock of the reader's time zone, or post to Discord, and are Node's, as are the feeds.

use http::Method;
use serde::Serialize;
use sha2::{Digest, Sha256};
use url::Url;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid;

const TOKEN_HEADER: &str = "x-dunesday-token";
const HOSTS: [&str; 4] = ["discord.com", "discordapp.com", "ptb.discord.com", "canary.discord.com"];

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/dunesday/sync/$feedId", plan).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::DELETE, "/api/dunesday/sync/$feedId", stop).for_whom(Who::Unasked).limit(WRITE),
        endpoint(Method::PUT, "/api/dunesday/sync/$feedId/discord", discord).for_whom(Who::Unasked).limit(WRITE),
    ]
}

fn missing() -> Fail {
    Reply::error(404, "That synced plan does not exist.").into()
}

struct Plan {
    feed: String,
    state: Any,
    time_zone: String,
    webhook: Option<String>,
    daily: bool,
    progress: bool,
    name: Option<String>,
}

const PLAN: &str = r#""feedId", state, "timeZone", "discordWebhookUrl", "discordDaily", "discordProgress",
    "discordName", "editTokenHash""#;

impl Plan {
    fn of(row: &tokio_postgres::Row) -> Result<Plan, Fail> {
        Ok(Plan {
            feed: row.try_get(0)?,
            state: row.try_get(1)?,
            time_zone: row.try_get(2)?,
            webhook: row.try_get(3)?,
            daily: row.try_get(4)?,
            progress: row.try_get(5)?,
            name: row.try_get(6)?,
        })
    }
}

fn token_matches(token: Option<&str>, hash: &str) -> bool {
    let Some(token) = token.filter(|token| !token.is_empty() && js::len(token) <= 100) else { return false };
    let mine: String = Sha256::digest(token.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect();
    mine.len() == hash.len() && mine.bytes().zip(hash.bytes()).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

/// The plan of this address, if the request holds its edit token. A wrong token and no plan answer alike.
async fn owned(ctx: &Ctx) -> Result<Plan, Fail> {
    let feed = ctx.param("feedId");
    let fits = (8..=32).contains(&feed.len()) && feed.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b));
    if !fits {
        return Err(missing());
    }
    let sql = format!(r#"select {PLAN} from dunesday_plan where "feedId" = $1"#);
    let row = ctx.db.one("dunesdayPlan.owned", &sql, &[&feed]).await?.ok_or_else(missing)?;
    if !token_matches(ctx.header(TOKEN_HEADER).as_deref(), &row.try_get::<_, String>(7)?) {
        return Err(missing());
    }
    Plan::of(&row)
}

/* ───────────── the state ───────────── */

fn is_day(value: &Any) -> bool {
    value.as_str().is_some_and(|day| {
        day.len() == 10
            && day.bytes().enumerate().all(|(at, b)| if at == 4 || at == 7 { b == b'-' } else { b.is_ascii_digit() })
    })
}

fn finite(value: Option<&Any>) -> Option<f64> {
    value.and_then(Any::as_f64).filter(|number| number.is_finite())
}

fn count(value: &Any) -> bool {
    finite(Some(value)).is_some_and(|number| number >= 0.0)
}

fn within(value: Option<&Any>, lowest: f64, highest: f64, otherwise: &Any) -> Any {
    finite(value).map_or_else(|| otherwise.clone(), |number| Any::Number(number.clamp(lowest, highest)))
}

fn text(text: &str) -> Any {
    Any::String(text.to_owned())
}

fn object(fields: Vec<(&str, Any)>) -> Any {
    Any::Object(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

/// An object as JavaScript keeps its keys, those that are numbers first.
fn keyed(fields: Vec<(String, Any)>) -> Result<Any, Fail> {
    Any::parse(&js::stringify(&Any::Object(fields))?).ok_or_else(|| Fail::broke("the plan cannot be read back"))
}

/// `Object.entries(value)` for what is an object or a list.
fn entries(value: Option<&Any>) -> Vec<(String, Any)> {
    match value {
        Some(Any::Object(fields)) => fields.clone(),
        Some(Any::Array(items)) => items.iter().enumerate().map(|(at, item)| (at.to_string(), item.clone())).collect(),
        _ => Vec::new(),
    }
}

fn record(value: Option<&Any>, keep: fn(&Any) -> bool) -> Result<Any, Fail> {
    keyed(entries(value).into_iter().filter(|(_, value)| keep(value)).collect())
}

fn custom_title(value: &Any) -> Option<Any> {
    let id = value.get("id")?.as_str().filter(|id| id.starts_with("custom-"))?;
    let title = value.get("title")?.as_str()?;
    let minutes = finite(value.get("minutes")).filter(|minutes| *minutes >= 0.0)?;
    let round = |number: f64| (number + 0.5).floor();
    let mut fields = vec![
        ("id", text(js::head(id, 40))),
        ("title", text(js::head(title, 80))),
        ("minutes", Any::Number(round(minutes).min(6000.0))),
    ];
    if let Some(episodes) = finite(value.get("episodes")).filter(|episodes| *episodes >= 1.0) {
        fields.push(("episodes", Any::Number(round(episodes).min(200.0))));
    }
    Some(object(fields))
}

/// `hydrateState`: a stored plan on top of the one nobody has changed. A field that is not what it should be is the
/// default's.
fn hydrate(raw: &Any, unchanged: &Any) -> Result<Any, Fail> {
    let of = |value: &Any, name: &str| {
        value.get(name).cloned().ok_or_else(|| Fail::broke("the build has no Dunesday plan"))
    };
    let base = of(unchanged, "settings")?;
    let today = text(&At::now().to_string()[..10]);
    let settings = raw.get("settings");
    let setting = |name: &str| settings.and_then(|settings| settings.get(name));
    let day = |name: &str, otherwise: Any| setting(name).filter(|value| is_day(value)).cloned().unwrap_or(otherwise);
    let flag = |value: Option<&Any>, otherwise: Any| {
        value.filter(|value| value.as_bool().is_some()).cloned().unwrap_or(otherwise)
    };
    let chosen = |value: Option<&Any>, names: &[&str], otherwise: Any| {
        value.filter(|value| value.as_str().is_some_and(|text| names.contains(&text))).cloned().unwrap_or(otherwise)
    };
    let weights = match setting("weekdayWeights").and_then(Any::as_array).filter(|weights| weights.len() == 7) {
        Some(weights) => Any::Array(weights.iter().map(|w| within(Some(w), 0.0, 4.0, &Any::Number(1.0))).collect()),
        None => of(&base, "weekdayWeights")?,
    };
    let skip = setting("skipDates").and_then(Any::as_array).unwrap_or_default();
    let custom = raw.get("customOrder").and_then(Any::as_array).unwrap_or_default();
    let titles = raw.get("customTitles").and_then(Any::as_array).unwrap_or_default();

    let mut included: Vec<(String, Any)> = entries(unchanged.get("included"));
    for (id, value) in entries(raw.get("included")).into_iter().filter(|(_, value)| value.as_bool().is_some()) {
        match included.iter_mut().find(|(known, _)| *known == id) {
            Some(known) => known.1 = value,
            None => included.push((id, value)),
        }
    }
    let watch_time = raw.get("watchTime").filter(|time| {
        time.as_str().is_some_and(|time| {
            time.len() == 5
                && time.bytes().enumerate().all(|(at, b)| if at == 2 { b == b':' } else { b.is_ascii_digit() })
        })
    });
    Ok(object(vec![
        ("v", Any::Number(1.0)),
        (
            "settings",
            object(vec![
                ("startDate", day("startDate", today)),
                ("deadline", day("deadline", of(&base, "deadline")?)),
                ("mode", chosen(setting("mode"), &["pace", "fit"], of(&base, "mode")?)),
                ("minutesPerDay", within(setting("minutesPerDay"), 5.0, 1440.0, &of(&base, "minutesPerDay")?)),
                ("weekdayWeights", weights),
                ("skipDates", Any::Array(skip.iter().filter(|day| is_day(day)).take(120).cloned().collect())),
                ("overrunPct", within(setting("overrunPct"), 0.0, 100.0, &of(&base, "overrunPct")?)),
                ("splitFilms", flag(setting("splitFilms"), of(&base, "splitFilms")?)),
            ]),
        ),
        ("order", chosen(raw.get("order"), &["story", "custom"], text("release"))),
        ("dunePlacement", chosen(raw.get("dunePlacement"), &["start", "mixed"], text("end"))),
        (
            "customOrder",
            Any::Array(custom.iter().filter(|id| id.as_str().is_some()).take(200).cloned().collect()),
        ),
        ("included", keyed(included)?),
        ("watched", record(raw.get("watched"), is_day)?),
        ("episodesWatched", record(raw.get("episodesWatched"), count)?),
        ("runtimeOverrides", record(raw.get("runtimeOverrides"), count)?),
        ("customTitles", Any::Array(titles.iter().filter_map(custom_title).take(30).collect())),
        ("autoReplan", flag(raw.get("autoReplan"), of(unchanged, "autoReplan")?)),
        ("watchTime", watch_time.cloned().map_or_else(|| of(unchanged, "watchTime"), Ok)?),
        ("night", flag(raw.get("night"), of(unchanged, "night")?)),
        ("spoilerShield", flag(raw.get("spoilerShield"), of(unchanged, "spoilerShield")?)),
    ]))
}

/* ───────────── the view ───────────── */

/// `maskWebhookUrl`: enough to know it by, not enough to post with.
fn mask(url: &str) -> String {
    let Ok(url) = Url::parse(url) else { return "a webhook".to_owned() };
    let parts: Vec<&str> = url.path().split('/').filter(|part| !part.is_empty()).collect();
    let token = parts.last().copied().unwrap_or("");
    let id = parts.len().checked_sub(2).map_or("", |at| parts[at]);
    let units: Vec<u16> = token.encode_utf16().collect();
    let end = String::from_utf16_lossy(&units[units.len().saturating_sub(4)..]);
    format!("{}/…/{id}/…{end}", url.host_str().unwrap_or(""))
}

#[derive(Serialize)]
struct Discord {
    webhook: Option<String>,
    daily: bool,
    progress: bool,
    name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    feed_id: String,
    state: Any,
    time_zone: String,
    discord: Discord,
}

fn view(ctx: &Ctx, plan: Plan) -> Result<View, Fail> {
    Ok(View {
        feed_id: plan.feed,
        state: hydrate(&plan.state, &ctx.build.dunesday_state)?,
        time_zone: plan.time_zone,
        discord: Discord {
            webhook: plan.webhook.filter(|url| !url.is_empty()).map(|url| mask(&url)),
            daily: plan.daily,
            progress: plan.progress,
            name: plan.name,
        },
    })
}

async fn plan(ctx: Ctx, (): ()) -> Result<Json<View>, Fail> {
    // A build that does not say what an unchanged plan is leaves the read to Node.
    if ctx.build.dunesday_state.get("settings").is_none() {
        return Err(Fail::Node);
    }
    let plan = owned(&ctx).await?;
    Ok(Json(view(&ctx, plan)?))
}

#[derive(Serialize)]
struct Stopped {
    ok: bool,
}

async fn stop(ctx: Ctx, (): ()) -> Result<Json<Stopped>, Fail> {
    let plan = owned(&ctx).await?;
    ctx.db.all("dunesdayPlan.delete", r#"delete from dunesday_plan where "feedId" = $1"#, &[&plan.feed]).await?;
    Ok(Json(Stopped { ok: true }))
}

struct Settings {
    /// None keeps the webhook, and `Some(None)` removes it.
    webhook: Option<Option<String>>,
    daily: bool,
    progress: bool,
    name: Option<String>,
}

impl Input for Settings {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let webhook = fields.nullable("webhookUrl", valid::text(0..=500))?;
        let name = fields.must("name", |value| {
            if value.is_null() { Ok(None) } else { valid::text(0..=40)(value).map(Some) }
        })?;
        Ok(Settings {
            webhook: webhook.map(|url| url.filter(|url| !url.is_empty()).map(str::to_owned)),
            daily: fields.must("daily", valid::boolean)?,
            progress: fields.must("progress", valid::boolean)?,
            name: name.map(|name| js::trim(name).to_owned()).filter(|name| !name.is_empty()),
        })
    }
}

/// `validateWebhookUrl`: the address to keep, or what to tell whoever pasted it.
fn webhook(raw: &str) -> Result<String, &'static str> {
    let trimmed = js::trim(raw);
    if trimmed.is_empty() {
        return Err("Paste a Discord webhook URL.");
    }
    if js::len(trimmed) > 500 {
        return Err("That URL is too long to be a webhook.");
    }
    let url = Url::parse(trimmed).map_err(|_| "That is not a valid URL.")?;
    if url.scheme() != "https" {
        return Err("The webhook URL must start with https://.");
    }
    if !url.host_str().is_some_and(|host| HOSTS.contains(&host)) {
        return Err("That is not a Discord URL. It should be on discord.com.");
    }
    if !is_webhook_path(url.path()) {
        return Err("That looks like a Discord link but not a webhook. In Discord: \
            Channel Settings → Integrations → Webhooks → Copy Webhook URL.");
    }
    let path = url.path();
    Ok(format!("{}{}", url.origin().ascii_serialization(), path.strip_suffix('/').unwrap_or(path)))
}

/// `^\/api\/(v\d+\/)?webhooks\/\d+\/[\w-]+\/?$`.
fn is_webhook_path(path: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let Some(rest) = path.strip_prefix("/api/") else { return false };
    let rest = match rest.strip_prefix('v').and_then(|rest| rest.split_once('/')) {
        Some((version, rest)) if digits(version) => rest,
        _ => rest,
    };
    let Some(rest) = rest.strip_prefix("webhooks/") else { return false };
    let Some((id, token)) = rest.split_once('/') else { return false };
    let token = token.strip_suffix('/').unwrap_or(token);
    digits(id) && !token.is_empty() && token.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}

async fn discord(ctx: Ctx, settings: Settings) -> Result<Json<View>, Fail> {
    let plan = owned(&ctx).await?;
    // The answer holds the plan, so a build that cannot make it writes nothing.
    hydrate(&plan.state, &ctx.build.dunesday_state)?;
    let url = match &settings.webhook {
        Some(Some(raw)) => Some(Some(webhook(raw).map_err(|why| Reply::error(400, why))?)),
        other => other.clone(),
    };
    let mut sql = Sql::new("update dunesday_plan set ");
    let (daily, progress) = (sql.arg(settings.daily), sql.arg(settings.progress));
    let (name, now) = (sql.arg(settings.name), sql.arg(At::now()));
    sql.push(&format!(
        r#""discordDaily" = {daily}, "discordProgress" = {progress}, "discordName" = {name}, "updatedAt" = {now}"#
    ));
    if let Some(url) = url {
        let url = sql.arg(url);
        sql.push(&format!(r#", "discordWebhookUrl" = {url}"#));
    }
    let feed = sql.arg(plan.feed);
    sql.push(&format!(r#" where "feedId" = {feed} returning {PLAN}"#));
    let row = sql.one(&ctx.db, "dunesdayPlan.discord").await?.ok_or_else(|| Fail::broke("no plan to update"))?;
    Ok(Json(view(&ctx, Plan::of(&row)?)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_webhook_is_taken_as_node_takes_it() {
        let good = "https://discord.com/api/v10/webhooks/12/a_b-C/?wait=true#x";
        assert_eq!(webhook(good).as_deref(), Ok("https://discord.com/api/v10/webhooks/12/a_b-C"));
        assert!(webhook("https://discord.com.evil.test/api/webhooks/1/a").is_err());
        assert!(webhook("http://discord.com/api/webhooks/1/a").is_err());
        assert!(webhook("https://discord.com/api/webhooks/x/a").is_err());
        assert_eq!(mask("https://discord.com/api/webhooks/12/abcdefgh"), "discord.com/…/12/…efgh");
    }
}
