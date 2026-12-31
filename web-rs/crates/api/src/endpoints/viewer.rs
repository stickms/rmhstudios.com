//! `GET /api/viewer`: who the reader is and what they chose, as the head and the frame of a page need it
//! (`lib/api/routes/viewer.server.ts`, `lib/session/viewer.server.ts`). Asked for every page drawn for one reader.

use std::sync::Arc;
use std::time::Duration;

use http::Method;
use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::endpoint::{Ctx, Endpoint, Who, endpoint};
use crate::entitle::Tier;
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::reply::Json;

/// None of it may hold a page up. What is late is left out, as if it had never been chosen.
const PATIENCE: Duration = Duration::from_millis(400);

pub(super) const TEXT_FACES: [&str; 13] = [
    "neue-montreal",
    "dm-sans",
    "inter",
    "geist",
    "ibm-plex-sans",
    "public-sans",
    "charter",
    "source-serif-4",
    "literata",
    "newsreader",
    "lora",
    "merriweather",
    "spectral",
];
pub(super) const MONO_FACES: [&str; 4] = ["dm-mono", "jetbrains-mono", "geist-mono", "ibm-plex-mono"];
/// What each place is set in until it is chosen.
const MAIN: &str = TEXT_FACES[0];
const READING: &str = "same";
const MONO: &str = MONO_FACES[0];

/// Where the sidebar can lead (`SIDEBAR_NAV_IDS`), and what can be added to it.
pub(super) const PLACES: [&str; 14] = [
    "/",
    "/search",
    "/messages",
    "/create",
    "/games",
    "/news",
    "/library",
    "/communities",
    "/store",
    "/predictions",
    "/developer",
    "/services",
    "/ventures",
    "/tools",
];

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/viewer", viewer).for_whom(Who::Anybody)]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    user: Option<Shown>,
    layout: Option<Layout>,
    risk_hidden: bool,
    prepaint: String,
    fonts: Fonts,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    id: String,
    name: Option<String>,
    email: Option<String>,
    image: Option<String>,
    handle: Option<String>,
    username: Option<String>,
    is_admin: bool,
    is_verified: bool,
    tier: Tier,
}

#[derive(Serialize)]
struct Fonts {
    chosen: Chosen,
    preloads: Vec<String>,
    sheets: Vec<String>,
}

/// Only what is not the default.
#[derive(Serialize)]
struct Chosen {
    #[serde(skip_serializing_if = "Option::is_none")]
    main: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reading: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mono: Option<String>,
}

async fn viewer(ctx: Ctx, (): ()) -> Result<Json<Page>, Fail> {
    let cookie = ctx.cookie();
    let sync_off = cookie_value(&cookie, "rmh-appearance-sync") == Some("0");
    let (mut appearance, mut layout, mut risk_hidden) = (None, None, false);
    if let Some(me) = ctx.member() {
        (appearance, layout, risk_hidden) = tokio::join!(
            in_time(saved_appearance(ctx.app.clone(), me.id.clone())),
            in_time(saved_layout(ctx.app.clone(), me.id.clone())),
            in_time(is_self_excluded(ctx.app.clone(), me.id.clone())),
        );
    }
    let appearance = appearance.filter(|_| !sync_off);
    let faces = faces(appearance.as_deref(), &cookie);
    let known = ctx.known.as_ref();
    Ok(Json(Page {
        user: known.map(|known| Shown {
            id: known.user.id.clone(),
            name: known.user.name.clone(),
            email: known.user.email.clone(),
            image: known.user.image.clone(),
            handle: known.user.handle.clone(),
            username: known.user.username.clone(),
            is_admin: known.user.is_admin,
            is_verified: known.user.is_verified,
            tier: known.tier,
        }),
        layout,
        risk_hidden,
        prepaint: prepaint(&ctx.build.prepaint, appearance.as_deref())?,
        fonts: links(&ctx, faces),
    }))
}

/// What came in time, or what there is when nothing was ever saved.
async fn in_time<T: Default + Send + 'static>(work: impl Future<Output = Result<T, Fail>> + Send + 'static) -> T {
    match crate::in_time(PATIENCE, work).await {
        Some(Ok(value)) => value,
        Some(Err(error)) => {
            eprintln!("[api] viewer: {error:?}");
            T::default()
        }
        None => T::default(),
    }
}

/// A row of `appearance_preference`, in the cache under Node's key and in Node's form.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Appearance {
    style: Option<String>,
    font_scale: Option<i32>,
    density: Option<String>,
    readable_font: bool,
    color_vision: Option<String>,
    jelly_motion: Option<String>,
    font_main: Option<String>,
    font_reading: Option<String>,
    font_mono: Option<String>,
}

async fn saved_appearance(app: Arc<App>, id: String) -> Result<Option<Arc<Appearance>>, Fail> {
    let load = async || {
        let sql = r#"select style, "fontScale", density, "readableFont", "colorVision", "jellyMotion", "fontMain",
            "fontReading", "fontMono" from appearance_preference where "userId" = $1"#;
        let Some(row) = app.db.one("appearancePreference.ofMember", sql, &[&id]).await? else { return Ok(None) };
        Ok(Some(Appearance {
            style: row.try_get(0)?,
            font_scale: row.try_get(1)?,
            density: row.try_get(2)?,
            readable_font: row.try_get(3)?,
            color_vision: row.try_get(4)?,
            jelly_motion: row.try_get(5)?,
            font_main: row.try_get(6)?,
            font_reading: row.try_get(7)?,
            font_mono: row.try_get(8)?,
        }))
    };
    app.cache.maybe(&format!("appearance:seed:{id}"), Keep::ms(300_000), load).await
}

async fn is_self_excluded(app: Arc<App>, id: String) -> Result<bool, Fail> {
    let sql = r#"select "selfExcludedUntil" from user_play_limits where "userId" = $1"#;
    let Some(row) = app.db.one("userPlayLimits.ofMember", sql, &[&id]).await? else { return Ok(false) };
    Ok(row.try_get::<_, Option<At>>(0)?.is_some_and(|until| until > At::now()))
}

/// The block for the pre-paint script, with what the account says each key of the browser's storage should hold
/// (`accountAppearanceSeed`). `null` removes a key, which is how a default is said.
fn prepaint(block: &str, saved: Option<&Appearance>) -> Result<String, Fail> {
    let Some(saved) = saved else { return Ok(block.to_owned()) };
    let mut seed: Vec<(String, Any)> = Vec::new();
    let mut set = |key: &str, value: Option<&str>| {
        seed.push((key.to_owned(), value.map_or(Any::Null, |value| Any::String(value.to_owned()))));
    };
    if let Some(style @ ("default" | "graphite")) = saved.style.as_deref() {
        set("rmh-style", Some(style));
    }
    // Neither can be chosen any more, so a device forgets what it had.
    if saved.font_scale.is_some() {
        set("rmh-font-scale", None);
    }
    if saved.density.is_some() {
        set("rmh-density", None);
    }
    set("rmh-readable-font", saved.readable_font.then_some("1"));
    match saved.color_vision.as_deref() {
        Some("none") => set("rmh-color-vision", None),
        Some(vision @ ("deuteranopia" | "protanopia" | "tritanopia")) => set("rmh-color-vision", Some(vision)),
        _ => {}
    }
    match saved.jelly_motion.as_deref() {
        Some("lively") => set("rmh-jelly-motion", None),
        Some("still") => set("rmh-jelly-motion", Some("still")),
        _ => {}
    }
    for (key, slot, face) in [
        ("rmh-font-main", Slot::Main, &saved.font_main),
        ("rmh-font-reading", Slot::Reading, &saved.font_reading),
        ("rmh-font-mono", Slot::Mono, &saved.font_mono),
    ] {
        if let Some(face) = face {
            set(key, Some(face.as_str()).filter(|face| slot.has(face) && *face != slot.default()));
        }
    }
    // Before the faces, where `buildPrepaintConfig` puts it.
    let at = block.rfind(r#","fonts":{"t":"#).ok_or_else(|| Fail::broke("the pre-paint block lists no faces"))?;
    let seed = String::from_utf8(js::stringify(&Any::Object(seed))?).map_err(Fail::broke)?;
    Ok([&block[..at], r#","seed":"#, &seed.replace('<', "\\u003c"), &block[at..]].concat())
}

#[derive(Clone, Copy)]
enum Slot {
    Main,
    Reading,
    Mono,
}

impl Slot {
    fn has(self, face: &str) -> bool {
        match self {
            Slot::Main => TEXT_FACES.contains(&face),
            Slot::Reading => face == READING || TEXT_FACES.contains(&face),
            Slot::Mono => MONO_FACES.contains(&face),
        }
    }

    fn default(self) -> &'static str {
        match self {
            Slot::Main => MAIN,
            Slot::Reading => READING,
            Slot::Mono => MONO,
        }
    }
}

/// The value of a cookie, as `cookieValue` in `lib/appearance/fonts.ts` reads it.
fn cookie_value<'a>(cookies: &'a str, name: &str) -> Option<&'a str> {
    let mut pairs = cookies.split(';').map(|pair| js::trim(pair).split_once('=').unwrap_or((js::trim(pair), "")));
    pairs.find(|(known, _)| *known == name).map(|(_, value)| js::trim(value))
}

/// The faces of the three places: the account's where it has chosen, else this device's, else the default.
fn faces(saved: Option<&Appearance>, cookies: &str) -> [String; 3] {
    let device: Vec<&str> =
        cookie_value(cookies, "rmh-fonts").map(|value| value.split('.').collect()).unwrap_or_default();
    let saved = saved.map(|saved| [&saved.font_main, &saved.font_reading, &saved.font_mono]);
    [Slot::Main, Slot::Reading, Slot::Mono].map(|slot| {
        let account = saved.and_then(|saved| saved[slot as usize].as_deref());
        let face = account.or_else(|| device.get(slot as usize).copied());
        face.filter(|face| slot.has(face)).unwrap_or(slot.default()).to_owned()
    })
}

/// What the head links for them (`fontHeadLinks`).
fn links(app: &App, [main, reading, mono]: [String; 3]) -> Fonts {
    let read = if reading == READING { &main } else { &reading };
    let mut text = vec![&main];
    text.extend((read != &main).then_some(read));
    let mut used = text.clone();
    used.push(&mono);
    let face = |id: &String| app.build.faces.get(id);
    Fonts {
        preloads: text.into_iter().filter_map(face).map(|face| face.latin.clone()).collect(),
        // The site's own sheet has the defaults.
        sheets: used
            .into_iter()
            .filter(|id| !matches!(id.as_str(), MAIN | MONO))
            .filter_map(face)
            .map(|face| face.sheet.clone())
            .collect(),
        chosen: Chosen {
            main: Some(main).filter(|face| face != MAIN),
            reading: Some(reading).filter(|face| face != READING),
            mono: Some(mono).filter(|face| face != MONO),
        },
    }
}

/// How a member has arranged the sidebar and what they pinned in the Toolbox (`loadLayoutSeed`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Layout {
    sidebar: Sidebar,
    tool_pins: Vec<String>,
}

#[derive(Serialize)]
struct Sidebar {
    pinned: Vec<String>,
    hidden: Vec<String>,
    order: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    segments: Vec<Segment>,
}

#[derive(Serialize)]
struct Segment {
    id: String,
    name: String,
    items: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LayoutRow {
    sidebar: Any,
    tool_pins: Any,
}

async fn saved_layout(app: Arc<App>, id: String) -> Result<Option<Layout>, Fail> {
    let load = async || {
        let sql = r#"select sidebar, "toolPins" from layout_preference where "userId" = $1"#;
        let Some(row) = app.db.one("layoutPreference.ofMember", sql, &[&id]).await? else { return Ok(None) };
        Ok(Some(LayoutRow { sidebar: row.try_get(0)?, tool_pins: row.try_get(1)? }))
    };
    let row = app.cache.maybe(&format!("layout:seed:{id}"), Keep::ms(300_000), load).await?;
    Ok(row.map(|row| Layout { sidebar: sidebar(&row.sidebar), tool_pins: tool_pins(&row.tool_pins, &app.build.tools) }))
}

fn sidebar(saved: &Any) -> Sidebar {
    let list = |name: &str, allowed: &dyn Fn(&str) -> bool| {
        let mut kept: Vec<String> = Vec::new();
        for place in saved.get(name).and_then(Any::as_array).unwrap_or_default().iter().filter_map(Any::as_str) {
            if allowed(place) && !kept.iter().any(|known| known == place) {
                kept.push(place.to_owned());
            }
        }
        kept
    };
    let is_place = |place: &str| PLACES.contains(&place);
    let (order, pinned) = (list("order", &is_place), list("pinned", &is_place));
    // Home stays, what can only be added cannot be hidden, and what is pinned is not hidden.
    let can_hide = |place: &str| is_place(place) && !matches!(place, "/" | "/tools");
    let mut hidden = list("hidden", &can_hide);
    hidden.retain(|place| !pinned.contains(place));
    Sidebar { pinned, hidden, order, segments: segments(saved.get("segments")) }
}

fn segments(saved: Option<&Any>) -> Vec<Segment> {
    let mut kept: Vec<Segment> = Vec::new();
    for saved in saved.and_then(Any::as_array).unwrap_or_default().iter().take(12) {
        if !matches!(saved, Any::Object(_) | Any::Array(_)) {
            continue;
        }
        let is_id = |id: &str| {
            (1..=24).contains(&id.len()) && id.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
        };
        let taken = |id: &str| kept.iter().any(|known| known.id == id);
        let id = saved.get("id").and_then(Any::as_str).filter(|id| is_id(id) && !taken(id)).map(str::to_owned);
        let id = id.or_else(|| (kept.len()..).map(|n| format!("g{n}")).find(|id| !taken(id))).unwrap_or_default();
        let name = saved.get("name").and_then(Any::as_str).unwrap_or_default();
        let name = name.split(js::is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
        let mut items: Vec<String> = Vec::new();
        for item in saved.get("items").and_then(Any::as_array).unwrap_or_default().iter().filter_map(Any::as_str) {
            let has = |items: &[String]| items.iter().any(|known| known == item);
            if PLACES.contains(&item) && !has(&items) && !kept.iter().any(|segment| has(&segment.items)) {
                items.push(item.to_owned());
            }
        }
        kept.push(Segment { id, name: js::head(&name, 32).to_owned(), items });
    }
    kept
}

fn tool_pins(saved: &Any, tools: &[String]) -> Vec<String> {
    let mut shaped: Vec<&str> = Vec::new();
    for pin in saved.as_array().unwrap_or_default().iter().filter_map(Any::as_str) {
        let is_slug =
            (1..=40).contains(&pin.len()) && pin.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'));
        if is_slug && !shaped.contains(&pin) {
            shaped.push(pin);
        }
        if shaped.len() >= 64 {
            break;
        }
    }
    let mut pins: Vec<String> = Vec::new();
    for pin in shaped {
        // The image tool became part of the file compressor, and its pin with it.
        let pin = if pin == "image" { "compress" } else { pin };
        if tools.iter().any(|tool| tool == pin) && !pins.iter().any(|known| known == pin) {
            pins.push(pin.to_owned());
        }
    }
    pins
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Any {
        Any::parse(json.as_bytes()).unwrap()
    }

    fn written<T: Serialize>(value: &T) -> String {
        String::from_utf8(js::stringify(value).unwrap()).unwrap()
    }

    #[test]
    fn a_sidebar_keeps_only_what_the_site_has() {
        let saved = r#"{"pinned":["/tools","/tools","/x"],"hidden":["/","/tools","/news"],"order":["/news",3],
            "segments":[{"id":"A","name":"  a \n b ","items":["/news","/news"]},null,{"id":"g0","items":["/news","/create"]}]}"#;
        assert_eq!(
            written(&sidebar(&read(saved))),
            r#"{"pinned":["/tools"],"hidden":["/news"],"order":["/news"],"segments":[{"id":"g0","name":"a b","items":["/news"]},{"id":"g1","name":"","items":["/create"]}]}"#
        );
        assert_eq!(written(&sidebar(&read("[]"))), r#"{"pinned":[],"hidden":[],"order":[]}"#);
    }

    #[test]
    fn a_pin_follows_its_tool() {
        let tools = ["compress", "qr"].map(str::to_owned);
        assert_eq!(tool_pins(&read(r#"["image","compress","qr","gone",1]"#), &tools), ["compress", "qr"]);
    }

    #[test]
    fn the_account_wins_over_the_device() {
        let saved = Appearance {
            style: Some("graphite".into()),
            font_scale: Some(1100),
            density: None,
            readable_font: false,
            color_vision: Some("none".into()),
            jelly_motion: Some("still".into()),
            font_main: Some("inter".into()),
            font_reading: None,
            font_mono: Some("nonsense".into()),
        };
        assert_eq!(faces(Some(&saved), "rmh-fonts=lora.charter.geist-mono"), ["inter", "charter", "dm-mono"]);
        assert_eq!(faces(None, "a=1; rmh-fonts=lora.x"), ["lora", "same", "dm-mono"]);
        assert_eq!(
            prepaint(r#"{"theme":{},"fonts":{"t":{},"m":{}}}"#, Some(&saved)).unwrap(),
            r#"{"theme":{},"seed":{"rmh-style":"graphite","rmh-font-scale":null,"rmh-readable-font":null,"rmh-color-vision":null,"rmh-jelly-motion":"still","rmh-font-main":"inter","rmh-font-mono":null},"fonts":{"t":{},"m":{}}}"#
        );
    }
}
