//! Site themes that members make, sell and own (`lib/themes`).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::OnceLock;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::App;
use crate::endpoint::{Cached, Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::entitle::{self, Tier};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, Json as Any};
use crate::limit::Limit;
use crate::people::{self, Person};
use crate::reply::{Json, Reply};
use crate::valid::{self, No, object};

const SHOP: Cached = Cached::public(60).shared(300).stale(3600);

const SAVES: Limit = Limit::new("themes", 30.0, 60_000);
const DELETES: Limit = Limit::new("mutation:themes/:id", 30.0, 60_000).by_member();
const PUBLISHES: Limit = Limit::new("mutation:themes/:id.publish", 30.0, 60_000).by_member();

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/themes/owned", owned),
        endpoint(Method::GET, "/api/themes", mine),
        endpoint(Method::GET, "/api/themes/shop", shop).for_whom(Who::Unasked).cached(SHOP),
        endpoint(Method::GET, "/api/themes/$id", one).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/themes/$id/applied", applied).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/themes", create).limit(SAVES),
        endpoint(Method::PUT, "/api/themes/$id", update).limit(SAVES),
        endpoint(Method::DELETE, "/api/themes/$id", remove).limit(DELETES),
        endpoint(Method::POST, "/api/themes/$id/publish", publish).limit(PUBLISHES),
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

/// `getTheme`: the theme as its reader may see it. A draft is its author's alone.
async fn visible(ctx: &Ctx, theme: &str) -> Result<Option<Theme>, Fail> {
    let sql = format!("select {COLUMNS} from user_theme where id = $1");
    let Some(row) = ctx.db.one("userTheme.byId", &sql, &[&theme]).await? else { return Ok(None) };
    let author: String = row.try_get(6)?;
    let viewer = ctx.member().map(|user| user.id.as_str());
    let is_author = viewer == Some(author.as_str());
    let status: &str = row.try_get(3)?;
    if status == "DRAFT" && !is_author {
        return Ok(None);
    }
    let owned = match viewer {
        Some(viewer) => {
            let sql = r#"select 1 from user_inventory where "userId" = $1 and "itemId" = $2 limit 1"#;
            let item = format!("user:{theme}");
            ctx.db.one("userInventory.owns", sql, &[&viewer, &item]).await?.is_some()
        }
        None => false,
    };
    let mut themes = Theme::read_all(ctx, std::slice::from_ref(&row)).await?;
    Ok(themes.pop().map(|theme| Theme { owned: Some(owned), is_author: Some(is_author), ..theme }))
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

async fn one(ctx: Ctx, (): ()) -> Result<Json<Theme>, Fail> {
    visible(&ctx, ctx.param("id")).await?.map(Json).ok_or_else(not_found)
}

#[derive(Serialize)]
struct Applied {
    id: String,
    bg: String,
    vars: Any,
    dv: u32,
}

/// `THEME_DERIVATION_VERSION`.
const DERIVATION: u32 = 9;

async fn applied(ctx: Ctx, (): ()) -> Result<Json<Applied>, Fail> {
    let theme = ctx.param("id");
    let official = theme.strip_prefix("official:").and_then(|id| ctx.build.themes.official.get(id));
    let tokens = match official {
        Some(official) => official.get("tokens").cloned().ok_or_else(|| Fail::broke("a theme without tokens"))?,
        None => visible(&ctx, theme).await?.ok_or_else(not_found)?.tokens,
    };
    let bg = colour(&tokens, "canvasBase")?.to_owned();
    Ok(Json(Applied { id: theme.to_owned(), bg, vars: derive(&tokens)?, dv: DERIVATION }))
}

fn colour<'a>(tokens: &'a Any, name: &str) -> Result<&'a str, Fail> {
    tokens.get(name).and_then(Any::as_str).ok_or_else(|| Fail::broke("a theme without a colour"))
}

fn amount(tokens: &Any, name: &str) -> Result<f64, Fail> {
    tokens.get(name).and_then(Any::as_f64).ok_or_else(|| Fail::broke("a theme without a number"))
}

/// `over`: `top`, at `alpha`, on `bottom`.
fn over(top: &str, alpha: f64, bottom: &str) -> String {
    let (top, bottom, k) = (channels(top), channels(bottom), alpha.clamp(0.0, 1.0));
    let [r, g, b] = std::array::from_fn(|at| {
        let mixed = f64::from(top[at]) * k + f64::from(bottom[at]) * (1.0 - k);
        (mixed + 0.5).floor().clamp(0.0, 255.0) as u8
    });
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn contrast(a: &str, b: &str) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// How light a colour is to the eye: the L of OKLCH.
fn lightness(hex: &str) -> f64 {
    let [r, g, b] = channels(hex).map(|byte| {
        let share = f64::from(byte) / 255.0;
        if share <= 0.04045 { share / 12.92 } else { ((share + 0.055) / 1.055).powf(2.4) }
    });
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s
}

/// `themeCssVars` (`lib/themes/tokens.ts`): the `--site-*` of a theme, in its order.
fn derive(t: &Any) -> Result<Any, Fail> {
    let base = colour(t, "canvasBase")?;
    let (tint, text) = (colour(t, "tint")?, colour(t, "text")?);
    let (accent, accent_fg) = (colour(t, "accent")?, colour(t, "accentFg")?);
    let glows = [colour(t, "glow1")?, colour(t, "glow2")?, colour(t, "glow3")?];
    let (alpha, radius) = (amount(t, "tintAlpha")?, amount(t, "radius")?);
    let rgba = |hex: &str, alpha: &str| {
        let [r, g, b] = channels(hex);
        format!("rgba({r}, {g}, {b}, {alpha})")
    };
    let subtle = {
        let (from_tint, from_ink) = (over(tint, 0.08, base), over(text, 0.05, base));
        if contrast(&from_tint, base) >= contrast(&from_ink, base) { from_tint } else { from_ink }
    };
    let wash = [
        format!("radial-gradient(60% 55% at 0% 0%, {}, transparent 70%)", rgba(glows[0], "0.22")),
        format!("radial-gradient(55% 50% at 100% 0%, {}, transparent 70%)", rgba(glows[1], "0.18")),
        format!("radial-gradient(70% 45% at 50% 100%, {}, transparent 70%)", rgba(glows[2], "0.12")),
    ]
    .join(", ");
    let end = over(glows[1], 0.35, accent);
    let fill = if contrast(accent_fg, &end) < 4.5 {
        "none".to_owned()
    } else {
        format!("linear-gradient(135deg, {accent}, {end})")
    };
    let light = lightness(base);
    let ground = 0.36 + (if light < 0.5 { 0.3 } else { 0.46 }) * light;
    let vars = [
        ("--site-bg", base.to_owned()),
        ("--site-bg-subtle", subtle),
        ("--site-surface", over(tint, alpha, base)),
        ("--site-surface-hover", over(tint, (alpha * 1.7).min(0.9), base)),
        ("--site-surface-active", over(tint, (alpha * 2.4).min(0.95), base)),
        ("--site-border", colour(t, "border")?.to_owned()),
        ("--site-text", text.to_owned()),
        ("--site-text-muted", colour(t, "textMuted")?.to_owned()),
        ("--site-accent", accent.to_owned()),
        ("--site-accent-fg", accent_fg.to_owned()),
        ("--site-accent-hover", format!("color-mix(in oklab, {accent} 82%, #000)")),
        ("--site-radius", format!("{}px", radius as i64)),
        ("--site-radius-sm", format!("{}px", (radius * 0.66 + 0.5).floor() as i64)),
        ("--site-theme-wash", wash),
        ("--site-accent-fill", fill),
        ("--site-theme-edge", base.to_owned()),
        ("--site-theme-ramp-top", format!("linear-gradient(to bottom, {base}, transparent)")),
        ("--site-theme-ramp-bottom", format!("linear-gradient(to top, {base}, transparent)")),
        ("--site-glow-1", glows[0].to_owned()),
        ("--site-glow-2", glows[1].to_owned()),
        ("--site-glow-3", glows[2].to_owned()),
        ("--site-glow-4", accent.to_owned()),
        ("--site-ground-l", format!("{ground:.3}")),
    ];
    Ok(Any::Object(vars.into_iter().map(|(name, value)| (name.to_owned(), Any::String(value))).collect()))
}

/// `z.string().trim().min(1).max(40)`.
fn theme_name(value: &Any) -> Result<&str, No> {
    valid::trimmed(1..=40)(value)
}

struct NewTheme {
    name: String,
    tokens: Any,
}

impl Input for NewTheme {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let name = fields.must("name", theme_name)?.to_owned();
        Ok(NewTheme { name, tokens: fields.must("tokens", now)? })
    }
}

struct Edit {
    name: Option<String>,
    tokens: Option<Any>,
}

impl Input for Edit {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let name = fields.maybe("name", theme_name)?.map(str::to_owned);
        Ok(Edit { name, tokens: fields.maybe("tokens", now)? })
    }
}

fn refused(status: u16, why: &str) -> Fail {
    Reply::error(status, why).into()
}

/// `requireMember`: a plan that cannot be found out is none.
async fn require_member(ctx: &Ctx) -> Result<(), Fail> {
    match entitle::tier(ctx, &ctx.me()?.id).await.unwrap_or(Tier::Free) {
        Tier::Free => Err(refused(403, "MEMBERS_ONLY")),
        _ => Ok(()),
    }
}

/// The member's own theme, or why not: its status, and when it was last changed.
async fn own(ctx: &Ctx) -> Result<(String, Any, At), Fail> {
    let sql = r#"select "authorId", status::text, tokens, "updatedAt" from user_theme where id = $1"#;
    let row = ctx.db.one("userTheme.ofAuthor", sql, &[&ctx.param("id")]).await?;
    let row = row.ok_or_else(|| refused(404, "NOT_FOUND"))?;
    if row.try_get::<_, &str>(0)? != ctx.me()?.id {
        return Err(refused(403, "FORBIDDEN"));
    }
    Ok((row.try_get(1)?, row.try_get(2)?, row.try_get(3)?))
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn create(ctx: Ctx, new: NewTheme) -> Result<Json<Made>, Fail> {
    require_member(&ctx).await?;
    let author = &ctx.me()?.id;
    let sql = r#"select count(*) from user_theme where "authorId" = $1"#;
    let count = ctx.db.one("userTheme.countOfMember", sql, &[author]).await?;
    let count: i64 = count.ok_or_else(|| Fail::broke("no count"))?.try_get(0)?;
    if count >= 50 {
        return Err(refused(400, "LIMIT"));
    }
    let sql = r#"insert into user_theme (id, "authorId", name, tokens, "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $5) returning id"#;
    let (id, at) = (id::cuid(), At::now());
    ctx.db.one("userTheme.create", sql, &[&id, author, &new.name, &new.tokens, &at]).await?;
    Ok(Json(Made { id }))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn update(ctx: Ctx, edit: Edit) -> Result<Json<Done>, Fail> {
    require_member(&ctx).await?;
    let (status, ..) = own(&ctx).await?;
    if edit.tokens.is_some() && status != "DRAFT" {
        return Err(refused(400, "IMMUTABLE"));
    }
    if edit.name.is_some() || edit.tokens.is_some() {
        // New colours only while it is still a draft: a publish in between must not get colours it never checked.
        let sql = r#"update user_theme set name = coalesce($2, name), tokens = coalesce($3, tokens), "updatedAt" = $4
            where id = $1 and ($3::jsonb is null or status = 'DRAFT') returning id"#;
        let changed =
            ctx.db.one("userTheme.edit", sql, &[&ctx.param("id"), &edit.name, &edit.tokens, &At::now()]).await?;
        if changed.is_none() {
            return Err(refused(400, "IMMUTABLE"));
        }
    }
    Ok(Json(Done { ok: true }))
}

async fn remove(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let (status, ..) = own(&ctx).await?;
    let theme = ctx.param("id");
    let changed = if status == "DRAFT" {
        ctx.db.one("userTheme.delete", "delete from user_theme where id = $1 returning id", &[&theme]).await?
    } else {
        let sql = r#"update user_theme set status = 'DELISTED', "updatedAt" = $2 where id = $1 returning id"#;
        ctx.db.one("userTheme.delist", sql, &[&theme, &At::now()]).await?
    };
    changed.ok_or_else(|| Fail::broke("the theme went away"))?;
    Ok(Json(Done { ok: true }))
}

struct Price(i32);

impl Input for Price {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let price = object(given.body)?.must("priceCoins", valid::integer(200..=5000))?;
        Ok(Price(price as i32))
    }
}

/// `lintThemeContrast`: whether text can be read on the worst ground of the theme, and on its accent. A ratio is rounded
/// to a tenth, a hair downwards: two pieces of arithmetic must not differ towards letting one through.
fn legible(t: &Any) -> Result<bool, Fail> {
    let base = colour(t, "canvasBase")?;
    let mut brightest = colour(t, "glow1")?;
    for name in ["glow2", "glow3"] {
        let glow = colour(t, name)?;
        if luminance(glow) > luminance(brightest) {
            brightest = glow;
        }
    }
    let ground = over(colour(t, "tint")?, amount(t, "tintAlpha")?, &over(brightest, 0.3, base));
    let reaches = |a: &str, b: &str, need: f64| (contrast(a, b) * 10.0 - 1e-9 + 0.5).floor() / 10.0 >= need;
    Ok(reaches(colour(t, "text")?, &ground, 4.5)
        && reaches(colour(t, "textMuted")?, &ground, 3.0)
        && reaches(colour(t, "accentFg")?, colour(t, "accent")?, 4.5))
}

async fn publish(ctx: Ctx, Price(price): Price) -> Result<Json<Done>, Fail> {
    require_member(&ctx).await?;
    let (status, stored, updated) = own(&ctx).await?;
    let tokens = tokens(&stored).ok_or_else(|| refused(400, "INVALID_TOKENS"))?;
    // Node reads what it made of a first theme a second time, by the rules of now.
    let tokens = now(&tokens).map_err(|_| refused(400, "INVALID_TOKENS"))?;
    if !legible(&tokens)? {
        return Err(refused(400, "CONTRAST_GATE"));
    }
    // Only the very row that was checked.
    let sql = r#"update user_theme set status = 'PUBLISHED', "priceCoins" = $4, "updatedAt" = $5
        where id = $1 and status::text = $2 and "updatedAt" = $3 returning id"#;
    let args: &[&dyn crate::db::Arg] = &[&ctx.param("id"), &status, &updated, &price, &At::now()];
    if ctx.db.one("userTheme.publish", sql, args).await?.is_none() {
        return Err(refused(400, "CONFLICT"));
    }
    Ok(Json(Done { ok: true }))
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
