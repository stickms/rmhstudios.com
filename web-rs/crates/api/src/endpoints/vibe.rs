//! A page or widget that was made by asking for it, ready to run (`getVibeRunnable`, `lib/rmhvibe/tweaks.ts`).

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LIVE_LIST, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, Json as Any};
use crate::limit::READ;
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/vibe/page/$slug", page)
            .for_whom(Who::Unasked)
            .limit(READ)
            .cached(LIVE_LIST)
            .not_micro(),
    ]
}

struct Version(Option<String>);

impl Input for Version {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let version = given.query.text("versionId", 0..=40)?;
        Ok(Version(version.filter(|version| !version.is_empty()).map(str::to_owned)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Runnable {
    slug: String,
    version_id: String,
    title: String,
    description: Option<String>,
    html: String,
    kind: &'static str,
    thumbnail_url: Option<String>,
    tweak_values: Any,
    tweak_spec: Vec<Any>,
}

async fn page(ctx: Ctx, Version(version): Version) -> Result<Json<Runnable>, Fail> {
    let missing = || Fail::from(Reply::error(404, "Not found"));
    let sql = r#"select id, slug, status, kind, title, prompt, "thumbnailUrl", "tweakValues" from vibe_page
        where slug = $1"#;
    let page = ctx.db.one("vibePage.runnable", sql, &[&ctx.param("slug")]).await?.ok_or_else(missing)?;
    let status: &str = page.try_get(2)?;
    // A named version was finished when it was written, so it outlives a later rebuild. The latest needs a ready page,
    // and one that moderation removed runs nowhere.
    if version.is_none() && status != "ready" || status == "removed" {
        return Err(missing());
    }
    let id: &str = page.try_get(0)?;
    let sql = r#"select id, title, description, html, "tweakSpec" from vibe_page_version
        where "pageId" = $1 and ($2::text is null or id = $2) order by "createdAt" desc, id limit 1"#;
    let row = ctx.db.one("vibePageVersion.runnable", sql, &[&id, &version]).await?.ok_or_else(missing)?;
    let (spec, keys) = tweak_spec(&row.try_get::<_, Option<Any>>(4)?.unwrap_or_default());
    let saved: Any = page.try_get::<_, Option<Any>>(7)?.unwrap_or_default();
    let first = |title: Option<String>| title.filter(|title| !title.is_empty());
    let title = match first(row.try_get(1)?).or(first(page.try_get(4)?)) {
        Some(title) => title,
        None => page.try_get(5)?,
    };
    Ok(Json(Runnable {
        slug: page.try_get(1)?,
        version_id: row.try_get(0)?,
        title,
        description: row.try_get(2)?,
        html: row.try_get(3)?,
        kind: if page.try_get::<_, &str>(3)? == "widget" { "widget" } else { "page" },
        thumbnail_url: page.try_get(6)?,
        tweak_values: tweak_values(&keys, &saved),
        tweak_spec: spec,
    }))
}

/// What a value of one tweak may be.
enum Takes {
    Color,
    Toggle,
    Range(f64, f64),
    Select(Vec<String>),
}

fn is_color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn finite(value: Option<&Any>) -> Option<f64> {
    value.and_then(Any::as_f64).filter(|number| number.is_finite())
}

const MOST_TWEAKS: usize = 8;

/// `parseTweakSpec`: the knobs that are whole, each key once, and what each takes.
fn tweak_spec(raw: &Any) -> (Vec<Any>, Vec<(String, Takes)>) {
    let (mut spec, mut keys): (Vec<Any>, Vec<(String, Takes)>) = (Vec::new(), Vec::new());
    for item in raw.as_array().unwrap_or_default() {
        if spec.len() >= MOST_TWEAKS {
            break;
        }
        if let Some((knob, key, takes)) = tweak(item)
            && !keys.iter().any(|(known, _)| *known == key)
        {
            spec.push(knob);
            keys.push((key, takes));
        }
    }
    (spec, keys)
}

fn tweak(raw: &Any) -> Option<(Any, String, Takes)> {
    let key = raw.get("key")?.as_str()?;
    let is_key =
        (1..=32).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
    if !is_key {
        return None;
    }
    let label = js::head(js::trim(raw.get("label")?.as_str()?), 40);
    if label.is_empty() {
        return None;
    }
    let kind = raw.get("type")?.as_str()?;
    let default = raw.get("default");
    let text = |text: &str| Any::String(text.to_owned());
    let mut fields = vec![("key", text(key)), ("label", text(label)), ("type", text(kind))];
    let takes = match kind {
        "color" => {
            fields.push(("default", text(default?.as_str().filter(|color| is_color(color))?)));
            Takes::Color
        }
        "toggle" => {
            fields.push(("default", Any::Bool(default?.as_bool()?)));
            Takes::Toggle
        }
        "range" => {
            let (min, max) = (finite(raw.get("min"))?, finite(raw.get("max"))?);
            if min >= max {
                return None;
            }
            fields.push(("default", Any::Number(finite(default)?.max(min).min(max))));
            fields.push(("min", Any::Number(min)));
            fields.push(("max", Any::Number(max)));
            if let Some(step) = finite(raw.get("step")).filter(|step| *step > 0.0) {
                fields.push(("step", Any::Number(step)));
            }
            Takes::Range(min, max)
        }
        "select" => {
            let mut options: Vec<String> = Vec::new();
            for option in raw.get("options")?.as_array()? {
                if let Some(option) = option.as_str().filter(|option| (1..=40).contains(&js::len(option)))
                    && !options.iter().any(|known| known == option)
                {
                    options.push(option.to_owned());
                }
            }
            options.truncate(8);
            let chosen = default?.as_str().filter(|chosen| options.iter().any(|option| option == chosen))?;
            fields.push(("default", text(chosen)));
            fields.push(("options", Any::Array(options.iter().map(|option| text(option)).collect())));
            Takes::Select(options)
        }
        _ => return None,
    };
    let knob = Any::Object(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect());
    Some((knob, key.to_owned(), takes))
}

/// `validateTweakValues`: what was saved and still fits its knob, in the knobs' order.
fn tweak_values(keys: &[(String, Takes)], saved: &Any) -> Any {
    let kept = keys.iter().filter_map(|(key, takes)| {
        let value = saved.get(key)?;
        let value = match takes {
            Takes::Color => value.as_str().filter(|color| is_color(color)).map(|_| value.clone())?,
            Takes::Toggle => value.as_bool().map(Any::Bool)?,
            Takes::Range(min, max) => Any::Number(finite(Some(value))?.max(*min).min(*max)),
            Takes::Select(options) => {
                value.as_str().filter(|chosen| options.iter().any(|option| option == chosen)).map(|_| value.clone())?
            }
        };
        Some((key.clone(), value))
    });
    let kept = Any::Object(kept.collect());
    // Keys that are numbers come first, as JavaScript orders an object's.
    js::stringify(&kept).ok().and_then(|written| Any::parse(&written)).unwrap_or(kept)
}
