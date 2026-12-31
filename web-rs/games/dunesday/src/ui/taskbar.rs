//! The superbar (`os/Taskbar.tsx`): the Start orb, programs, the tray, the clock and its flyout, Show desktop.

use kit::Html;
use maud::html;

use super::desk::Desk;
use super::dom;
use super::icons::icon;
use super::msg::{Menu, Msg, Pos};
use super::titles::app_title;
use crate::engine::apps::AppId;
use crate::engine::date;
use crate::engine::state::DUNESDAY;

const PINNED: [AppId; 5] = [AppId::Explorer, AppId::Ie, AppId::Planner, AppId::Player, AppId::Messenger];

fn glow(app: AppId) -> &'static str {
    match app {
        AppId::Explorer => "#ffd060",
        AppId::Ie => "#52b6ff",
        AppId::Planner => "#3fc6ff",
        AppId::Player => "#ff9a3d",
        AppId::Messenger => "#6fe05a",
        AppId::Calendar => "#ff6a5a",
        AppId::Minesweeper => "#9fb6cc",
        AppId::Solitaire => "#ff6a6a",
        AppId::Spider => "#b0b0b0",
        AppId::Paint => "#ffc04a",
        AppId::Notepad => "#8fd0ff",
        AppId::Cmd => "#c0c0c0",
        _ => "#6fc8ff",
    }
}

/// The programs that have a button: pinned, then what runs.
pub fn buttons(desk: &Desk) -> Vec<AppId> {
    let mut list = if desk.compact() { Vec::new() } else { PINNED.to_vec() };
    for w in &desk.os.windows {
        if w.app != AppId::Dialog && !list.contains(&w.app) {
            list.push(w.app);
        }
    }
    list
}

/// `month` is the flyout's, counted from the year 0, while it is open.
pub fn view(desk: &Desk, start_open: bool, month: Option<i64>) -> Html {
    let t = desk.words();
    let compact = desk.compact();
    let [y, m, d, ..] = dom::local(desk.now);
    let time = dom::date_text(desk.now, &[("hour", "numeric"), ("minute", "2-digit")]);
    let short = dom::date_text(desk.now, &[("year", "numeric"), ("month", "numeric"), ("day", "numeric")]);
    let sync =
        if desk.sync.slot.is_some() { t.s("tray-sync-on", "Sync is on") } else { t.s("tray-sync-off", "Sync is off") };
    let sound = if desk.muted { t.s("sound-on", "Turn sounds on") } else { t.s("sound-off", "Mute sounds") };
    let clock = t.with("clock-open", "Date and time: {{time}}, {{date}}", &[("time", &time), ("date", &short)]);
    html! {
        nav class="ds-taskbar" data-key="taskbar" aria-label=(t.s("taskbar", "Taskbar")) {
            button type="button" class={ (if start_open { "ds-orb7 ds-orb7--open" } else { "ds-orb7" }) }
                aria-label=(t.s("start", "Start")) aria-haspopup="menu"
                aria-expanded=(if start_open { "true" } else { "false" })
                data-down=(kit::act(&Msg::Noop)) data-do=(kit::act(&Msg::Start)) {
                span class="ds-orb7-flag" aria-hidden="true" { span {} span {} span {} span {} }
            }
            ul class="ds-tb-apps" aria-label=(t.s("running-programs", "Programs")) {
                @for app in buttons(desk) {
                    @let count = desk.os.windows.iter().filter(|w| w.app == app).count();
                    @let active = desk.os.windows.iter().any(|w| w.app == app && !w.min && desk.os.active == Some(w.id));
                    @let label = app_title(t, app);
                    @let mut class = String::from("ds-tb-btn");
                    li data-key=(app.name()) {
                        button type="button"
                            class=({
                                if count > 0 { class.push_str(" ds-tb-btn--running"); }
                                if count > 1 { class.push_str(" ds-tb-btn--stack"); }
                                if active { class.push_str(" ds-tb-btn--active"); }
                                class
                            })
                            style={ "--glow:" (glow(app)) }
                            aria-label=(if count > 0 {
                                t.count("tb-running", "{{name}} ({{count}} open)", "{{name}} ({{count}} open)", count as i64)
                                    .replace("{{name}}", label).into()
                            } else {
                                label.into()
                            })
                            aria-pressed=(if active { "true" } else { "false" }) title=(label)
                            data-do=(kit::act(&Msg::TaskButton(app)))
                            data-context=(kit::act(&Msg::Context(Menu::Jump(app), Pos::asked()))) {
                            (icon(app.def().icon, if compact { 26 } else { 30 }))
                        }
                    }
                }
            }
            div class="ds-tray" {
                button type="button" class="ds-tray-btn" aria-label=(sync) title=(sync)
                    data-do=(kit::act(&Msg::Open(AppId::Sync, Default::default(), None))) {
                    (glyph(if desk.sync.slot.is_some() { CLOUD_ON } else { CLOUD_OFF }, 16))
                }
                button type="button" class="ds-tray-btn" aria-pressed=(if desk.muted { "false" } else { "true" })
                    aria-label=(sound) title=(sound) data-do=(kit::act(&Msg::Mute)) {
                    (glyph(if desk.muted { MUTED } else { LOUD }, 16))
                }
                div class="ds-tray-clockwrap" {
                    button type="button" class="ds-tray-clock" aria-haspopup="dialog" aria-label=(clock)
                        aria-expanded=(if month.is_some() { "true" } else { "false" })
                        data-down=(kit::act(&Msg::Noop)) data-do=(kit::act(&Msg::Clock)) {
                        span { (time) }
                        span { (short) }
                    }
                    @if let Some(month) = month {
                        (flyout(desk, month, (y, m, d)))
                    }
                }
            }
            @if !compact {
                button type="button" class="ds-showdesk" aria-label=(t.s("show-desktop", "Show desktop"))
                    title=(t.s("show-desktop", "Show desktop")) data-over=(kit::act(&Msg::Peek(true)))
                    data-out=(kit::act(&Msg::Peek(false))) data-do=(kit::act(&Msg::ShowDesktop)) {}
            }
        }
        @if !desk.balloons.is_empty() {
            div class="ds-balloons" data-key="balloons" {
                @for b in &desk.balloons {
                    div class="ds-balloon" role="status" data-key={ "b" (b.id) } {
                        (glyph(TROPHY, 22))
                        div style="flex:1" { strong { (b.title) } (b.body) }
                        button type="button" class="ds-mini-btn" aria-label=(t.s("dismiss", "Dismiss"))
                            data-do=(kit::act(&Msg::Dismiss(b.id))) { (glyph(CROSS, 12)) }
                    }
                }
            }
        }
    }
}

fn flyout(desk: &Desk, month: i64, today: (i64, i64, i64)) -> Html {
    let t = desk.words();
    let (year, m) = (month.div_euclid(12), month.rem_euclid(12) + 1);
    let first = date::weekday(date::days_of(year, m, 1));
    let days = date::days_of(year, m + 1, 1) - date::days_of(year, m, 1);
    let (dy, dm, dd) = date::civil(date::parse(DUNESDAY));
    let [_, _, _, hour, minute, ..] = dom::local(desk.now);
    let left = date::between(&desk.book.today, DUNESDAY).max(0);
    // Noon of the month's first, so that the zone cannot move it.
    let named = (date::days_of(year, m, 1) * 86_400_000 + 43_200_000) as f64;
    html! {
        div class="ds-flyout" role="dialog" aria-label=(t.s("clock-flyout", "Date and time"))
            data-down=(kit::act(&Msg::Noop)) {
            p class="ds-flyout-date" {
                (dom::date_text(desk.now, &[("weekday", "long"), ("month", "long"), ("day", "numeric"), ("year", "numeric")]))
            }
            div class="ds-flyout-body" {
                div class="ds-flyout-cal" {
                    div class="ds-flyout-calhead" {
                        button type="button" aria-label=(t.s("prev-month", "Previous month"))
                            data-do=(kit::act(&Msg::Month(-1))) { "◀" }
                        span { (dom::date_text(named, &[("month", "long"), ("year", "numeric")])) }
                        button type="button" aria-label=(t.s("next-month", "Next month"))
                            data-do=(kit::act(&Msg::Month(1))) { "▶" }
                    }
                    div class="ds-flyout-grid" {
                        @for day in ["S", "M", "T", "W", "T", "F", "S"] {
                            span class="ds-flyout-dow" aria-hidden="true" { (day) }
                        }
                        @for _ in 0..first { span {} }
                        @for day in 1..=days {
                            @let class = match ((year, m, day) == today, (year, m, day) == (dy, dm, dd)) {
                                (true, true) => "ds-flyout-day ds-flyout-day--today ds-flyout-day--dunes",
                                (true, false) => "ds-flyout-day ds-flyout-day--today",
                                (false, true) => "ds-flyout-day ds-flyout-day--dunes",
                                _ => "ds-flyout-day",
                            };
                            span class=(class) { (day) }
                        }
                    }
                }
                svg class="ds-flyout-clock" viewBox="0 0 100 100" aria-hidden="true" {
                    circle cx="50" cy="50" r="46" fill="#fff" stroke="#9cc6e6" stroke-width="4" {}
                    @for i in 0..12 {
                        rect x="49" y="8" width="2" height=(if i % 3 == 0 { 8 } else { 4 }) fill="#456"
                            transform={ "rotate(" (i * 30) " 50 50)" } {}
                    }
                    rect x="48" y="26" width="4" height="25" rx="2" fill="#123"
                        transform={ "rotate(" ((hour % 12) * 30 + minute / 2) " 50 50)" } {}
                    rect x="49" y="16" width="2" height="35" rx="1" fill="#234"
                        transform={ "rotate(" (minute * 6) " 50 50)" } {}
                    circle cx="50" cy="50" r="3" fill="#c8232c" {}
                }
            }
            p class="ds-flyout-foot" {
                @if left > 0 {
                    (t.count("flyout-countdown", "{{count}} day until Dunesday (18 December)",
                        "{{count}} days until Dunesday (18 December)", left))
                } @else {
                    (t.s("its-dunesday", "It’s Dunesday. Enjoy the show!"))
                }
            }
        }
    }
}

const CLOUD_ON: &str =
    "M17.5 19a4.5 4.5 0 0 0 .4-9 7 7 0 0 0-13.6 1.8A3.7 3.7 0 0 0 6 19h11.5zM8.5 13.5l2.5 2.5 4.5-4.5";
const CLOUD_OFF: &str = "M3 3l18 18M6 8.5A7 7 0 0 0 4.3 11.8 3.7 3.7 0 0 0 6 19h11.5c.5 0 1-.1 1.4-.2M9 5.3A7 7 0 0 1 18 10a4.5 4.5 0 0 1 3.6 6.6";
const LOUD: &str = "M11 5 6 9H2v6h4l5 4V5zM15.5 8.5a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14";
const MUTED: &str = "M11 5 6 9H2v6h4l5 4V5zM23 9l-6 6M17 9l6 6";
pub const TROPHY: &str = "M6 9H4.5a2.5 2.5 0 0 1 0-5H6M18 9h1.5a2.5 2.5 0 0 0 0-5H18M4 22h16M10 14.7V17c0 .6-.5 1-1 1.2-1.2.6-2 2.1-2 3.8M14 14.7V17c0 .6.5 1 1 1.2 1.2.6 2 2.1 2 3.8M18 2H6v7a6 6 0 0 0 12 0V2z";
const CROSS: &str = "M18 6 6 18M6 6l12 12";

/// A line drawing on a 24 by 24 field.
pub fn glyph(path: &str, size: u32) -> Html {
    html! {
        svg viewBox="0 0 24 24" width=(size) height=(size) fill="none" stroke="currentColor" stroke-width="2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false" { path d=(path) {} }
    }
}
