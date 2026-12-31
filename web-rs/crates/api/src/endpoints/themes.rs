//! Site themes that members make, sell and own (`lib/themes`).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::OnceLock;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::App;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::Json as Any;
use crate::people::{self, Person};
use crate::reply::Json;
use crate::valid::{self, No, object};

const SHOP: Cached = Cached::public(60).shared(300).stale(3600);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/themes/owned", owned),
        endpoint(Method::GET, "/api/themes", mine),
        endpoint(Method::GET, "/api/themes/shop", shop).for_whom(Who::Unasked).cached(SHOP),
    ]
}

#[derive(Serialize)]
struct Themes<T> {
    themes: Vec<T>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Theme {
    id: String,
    name: String,
    tokens: Any,
    status: String,
    price_coins: Option<i32>,
    sales: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<Author>,
    #[serde(skip_serializing_if = "Option::is_none")]
    owned: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    is_author: Option<bool>,
}

#[derive(Serialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
}

/// What `Theme::read` wants of `user_theme`, and then the author's id.
const COLUMNS: &str = r#"id, name, tokens, status::text, "priceCoins", sales, "authorId""#;

impl Theme {
    fn read(app: &App, row: &Row) -> Result<Theme, Fail> {
        Ok(Theme {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            tokens: tokens(&row.try_get(2)?).unwrap_or_else(|| app.build.themes.fallback.clone()),
            status: row.try_get(3)?,
            price_coins: row.try_get(4)?,
            sales: row.try_get(5)?,
            author: None,
            owned: None,
            is_author: None,
        })
    }

    /// Those of others, with who made them.
    async fn read_all(app: &App, rows: &[Row]) -> Result<Vec<Theme>, Fail> {
        let authors = rows.iter().map(|row| Ok(row.try_get(6)?)).collect::<Result<Vec<String>, Fail>>()?;
        let people: HashMap<String, Arc<Person>> = people::fresh(app, &authors).await?;
        rows.iter()
            .zip(&authors)
            .map(|(row, author)| {
                let author = people.get(author).ok_or_else(|| Fail::broke("a theme's author is not there"))?;
                let author = Author { name: author.name.clone(), handle: author.handle.clone() };
                Ok(Theme { author: Some(author), ..Theme::read(app, row)? })
            })
            .collect()
    }
}

async fn mine(ctx: Ctx, (): ()) -> Result<Json<Themes<Theme>>, Fail> {
    let sql = format!(r#"select {COLUMNS} from user_theme where "authorId" = $1 order by "updatedAt" desc"#);
    let rows = ctx.db.all("userTheme.ofMember", &sql, &[&ctx.me()?.id]).await?;
    let read = |row| Ok(Theme { is_author: Some(true), ..Theme::read(&ctx, row)? });
    Ok(Json(Themes { themes: rows.iter().map(read).collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
#[serde(untagged)]
enum Shown {
    Official(Any),
    Made(Theme),
}

async fn owned(ctx: Ctx, (): ()) -> Result<Json<Themes<Shown>>, Fail> {
    let sql = r#"select "itemId", kind::text from user_inventory
        where "userId" = $1 and kind in ('THEME', 'SITE_THEME')"#;
    let rows = ctx.db.all("userInventory.themes", sql, &[&ctx.me()?.id]).await?;
    let (mut themes, mut ids) = (Vec::new(), Vec::new());
    for row in &rows {
        let (item, kind): (&str, &str) = (row.try_get(0)?, row.try_get(1)?);
        if kind == "SITE_THEME" {
            let official = ctx.build.themes.official.get(item.strip_prefix("site.").unwrap_or(item));
            themes.extend(official.cloned().map(Shown::Official));
        } else if let Some(id) = item.strip_prefix("user:").filter(|id| !id.is_empty()) {
            // A theme for one's profile is of this kind too, and is no `user:`.
            ids.push(id.to_owned());
        }
    }
    if !ids.is_empty() {
        let sql = format!("select {COLUMNS} from user_theme where id = any($1)");
        let rows = ctx.db.all("userTheme.byIds", &sql, &[&ids]).await?;
        let made = Theme::read_all(&ctx, &rows).await?;
        themes.extend(made.into_iter().map(|theme| Shown::Made(Theme { owned: Some(true), ..theme })));
    }
    Ok(Json(Themes { themes }))
}

struct Sort {
    newest: bool,
}

impl Input for Sort {
    /// Anything else than `new` is the usual order.
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Sort { newest: given.query.last("sort") == Some("new") })
    }
}

async fn shop(ctx: Ctx, sort: Sort) -> Result<Json<Themes<Theme>>, Fail> {
    let order = if sort.newest { r#""createdAt""# } else { "sales" };
    let sql =
        format!("select {COLUMNS} from user_theme where status = 'PUBLISHED' order by {order} desc, id asc limit 60");
    let rows = ctx.db.all("userTheme.shop", &sql, &[]).await?;
    Ok(Json(Themes { themes: Theme::read_all(&ctx, &rows).await? }))
}

/// `#rrggbb`.
fn hex(value: &Any) -> Result<&str, No> {
    let is_hex = |text: &&str| {
        text.strip_prefix('#').is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    value.as_str().filter(is_hex).ok_or(No)
}

fn between(least: f64, most: f64) -> impl Fn(&Any) -> Result<f64, No> {
    move |value| value.as_f64().filter(|value| (least..=most).contains(value)).ok_or(No)
}

fn version(wanted: f64) -> impl Fn(&Any) -> Result<f64, No> {
    between(wanted, wanted)
}

/// What the tint's strength may be, on a dark ground and on a light one.
const LEAST_ALPHA: f64 = 0.04;
fn most_alpha(ground: &str) -> f64 {
    if luminance(ground) >= 0.5 { 0.65 } else { 0.3 }
}

/// `upcastTokens`: a theme's colours as they are kept now, or as they were kept first and are now read. None for what is
/// neither.
fn tokens(stored: &Any) -> Option<Any> {
    now(stored).or_else(|_| then(stored)).ok()
}

const COLOURS: [&str; 5] = ["text", "textMuted", "border", "accent", "accentFg"];

fn now(stored: &Any) -> Result<Any, No> {
    let names = [
        "v",
        "canvasBase",
        "glow1",
        "glow2",
        "glow3",
        "tint",
        "tintAlpha",
        "glintStrength",
        "text",
        "textMuted",
        "border",
        "accent",
        "accentFg",
        "radius",
    ];
    let fields = object(stored)?.only(&names)?;
    fields.must("v", version(2.0))?;
    for name in ["canvasBase", "glow1", "glow2", "glow3", "tint"].iter().chain(&COLOURS) {
        fields.must(name, hex)?;
    }
    let most = most_alpha(fields.must("canvasBase", hex)?);
    fields.must("tintAlpha", between(LEAST_ALPHA, most))?;
    fields.must("glintStrength", between(0.0, 1.0))?;
    fields.must("radius", valid::integer(0..=32))?;
    // In the schema's order and not in the database's.
    Ok(Any::Object(crate::catalog::pick(stored, &names)))
}

/// `upcastV1`.
fn then(stored: &Any) -> Result<Any, No> {
    let fields = object(stored)?.only(&[
        "v",
        "bg",
        "surface",
        "surfaceHover",
        "text",
        "textMuted",
        "border",
        "accent",
        "accentFg",
        "radius",
    ])?;
    fields.must("v", version(1.0))?;
    fields.must("surfaceHover", hex)?;
    let (ground, surface) = (fields.must("bg", hex)?, fields.must("surface", hex)?);
    let accent = fields.must("accent", hex)?;
    let radius = fields.must("radius", valid::integer(0..=32))?;
    let strength = 0.1 + (luminance(surface) - luminance(ground)).abs() * 1.5;
    let text = |text: &str| Any::String(text.to_owned());
    let mut out = vec![
        ("v", Any::Number(2.0)),
        ("canvasBase", text(ground)),
        ("glow1", text(&mix(ground, accent, 0.35))),
        ("glow2", text(&mix(ground, accent, 0.2))),
        ("glow3", text(&mix(ground, surface, 0.5))),
        ("tint", text(surface)),
        ("tintAlpha", Any::Number(strength.max(LEAST_ALPHA).min(most_alpha(ground)))),
        ("glintStrength", Any::Number(1.0)),
    ];
    for name in COLOURS {
        out.push((name, text(fields.must(name, hex)?)));
    }
    out.push(("radius", Any::Number(radius as f64)));
    Ok(Any::Object(out.into_iter().map(|(name, value)| (name.to_owned(), value)).collect()))
}

/// The three bytes of `#rrggbb`.
fn channels(hex: &str) -> [u8; 3] {
    let all = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    [(all >> 16) as u8, (all >> 8) as u8, all as u8]
}

/// WCAG's relative luminance (`lib/appearance/contrast.ts`).
fn luminance(hex: &str) -> f64 {
    static LIGHT: OnceLock<[f64; 256]> = OnceLock::new();
    let light = LIGHT.get_or_init(|| {
        std::array::from_fn(|byte| {
            let share = byte as f64 / 255.0;
            if share <= 0.03928 { share / 12.92 } else { ((share + 0.055) / 1.055).powf(2.4) }
        })
    });
    let [r, g, b] = channels(hex).map(|byte| light[usize::from(byte)]);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn mix(from: &str, to: &str, share: f64) -> String {
    let (from, to) = (channels(from), channels(to));
    let [r, g, b] = std::array::from_fn(|at| {
        let (from, to) = (f64::from(from[at]), f64::from(to[at]));
        (from + (to - from) * share + 0.5).floor().clamp(0.0, 255.0) as u8
    });
    format!("#{r:02x}{g:02x}{b:02x}")
}
