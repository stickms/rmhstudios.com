//! A profile's showcase (`components/profile/ProfileShowcase.tsx` and `plus/`): the blocks its owner chose. About,
//! stats, status and the top four are drawn with the page. The rest hold their place and the script asks for the whole
//! showcase again as a part (`/api/rs/profile-showcase`), which it also does after the editor saved.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::{Answers, Drawn};
use crate::address::{Address, segment};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Module {
    pub kind: String,
    pub config: Value,
}

/// What a pick of the top four is (`scripts/web-rs/data.ts`, `profile`).
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Pick {
    title: String,
    href: String,
    image: Option<String>,
}

pub type Picks = HashMap<String, Pick>;

/// What of the profile the static blocks say.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Shown {
    pub id: String,
    pub follower_count: u64,
    pub following_count: u64,
    pub rmhark_count: u64,
    pub status: Option<Value>,
    pub is_own_profile: bool,
    pub modules: Vec<Module>,
}

/// The endpoint a block reads, if it reads one. The counter has none: its visit is written by the script.
fn endpoint(kind: &str, id: &str, made: Option<&str>) -> Option<String> {
    let of = |rest: &str| ["/api/profile/", id, rest].concat();
    Some(match kind {
        "wishlist" => ["/api/users/", id, "/wishlist"].concat(),
        "slice-it" => ["/api/slice-it/showcase?userId=", id].concat(),
        "now" => of("/plus"),
        "stamps" => of("/stamps"),
        "webrings" => of("/webrings"),
        "endorsements" => of("/endorsements"),
        "made" => match made {
            Some(kinds) => of(&["/made?kinds=", &segment(kinds)].concat()),
            None => of("/made"),
        },
        _ => return None,
    })
}

/// The kinds the script asks for after the page.
pub fn fetched(kind: &str) -> bool {
    matches!(kind, "wishlist" | "slice-it" | "now" | "stamps" | "webrings" | "endorsements" | "counter" | "made")
}

/// The made kinds as the address says them: nothing when all are ticked, `none` (which names no kind) when none is.
pub fn made_param(modules: &[Module]) -> Option<String> {
    let kinds = modules.iter().find(|m| m.kind == "made")?.config["kinds"].as_array()?;
    let said = kinds.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(",");
    (kinds.len() < 6).then(|| if said.is_empty() { "none".into() } else { said })
}

fn given<'a>(address: &'a Address, name: &str) -> &'a str {
    address.query(name).unwrap_or_default()
}

fn kinds(address: &Address) -> Vec<&str> {
    given(address, "kinds").split(',').filter(|k| !k.is_empty()).take(12).collect()
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = segment(given(address, "id"));
    let made = address.query("made");
    let mut asks = vec![["/api/profile/", &id].concat()];
    asks.extend(kinds(address).into_iter().filter_map(|kind| endpoint(kind, &id, made)));
    asks
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let shown: Shown = answers.found(0)?;
    let asked: Vec<&str> = kinds(address).into_iter().filter(|k| endpoint(k, "", None).is_some()).collect();
    let data: HashMap<&str, Value> =
        asked.iter().enumerate().filter_map(|(at, kind)| Some((*kind, answers.found(at + 1)?))).collect();
    let picks: ProfileData = answers.found(asked.len() + 1).unwrap_or_default();
    super::drawn(showcase(&shown, &picks.picks, Some(&data)))
}

/// The profile page's build data.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ProfileData {
    pub badges: crate::ui::Badges,
    pub pets: HashMap<String, String>,
    pub picks: Picks,
}

fn title(kind: &str) -> Option<&'static str> {
    let t = use_t("c-profile-modules");
    Some(match kind {
        "about" => t.s("module-about", "About"),
        "stats" => t.s("module-stats", "Stats"),
        "status" => t.s("module-status", "Status"),
        "wishlist" => t.s("module-wishlist", "Wishlist"),
        "slice-it" => t.s("module-slice-it", "Slice It!"),
        "top-four" => t.s("module-top-four", "Top four"),
        "now" => t.s("module-now", "Now"),
        "stamps" => t.s("module-stamps", "Stamp wall"),
        "webrings" => t.s("module-webrings", "Webrings"),
        "endorsements" => t.s("module-endorsements", "Skills"),
        "counter" => t.s("module-counter", "Visitor counter"),
        "made" => t.s("module-made", "Made here"),
        _ => return None,
    })
}

/// What is inside the showcase's box. With no `data` the blocks that need some hold their place.
pub fn showcase(shown: &Shown, picks: &Picks, data: Option<&HashMap<&str, Value>>) -> AnyView {
    let own = shown.is_own_profile;
    let edit = (own && !shown.modules.is_empty()).then(|| {
        view! {
            <div class="pass-show__head">
                <button type="button" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm) data-showcase-edit>
                    {icon(Icon::Pencil, "")}
                    {use_t("c-profile-modules").s("edit-showcase", "Edit showcase")}
                </button>
            </div>
        }
    });
    let blocks = shown
        .modules
        .iter()
        .filter_map(|module| {
            let kind = module.kind.as_str();
            let title = title(kind)?;
            let (body, extra) = if fetched(kind) {
                match data {
                    None => {
                        // A visitor sees nothing of these until they hold something.
                        let unseen = !own && matches!(kind, "made" | "counter");
                        return Some(block(kind, title, None, ().into_any(), Some(true), unseen || kind == "counter"));
                    }
                    Some(_) if kind == "counter" => {
                        return Some(block(kind, title, None, ().into_any(), None, true));
                    }
                    Some(data) => body(kind, data.get(kind), own, &shown.id)?,
                }
            } else {
                body_of_page(kind, module, shown, picks)?
            };
            Some(block(kind, title, extra, body, None, false))
        })
        .collect_view();
    view! { {edit} {blocks} }.into_any()
}

fn block(
    kind: &str,
    title: &'static str,
    extra: Option<AnyView>,
    body: AnyView,
    busy: Option<bool>,
    hidden: bool,
) -> AnyView {
    view! {
        <section class="pass-module" data-kind=kind.to_owned() aria-busy=busy.map(|_| "true") hidden=hidden.then_some("")>
            <div class="pass-module__head"><h2>{title}</h2>{extra}</div>
            {body}
        </section>
    }
    .into_any()
}

type Body = Option<(AnyView, Option<AnyView>)>;

fn empty(words: &'static str, more: Option<&'static str>, act: Option<AnyView>) -> AnyView {
    view! {
        <div class="pass-empty">
            <p>{words}</p>
            {more.map(|more| view! { <p class="t-meta">{more}</p> })}
            {act}
        </div>
    }
    .into_any()
}

fn to_settings(at: &str, words: &'static str) -> AnyView {
    view! {
        <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) href=localized(&["/settings/profile#", at].concat())>
            {words}
        </a>
    }
    .into_any()
}

fn pencil(at: &str, words: &'static str) -> AnyView {
    view! {
        <a class="pass-chip" href=localized(&["/settings/profile#", at].concat()) aria-label=words title=words>
            {icon(Icon::Pencil, "")}
        </a>
    }
    .into_any()
}

fn figures(figures: Vec<(String, &'static str)>) -> AnyView {
    view! {
        <dl class="pass-figures">
            {figures
                .into_iter()
                .map(|(value, words)| view! { <div><dt>{words}</dt><dd>{value}</dd></div> })
                .collect_view()}
        </dl>
    }
    .into_any()
}

fn body_of_page(kind: &str, module: &Module, shown: &Shown, picks: &Picks) -> Body {
    let t = use_t("c-profile-modules");
    let view = match kind {
        "about" => {
            let text = module.config["text"].as_str().filter(|text| !text.is_empty())?.to_owned();
            view! { <p class="pass-words" dir="auto">{text}</p> }.into_any()
        }
        "stats" => figures(vec![
            (shown.follower_count.to_string(), t.s("followers", "Followers")),
            (shown.following_count.to_string(), t.s("following", "Following")),
            (shown.rmhark_count.to_string(), t.s("posts", "Posts")),
        ]),
        "status" => match &shown.status {
            Some(status) if !status.is_null() => {
                let emoji = status["emoji"].as_str().map(str::to_owned);
                let text = status["text"].as_str().map(str::to_owned);
                view! {
                    <span class="pass-status" data-slot="status-badge">
                        <span aria-hidden="true">{emoji}</span>
                        <span>{text}</span>
                    </span>
                }
                .into_any()
            }
            _ => empty(t.s("no-status", "No status set"), None, None),
        },
        "top-four" => return top_four(module, picks, shown.is_own_profile),
        _ => return None,
    };
    Some((view, None))
}

fn top_four(module: &Module, picks: &Picks, own: bool) -> Body {
    let t = use_t("f-profile-plus");
    let mut seen = Vec::new();
    let entries: Vec<(bool, &Pick)> = module.config["items"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|item| {
            let kind = item["kind"].as_str()?;
            let key = [kind, ":", item["id"].as_str()?].concat();
            let pick = picks.get(&key).filter(|_| !seen.contains(&key))?;
            seen.push(key);
            Some((kind == "game", pick))
        })
        .take(4)
        .collect();
    if entries.is_empty() {
        if !own {
            return None;
        }
        let act = to_settings("plus-top-four", t.s("top-four-choose", "Choose"));
        let words = t.s("top-four-empty", "Pin your four favourites");
        let more = t.s("top-four-empty-desc", "Pick four games or apps that say the most about you.");
        return Some((empty(words, Some(more), Some(act)), None));
    }
    let view = view! {
        <ul class="pass-picks">
            {entries
                .into_iter()
                .map(|(game, pick)| {
                    let outside = !pick.href.starts_with('/');
                    let href = if outside { pick.href.clone() } else { localized(&pick.href) };
                    let which = if game { Icon::Gamepad2 } else { Icon::AppWindow };
                    view! {
                        <li>
                            <a href=href target=outside.then_some("_blank") rel=outside.then_some("noopener noreferrer")>
                                <span class="pass-picks__art">
                                    {match &pick.image {
                                        Some(src) => view! { <img src=src.clone() alt="" loading="lazy" decoding="async" /> }.into_any(),
                                        None => icon(which, "").into_any(),
                                    }}
                                </span>
                                <b>{pick.title.clone()}</b>
                                <span class="t-meta">{if game { t.s("kind-game", "Game") } else { t.s("kind-app", "App") }}</span>
                            </a>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
    .into_any();
    Some((view, own.then(|| pencil("plus-top-four", t.s("top-four-edit", "Edit")))))
}

fn body(kind: &str, data: Option<&Value>, own: bool, id: &str) -> Body {
    match kind {
        "wishlist" => Some((wishlist(data), None)),
        "slice-it" => Some((slice_it(data), None)),
        "now" => now(data, own),
        "stamps" => stamps(data, own),
        "webrings" => webrings(data, own, id),
        "endorsements" => endorsements(data, own),
        "made" => made(data, own),
        _ => None,
    }
}

fn list<'a>(data: Option<&'a Value>, field: &str) -> &'a [Value] {
    data.and_then(|d| d[field].as_array()).map(Vec::as_slice).unwrap_or_default()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn wishlist(data: Option<&Value>) -> AnyView {
    let items = list(data, "items");
    if items.is_empty() {
        let words = use_t("c-profile-modules").s("no-wishlist", "Wishlist is private or empty");
        return empty(words, None, None);
    }
    view! {
        <ul class="pass-lines">
            {items
                .iter()
                .take(5)
                .map(|item| {
                    let title = text(&item["title"]);
                    match item["href"].as_str().filter(|h| h.starts_with('/') || h.starts_with("https://")) {
                        Some(href) => view! { <li><a href=href.to_owned()>{title}</a></li> }.into_any(),
                        None => view! { <li>{title}</li> }.into_any(),
                    }
                })
                .collect_view()}
        </ul>
    }
    .into_any()
}

fn slice_it(data: Option<&Value>) -> AnyView {
    let t = use_t("c-profile-modules");
    let Some(stats) = data.map(|d| &d["stats"]).filter(|s| s.is_object()) else {
        return empty(t.s("no-slice-it", "No Slice It! runs yet"), None, None);
    };
    let count = |value: &Value| value.as_u64().unwrap_or(0);
    let accuracy = stats["bestAccuracy"].as_f64().map_or_else(|| "—".to_owned(), |a| format!("{:.2}%", a * 100.0));
    let rating = stats["skillRating"].as_f64().unwrap_or(0.0).round();
    let lamps = stats["lampsByDifficulty"].as_array().map(Vec::as_slice).unwrap_or_default();
    let said =
        |key: &str, one: &'static str, n: u64| t.count(key, one, one, n as usize).replace("{{count}}", &n.to_string());
    let tiers = [("easy", "Easy"), ("normal", "Normal"), ("hard", "Hard"), ("expert", "Expert")]
        .into_iter()
        .filter_map(|(id, name)| {
            let lamp = lamps.iter().find(|l| l["difficulty"] == id && count(&l["cleared"]) > 0)?;
            let mut words = said("lamp-cleared", "{{count}} cleared", count(&lamp["cleared"]));
            if count(&lamp["fullCombo"]) > 0 {
                words = [&words, " · ", &said("lamp-fc", "{{count}} FC", count(&lamp["fullCombo"]))].concat();
            }
            if count(&lamp["perfect"]) > 0 {
                words = [&words, " · ", &said("lamp-perfect", "{{count}} perfect", count(&lamp["perfect"]))].concat();
            }
            Some(view! { <li><span class="t-meta">{name}</span> <span>{words}</span></li> })
        })
        .collect_view();
    view! {
        {figures(vec![
            (rating.to_string(), t.s("skill-rating", "Skill rating")),
            (accuracy, t.s("best-accuracy", "Best accuracy")),
            (count(&stats["chartsCleared"]).to_string(), t.s("charts-cleared", "Charts cleared")),
        ])}
        <ul class="pass-lines pass-lines--split">{tiers}</ul>
    }
    .into_any()
}

/// Plain text and its `http(s)` addresses (`splitNowText`).
fn linked(text: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut plain = 0;
    let mut at = 0;
    while let Some(found) = rest[at..].find("http") {
        let start = at + found;
        let tail = &rest[start..];
        let scheme = ["https://", "http://"].into_iter().find(|s| tail.len() > s.len() && tail.starts_with(s));
        let end = tail.find(|c: char| c.is_whitespace() || "<>\"'".contains(c)).unwrap_or(tail.len());
        let url = tail[..end].trim_end_matches(|c| ".,;:!?)]}".contains(c));
        if scheme.is_some_and(|s| url.len() > s.len()) {
            if start > plain {
                out.push((false, &rest[plain..start]));
            }
            out.push((true, url));
            plain = start + url.len();
            at = plain;
        } else {
            at = start + 4;
        }
    }
    rest = &rest[plain..];
    if !rest.is_empty() {
        out.push((false, rest));
    }
    out
}

fn now(data: Option<&Value>, own: bool) -> Body {
    let t = use_t("f-profile-plus");
    let Some(said) = data.and_then(|d| d["nowText"].as_str()).filter(|s| !s.is_empty()) else {
        if !own {
            return None;
        }
        let act = to_settings("plus-now", t.s("now-write", "Write your /now"));
        return Some((empty(t.s("now-empty", "What are you up to these days?"), None, Some(act)), None));
    };
    let updated = data.and_then(|d| d["nowUpdatedAt"].as_str()).and_then(Moment::read);
    let today = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let stale = updated.is_some_and(|at| today - at.ms() > 60 * 86_400_000);
    let words = updated.map(|at| {
        let date = at.day(Day::Medium);
        if stale {
            t.count(
                "now-stale",
                "Updated {{date}} — not refreshed in over {{days}} day",
                "Updated {{date}} — not refreshed in over {{days}} days",
                60,
            )
            .replace("{{date}}", &date)
            .replace("{{days}}", "60")
        } else {
            t.with("now-updated", "Updated {{date}}", &[("date", &date)]).into_owned()
        }
    });
    let parts = linked(said)
        .into_iter()
        .map(|(link, part)| {
            let part = part.to_owned();
            if link {
                view! { <a href=part.clone() target="_blank" rel="noopener noreferrer nofollow ugc">{part.clone()}</a> }
                    .into_any()
            } else {
                part.into_any()
            }
        })
        .collect_view();
    let view = view! {
        <div data-stale=stale.then_some("")>
            <p class="pass-words" dir="auto">{parts}</p>
            {words.map(|words| view! { <p class="t-meta">{words}</p> })}
        </div>
    }
    .into_any();
    Some((view, own.then(|| pencil("plus-now", t.s("now-edit", "Update")))))
}

fn stamps(data: Option<&Value>, own: bool) -> Body {
    let t = use_t("f-profile-plus");
    let stamps = list(data, "stamps");
    if stamps.is_empty() {
        if !own {
            return None;
        }
        let act = to_settings("plus-stamps", t.s("stamps-manage", "Get stamps"));
        let more = t.s("stamps-empty-desc", "Make a stamp or collect other members’ stamps.");
        return Some((empty(t.s("stamps-empty", "No stamps yet"), Some(more), Some(act)), None));
    }
    let view = view! {
        <ul class="pass-stamps">
            {stamps
                .iter()
                .map(|s| {
                    let name = text(&s["name"]);
                    let width = s["width"].as_u64().unwrap_or(88);
                    let creator = s["creator"]["name"].as_str().or_else(|| s["creator"]["handle"].as_str());
                    let words = t.with("stamp-open", "Stamp: {{name}}", &[("name", &name)]).into_owned();
                    view! {
                        <li>
                            <button
                                type="button"
                                data-stamp=text(&s["id"])
                                data-name=name.clone()
                                data-by=creator.unwrap_or_default().to_owned()
                                data-creator=text(&s["creator"]["id"])
                                data-count=s["addCount"].as_u64().unwrap_or(0).to_string()
                                data-on=s["onMyWall"].as_bool().unwrap_or(false).then_some("")
                                aria-label=words
                                aria-haspopup="dialog"
                            >
                                <img
                                    src=text(&s["imageUrl"])
                                    alt=name.clone()
                                    width=width.to_string()
                                    height=s["height"].as_u64().unwrap_or(31).to_string()
                                    loading="lazy"
                                    decoding="async"
                                    data-pixel=(width <= 64).then_some("")
                                />
                            </button>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
    .into_any();
    Some((view, None))
}

fn webrings(data: Option<&Value>, own: bool, owner: &str) -> Body {
    let t = use_t("f-profile-plus");
    let rings = list(data, "rings");
    if rings.is_empty() {
        if !own {
            return None;
        }
        let act = view! {
            <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) href=localized("/rings")>
                {t.s("rings-browse", "Browse rings")}
            </a>
        }
        .into_any();
        let more = t.s("rings-empty-desc", "Join a ring of members who share your thing.");
        return Some((empty(t.s("rings-empty", "Not in a webring yet"), Some(more), Some(act)), None));
    }
    let hop = |person: &Value, next: bool, ring: &str| {
        let which = if next { Icon::ArrowRight } else { Icon::ArrowLeft };
        let Some(id) = person["id"].as_str() else {
            return view! { <span class="pass-hop" aria-hidden="true">{icon(which, "")}</span> }.into_any();
        };
        let name = person["name"].as_str().or_else(|| person["handle"].as_str()).unwrap_or(id).to_owned();
        let to = localized(&["/u/", &segment(person["handle"].as_str().unwrap_or(id))].concat());
        let direction = if next { t.s("ring-next", "Next") } else { t.s("ring-prev", "Previous") };
        let words = t
            .with(
                "ring-hop-label",
                "{{direction}} in {{ring}}: {{name}}",
                &[("direction", &direction), ("ring", &ring), ("name", &name)],
            )
            .into_owned();
        let before = (!next).then(|| icon(which, ""));
        let after = next.then(|| icon(which, ""));
        view! { <a class="pass-hop" href=to aria-label=words>{before} <bdi>{name}</bdi> {after}</a> }.into_any()
    };
    let view = view! {
        <ul class="pass-rings">
            {rings
                .iter()
                .map(|ring| {
                    let (name, slug) = (text(&ring["name"]), segment(&text(&ring["slug"])));
                    let number = |field: &str| ring[field].as_u64().unwrap_or(0);
                    let place = t
                        .with(
                            "ring-position",
                            "{{position}} of {{size}}",
                            &[("position", &number("position")), ("size", &number("size"))],
                        )
                        .into_owned();
                    let random = ["/api/webrings/", &slug, "/hop?from=", &segment(owner)].concat();
                    view! {
                        <li>
                            {hop(&ring["prev"], false, &name)}
                            <span class="pass-ring">
                                <a href=localized(&["/rings/", &slug].concat())>{name.clone()}</a>
                                <span class="t-meta">{place}</span>
                                <a class="pass-hop" href=random>
                                    {icon(Icon::Dices, "")}
                                    {t.s("ring-random", "Random")}
                                </a>
                            </span>
                            {hop(&ring["next"], true, &name)}
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
    .into_any();
    Some((view, None))
}

/// The skills that can be endorsed (`lib/profile/skills.ts`), with their words.
fn skills() -> [(&'static str, &'static str); 16] {
    let t = use_t("f-profile-plus");
    [
        ("beatmaking", t.s("skill-beatmaking", "Beatmaking")),
        ("music-production", t.s("skill-music-production", "Music production")),
        ("pixel-art", t.s("skill-pixel-art", "Pixel art")),
        ("illustration", t.s("skill-illustration", "Illustration")),
        ("3d-modelling", t.s("skill-3d-modelling", "3D modelling")),
        ("level-design", t.s("skill-level-design", "Level design")),
        ("game-design", t.s("skill-game-design", "Game design")),
        ("programming", t.s("skill-programming", "Programming")),
        ("writing", t.s("skill-writing", "Writing")),
        ("video-editing", t.s("skill-video-editing", "Video editing")),
        ("streaming", t.s("skill-streaming", "Streaming")),
        ("speedrunning", t.s("skill-speedrunning", "Speedrunning")),
        ("modding", t.s("skill-modding", "Modding")),
        ("community-building", t.s("skill-community-building", "Community building")),
        ("translation", t.s("skill-translation", "Translation")),
        ("teaching", t.s("skill-teaching", "Teaching")),
    ]
}

fn endorsements(data: Option<&Value>, own: bool) -> Body {
    let t = use_t("f-profile-plus");
    let can = use_user().is_some() && !own;
    let count = |id: &str| data.map_or(0, |d| d["counts"][id].as_u64().unwrap_or(0));
    let mine: Vec<&str> = list(data, "mine").iter().filter_map(Value::as_str).collect();
    let all = skills();
    let endorsed: Vec<_> = all.iter().filter(|(id, _)| count(id) > 0).collect();
    let addable: Vec<_> = all.iter().filter(|(id, _)| !mine.contains(id) && count(id) == 0).collect();
    if data.is_some() && endorsed.is_empty() && !can && !own {
        return None;
    }
    let none = (data.is_some() && endorsed.is_empty() && !can).then(|| {
        let more = own.then(|| t.s("skills-empty-owner", "When members vouch for your skills, they show up here."));
        empty(t.s("skills-empty", "No endorsements yet"), more, None)
    });
    let chips = endorsed
        .iter()
        .map(|(id, words)| {
            let on = mine.contains(id);
            let title = can.then(|| {
                if on {
                    t.s("endorse-withdraw", "Withdraw your endorsement")
                } else {
                    t.s("endorse-add", "Endorse this skill")
                }
            });
            view! {
                <li>
                    <button
                        type="button"
                        class="pass-skill"
                        data-skill=*id
                        disabled=(!can).then_some("")
                        aria-pressed=can.then_some(if on { "true" } else { "false" })
                        title=title
                    >
                        {*words}
                        <span class="t-meta">{count(id).to_string()}</span>
                    </button>
                </li>
            }
        })
        .collect_view();
    let pick = (can && !addable.is_empty()).then(|| {
        let words = t.s("endorse-pick", "Endorse a skill…");
        view! {
            <select class="pass-field" data-skills aria-label=words>
                <option value="">{words}</option>
                {addable.iter().map(|(id, name)| view! { <option value=*id>{*name}</option> }).collect_view()}
            </select>
        }
    });
    Some((view! { {none} <ul class="pass-skills">{chips}</ul> {pick} }.into_any(), None))
}

fn made(data: Option<&Value>, own: bool) -> Body {
    let t = use_t("profile-made");
    let items = list(data, "items");
    if !own && items.is_empty() {
        return None;
    }
    if items.is_empty() {
        let view = if data.is_none() {
            empty(t.s("error", "Couldn't load this"), None, None)
        } else {
            let more = t.s("empty-hint", "Puzzles, decks, charts and builds you publish show up here.");
            empty(t.s("empty", "Nothing published yet"), Some(more), None)
        };
        return Some((view, None));
    }
    let view = view! {
        <ul class="pass-made">
            {items
                .iter()
                .map(|item| {
                    let kind = made_kind(item["kind"].as_str().unwrap_or_default());
                    let figure = made_figure(&item["figure"]);
                    let href = item["href"].as_str().filter(|h| h.starts_with('/')).unwrap_or("#").to_owned();
                    view! {
                        <li>
                            <a href=href>
                                <span dir="auto">{text(&item["title"])}</span>
                                <span class="t-meta">{[kind, " · ", &figure].concat()}</span>
                            </a>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
    .into_any();
    Some((view, None))
}

fn made_kind(kind: &str) -> &'static str {
    let t = use_t("profile-made");
    match kind {
        "connections" => t.s("kind-connections", "Connections grid"),
        "lights-out" => t.s("kind-lights-out", "Lights Out board"),
        "deck" => t.s("kind-deck", "Deck"),
        "chart" => t.s("kind-chart", "Slice It chart"),
        "build" => t.s("kind-build", "Build"),
        _ => t.s("kind-deadlock-build", "Deadlock build"),
    }
}

fn made_figure(figure: &Value) -> String {
    let t = use_t("profile-made");
    let n = figure["value"].as_u64().unwrap_or(0);
    let said =
        |key: &str, words: &'static str| t.count(key, words, words, n as usize).replace("{{count}}", &n.to_string());
    match figure["unit"].as_str().unwrap_or_default() {
        "plays" => said("figure-plays", "{{count}} plays"),
        "cards" => said("figure-cards", "{{count}} cards"),
        "releases" => said("figure-releases", "{{count}} releases"),
        "saves" => said("figure-saves", "{{count}} saves"),
        _ => match figure["value"].as_str().unwrap_or_default() {
            "easy" => t.s("difficulty-easy", "Easy").into(),
            "normal" => t.s("difficulty-normal", "Normal").into(),
            "hard" => t.s("difficulty-hard", "Hard").into(),
            "expert" => t.s("difficulty-expert", "Expert").into(),
            _ => String::new(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_are_links() {
        assert_eq!(
            linked("see https://a.b/c). httpd and http://"),
            [(false, "see "), (true, "https://a.b/c"), (false, "). httpd and http://")]
        );
    }
}
