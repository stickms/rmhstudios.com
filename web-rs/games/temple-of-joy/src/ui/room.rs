//! The room: the head (`TempleHud.tsx`), the sanctum around the globes (`TempleSanctum.tsx`) and the rooms' rail, bar
//! and sheet (`TempleTabs.tsx`).

use kit::js::{round, short};
use kit::{Html, T, act, html};

use super::globes::Field;
use super::panels::{glyph, tab_label};
use super::parts::Button;
use super::web::Media;
use super::{Msg, Tail};
use crate::engine::data::manna_kind;
use crate::engine::minigames::ripen_duration;
use crate::engine::numbers::{fmt, fmt_count, format_duration, to_fixed};
use crate::engine::{Action, State};

/// Slots of the bottom bar before it needs a More.
const BAR_SLOTS: usize = 5;
const MOTES: usize = 8;

fn doing(action: Action) -> String {
    act(&Msg::Do(action))
}

pub fn hud(state: &State, t: &T, media: Media) -> Html {
    let format = &state.number_format;
    let drain = state.sinner_drain();
    let figure = fmt(state.jps(), format);
    let mut rate = if media.short {
        t.with("per-second-tight", "{{rate}}/s", &[("rate", &figure)]).into_owned()
    } else {
        t.with("per-second", "{{rate}} joy per second", &[("rate", &figure)]).into_owned()
    };
    if drain > 0.0 {
        let percent = round(drain * 100.0);
        if media.short {
            rate = [&rate, " · −", &percent.to_string(), "%"].concat();
        } else {
            let held = t.with("drained", "{{percent}}% held by Sinners", &[("percent", &percent)]);
            rate = [&rate, " · ", &held].concat();
        }
    }
    let owned = state.total_sources();
    let manna = &state.manna;
    html! {
        header class="toj-hud" data-key="hud" {
            div class="toj-hud-main" {
                span class="toj-joy" { (fmt(state.joy, format)) }
                span class="toj-rate" { (rate) }
            }
            div class="toj-chips" {
                @if owned > 0.0 {
                    button type="button" class="toj-chip" data-key="sources" data-kind="sources"
                        data-do=(doing(Action::SetTab("sources".into())))
                        title=(t.s("sources-hint", "Everything you own. Opens the shop.")) {
                        (named(t.s("tab-sources", "Sources"), "🕯️"))
                        span { (fmt_count(owned)) }
                    }
                }
                @if state.trophies.len() >= 5 {
                    span class="toj-chip" data-key="devotion" data-kind="devotion" {
                        (named(t.s("devotion", "Devotion"), "🏆"))
                        span { "+" (round(state.devotion() * 100.0)) "%" }
                    }
                }
                @if state.grace > 0.0 || state.ascensions > 0.0 {
                    button type="button" class="toj-chip" data-key="grace" data-kind="grace"
                        data-do=(doing(Action::SetTab("legacy".into()))) {
                        (named(t.s("grace", "Grace"), "☁️"))
                        span { (fmt(state.grace, format)) }
                    }
                }
                @if manna.revealed || manna.held > 0.0 {
                    button type="button" class="toj-chip" data-key="manna" data-kind="manna"
                        data-ready=[(manna.held > 0.0).then_some("true")] data-do=(doing(Action::ShowMannaDialog(true)))
                        title=(t.s("manna-hint", "Manna ripens on its own. Spend it raising a source.")) {
                        (named(t.s("manna", "Manna"), "🍞"))
                        span {
                            @if manna.held > 0.0 { (short(manna.held)) }
                            @else { (format_duration(manna_left(state))) }
                        }
                    }
                }
            }
        }
    }
}

/// Seconds until the next loaf.
pub fn manna_left(state: &State) -> f64 {
    let total = ripen_duration(manna_kind(&state.manna.kind).id.0, state.rates().manna_speed);
    ((total - state.manna.ripening) / 1000.0).max(0.0)
}

/// `<Glyph label>`: the picture with a name.
fn named(label: &str, emoji: &str) -> Html {
    let code: Vec<String> = emoji.chars().filter(|&c| c != '\u{fe0f}').map(|c| format!("{:x}", u32::from(c))).collect();
    let src = ["https://cdn.jsdelivr.net/gh/jdecked/twemoji@16.0.1/assets/svg/", &code.join("-"), ".svg"].concat();
    html! {
        img src=(src) alt=(label) role="img" draggable="false" loading="lazy" decoding="async"
            style="display:inline-block;width:1em;height:1em;vertical-align:-0.125em";
    }
}

/// A "+N" rising from a strike.
pub struct Burst {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub amount: String,
}

pub fn sanctum(state: &State, t: &T, field: &Field, tail: &Tail) -> Html {
    html! {
        div class="toj-sanctum" data-key="sanctum" data-rapture=[(state.rapture != 0.0).then(|| short(state.rapture))] {
            @for i in 0..MOTES {
                @let n = i as f64;
                span class="toj-mote" data-key=(["mote-", &short(n)].concat()) aria-hidden="true"
                    style=(["left:", &short(12.0 + n * 10.0), "%;animation-delay:", &short(n * 1.4), "s;animation-duration:",
                        &short(10.0 + (i % 4) as f64 * 1.8), "s;--toj-drift-x:",
                        &short(if i % 2 == 1 { 14.0 + n * 4.0 } else { -(14.0 + n * 4.0) }), "px"].concat()) {}
            }
            @if !state.buffs.is_empty() {
                div class="toj-buffs" {
                    @for buff in &state.buffs {
                        span class="toj-buff" data-key=(buff.id) data-bad=[(buff.jps_multiplier < 1.0).then_some("true")]
                            style=(["--toj-buff-left:", &short((buff.remaining / buff.duration).max(0.0))].concat()) {
                            (glyph(&buff.icon)) (buff.name) " · " (short(buff.remaining.ceil())) "s"
                        }
                    }
                }
            }
            (field.view(state, t, sinners(state, t)))
            @for burst in &tail.bursts {
                span class="toj-burst" data-key=(["burst-", &burst.id.to_string()].concat()) aria-hidden="true"
                    style=(["left:", &to_fixed(burst.x, 1), "px;top:", &to_fixed(burst.y, 1), "px"].concat()) {
                    (burst.amount)
                }
            }
            @for halo in &state.halos {
                @let (emoji, name) = match halo.kind.as_str() {
                    "sable" => ("🌘", t.s("halo-sable", "A halo of sackcloth")),
                    "seraphic" => ("😇", t.s("halo-seraphic", "A seraphic halo")),
                    _ => ("🌟", t.s("halo-gilded", "A halo of light")),
                };
                button type="button" class="toj-halo" data-key=(["halo-", &short(halo.id)].concat()) data-kind=(halo.kind)
                    style=(["left:", &to_fixed(halo.x * 100.0, 1), "%;top:", &to_fixed(halo.y * 100.0, 1), "%"].concat())
                    aria-label=(name) data-do=(doing(Action::CatchHalo(halo.id))) {
                    (glyph(emoji))
                }
            }
            (rites(state, t, tail))
        }
    }
}

/// They ring the field, each drinking a share of the rate and holding it.
fn sinners(state: &State, t: &T) -> Html {
    html! {
        @if !state.sinners.is_empty() {
            div class="toj-sinners" data-key="sinners" {
                @for sinner in &state.sinners {
                    // Still arriving, it starts further out.
                    @let radius = 56.0 - sinner.arrival * 8.0;
                    @let (sin, cos) = sinner.angle.to_radians().sin_cos();
                    @let held = fmt(sinner.swallowed, &state.number_format);
                    button type="button" class="toj-sinner" data-key=(["sinner-", &short(sinner.id)].concat())
                        data-penitent=[sinner.penitent.then_some("true")]
                        style=(["left:", &to_fixed(50.0 + cos * radius, 2), "%;top:", &to_fixed(50.0 + sin * radius, 2),
                            "%;opacity:", &to_fixed(0.35 + sinner.arrival * 0.65, 3)].concat())
                        aria-label=(t.with("strike-sinner", "Strike this Sinner and reclaim {{held}} joy", &[("held", &held)]))
                        data-do=(doing(Action::StrikeSinner(sinner.id))) {
                        (glyph(if sinner.penitent { "😇" } else { "👤" }))
                    }
                }
            }
        }
    }
}

/// What is done from the room rather than from a panel.
fn rites(state: &State, t: &T, tail: &Tail) -> Html {
    let boost = state.bowl.remaining > 0.0;
    let count = state.sinners.len();
    html! {
        div class="toj-rites" {
            @if tail.tilt.offered() {
                button type="button" data-variant="plain" data-size="sm" class="toj-btn"
                    aria-pressed=(if tail.tilt.enabled { "true" } else { "false" }) data-do=(act(&Msg::Tilt)) {
                    (glyph(if tail.tilt.enabled { "🧭" } else { "📱" }))
                    @if tail.tilt.enabled { (t.s("tilt-on", "Tilt on")) }
                    @else { (t.s("tilt-off", "Turn with the phone")) }
                }
            }
            @if boost {
                p class="toj-rite-note" data-kind="bowl" {
                    (glyph("🎳"))
                    (t.with("bowl-running", "Joy ×{{multiplier}} · {{time}} left · hands still", &[
                        ("multiplier", &to_fixed(state.bowl.multiplier, 2)),
                        ("time", &format_duration(state.bowl.remaining.ceil())),
                    ]))
                }
            }
            @if state.bowl_ready() {
                (Button::new("plain", doing(Action::OpenBowl)).draw(html! {
                    (glyph("🎳")) (t.s("bowl-open", "Bowl a globe"))
                }))
            }
            @if count > 0 {
                (Button::new("plain", doing(Action::StrikeAll)).draw(html! {
                    (glyph("👤"))
                    (t.count("strike-all", "Strike all {{count}}", "Strike all {{count}}", count as i64)
                        .replace("{{count}}", &count.to_string()))
                }))
            }
            @if state.can_ascend() {
                (Button::new("gold", doing(Action::ShowAscendDialog(true))).ready().draw(html! {
                    (glyph("☁️")) (t.s("ascend", "Ascend"))
                }))
            }
        }
    }
}

// ── The rooms ────────────────────────────────────────────────────────────────────────────────────────────────────────

const TABS: [(&str, &str); 10] = [
    ("temple", "⛪"),
    ("sources", "🕯️"),
    ("blessings", "✨"),
    ("garden", "🌱"),
    ("choir", "🎼"),
    ("exchange", "📈"),
    ("hours", "📖"),
    ("legacy", "☁️"),
    ("trophies", "🏆"),
    ("settings", "⚙️"),
];

type Room = (&'static str, &'static str);

/// The unlocked rooms in the bar's slots (or all on the rail), and those left over. The room you are in always has a
/// slot.
pub fn split(state: &State, bar: bool) -> (Vec<Room>, Vec<Room>) {
    let shown: Vec<Room> = TABS
        .into_iter()
        .filter(|(id, _)| match *id {
            "garden" => state.garden.unlocked,
            "choir" => state.choir.unlocked,
            "exchange" => state.exchange.unlocked,
            "hours" => state.hours.unlocked,
            "legacy" => state.grace > 0.0 || state.ascensions > 0.0,
            _ => true,
        })
        .collect();
    if !bar || shown.len() <= BAR_SLOTS {
        return (shown, Vec::new());
    }
    let mut slots = shown[..BAR_SLOTS - 1].to_vec();
    let hidden = shown[BAR_SLOTS - 1..].to_vec();
    if let Some(active) = hidden.iter().find(|(id, _)| *id == state.tab) {
        slots.truncate(BAR_SLOTS - 2);
        slots.push(*active);
    }
    (slots, hidden)
}

pub fn tabs(state: &State, t: &T, bar: bool, more: bool) -> Html {
    let alerts = state.alerts();
    let (slots, hidden) = split(state, bar);
    let more_alert = hidden.iter().any(|(id, _)| alerts.contains(id) && *id != state.tab);
    let variant = if bar { "bar" } else { "rail" };
    html! {
        div class="toj-tabs" data-key=(variant) data-variant=(variant) role="tablist"
            aria-label=(t.s("temple-sections", "Temple sections")) {
            @for (id, emoji) in &slots {
                @let selected = *id == state.tab;
                button type="button" role="tab" data-key=(id) data-tab=(id) data-at="tab"
                    aria-selected=(if selected { "true" } else { "false" }) aria-controls="toj-panel"
                    tabindex=(if selected { "0" } else { "-1" }) class="toj-tab" data-do=(act(&Msg::Tab((*id).into()))) {
                    span class="toj-tab-glyph" { (glyph(emoji)) }
                    span class="toj-tab-label" { (tab_label(t, id)) }
                    @if alerts.contains(id) && !selected { span class="toj-tab-dot" aria-hidden="true" {} }
                }
            }
            @if !hidden.is_empty() {
                button type="button" class="toj-tab" data-key="more" data-more="true" data-at="tab" aria-haspopup="dialog"
                    aria-expanded=(if more { "true" } else { "false" }) data-do=(act(&Msg::Rooms(true))) {
                    span class="toj-tab-glyph" { (glyph("⋯")) }
                    span class="toj-tab-label" { (t.s("tab-more", "More")) }
                    @if more_alert { span class="toj-tab-dot" aria-hidden="true" {} }
                }
            }
        }
    }
}

/// The rooms that did not fit, as a grid of doors.
pub fn sheet(state: &State, t: &T) -> Html {
    let alerts = state.alerts();
    let (_, hidden) = split(state, true);
    html! {
        div class="toj-scrim" data-key="rooms" data-sheet="true" data-do=(act(&Msg::Rooms(false))) {
            // A press inside stays inside.
            div class="toj-sheet" role="dialog" aria-modal="true" aria-labelledby="toj-rooms-title"
                data-do=(act(&Msg::Nothing)) {
                h2 class="toj-sr" id="toj-rooms-title" { (t.s("temple-sections", "Temple sections")) }
                span class="toj-sheet-grip" aria-hidden="true" {}
                div class="toj-sheet-grid" {
                    @for (id, emoji) in &hidden {
                        button type="button" class="toj-sheet-tab" data-key=(id)
                            aria-current=[(*id == state.tab).then_some("page")] data-do=(act(&Msg::Tab((*id).into()))) {
                            span class="toj-sheet-glyph" { (glyph(emoji)) }
                            span { (tab_label(t, id)) }
                            @if alerts.contains(id) && *id != state.tab { span class="toj-tab-dot" aria-hidden="true" {} }
                        }
                    }
                }
            }
        }
    }
}
