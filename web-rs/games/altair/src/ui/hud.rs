//! What stands over the canvas (`GameScreen.tsx`, `hud/`, `mobile/`, `LevelUpScreen`, `PauseOverlay`) and the screen
//! after the run (`GameOverScreen`).

use kit::js::short;
use kit::{Html, act, html, number, use_t};

use super::icons::{icon, tinted};
use super::{Altair, C, Msg, web};
use crate::engine::data::{self, SPRITES};
use crate::engine::solo_run::SoloRun;
use crate::engine::store::{GamePhase, UpgradeChoice, xp_required};
use crate::render::{self, sprite_icon};

pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// `scaleX` of a bar's fill.
fn scale(value: f64, of: f64) -> String {
    let part = if of > 0.0 { (value / of).clamp(0.0, 1.0) } else { 0.0 };
    ["transform:scaleX(", &short(part), ")"].concat()
}

/// Something a slot holds.
struct Held {
    name: &'static str,
    color: &'static str,
    icon: u32,
    words: &'static str,
    level: f64,
    evolved: bool,
    sheet: &'static str,
}

fn weapon(run: &SoloRun, at: usize) -> Option<Held> {
    let slot = run.store.weapons.get(at)?;
    let base = data::weapon(&slot.weapon_id);
    let (name, color, frame, words) = match base {
        Some(w) => (w.name.0, w.color.0, w.icon_frame, w.description.0),
        None => {
            let w = data::evolved_weapon(&slot.weapon_id)?;
            (w.name.0, w.color.0, w.icon_frame, w.description.0)
        }
    };
    let (level, evolved) = (slot.level, slot.evolved);
    Some(Held { name, color, icon: frame, words, level, evolved, sheet: SPRITES.weapon_icons.0 })
}

/// Passives first, then catalysts, in the six they share.
fn kept(run: &SoloRun, at: usize) -> Option<(bool, Held)> {
    if let Some(slot) = run.store.passives.get(at) {
        let p = data::passive(&slot.passive_id)?;
        let held = Held {
            name: p.name.0,
            color: p.color.0,
            icon: p.icon_frame,
            words: p.description.0,
            level: slot.level,
            evolved: false,
            sheet: SPRITES.passive_icons.0,
        };
        return Some((false, held));
    }
    let slot = run.store.catalysts.get(at.checked_sub(run.store.passives.len())?)?;
    let c = data::catalyst(&slot.catalyst_id)?;
    let words = c.descriptions.get((slot.level as usize).saturating_sub(1)).map_or("", |words| words.0);
    let held = Held {
        name: c.name.0,
        color: c.color.0,
        icon: c.icon_frame,
        words,
        level: slot.level,
        evolved: false,
        sheet: SPRITES.catalyst_icons.0,
    };
    Some((true, held))
}

struct Choice {
    name: String,
    words: &'static str,
    level: String,
    color: &'static str,
    /// The sheet and the frame; None for gold.
    icon: Option<(&'static str, u32)>,
}

/// `getChoiceInfo`.
fn choice(of: &UpgradeChoice) -> Choice {
    let step = |level: f64| format!("Lv.{} → {}", level as i64 - 1, level as i64);
    let new = || "NEW".to_owned();
    match of {
        UpgradeChoice::NewWeapon { weapon_id } | UpgradeChoice::UpgradeWeapon { weapon_id, .. } => {
            let upgrade = match of {
                UpgradeChoice::UpgradeWeapon { new_level, .. } => Some(*new_level),
                _ => None,
            };
            let base = data::weapon(weapon_id).map(|w| (w.name.0, w.description.0, w.color.0, w.icon_frame));
            let evolved =
                || data::evolved_weapon(weapon_id).map(|w| (w.name.0, w.description.0, w.color.0, w.icon_frame));
            let (name, words, color, frame) =
                base.or_else(|| upgrade.and_then(|_| evolved())).unwrap_or((weapon_id.0, "", "#888", 0));
            Choice {
                name: name.into(),
                words: if upgrade.is_some() { "+15% damage, enhanced effects" } else { words },
                level: upgrade.map_or_else(new, step),
                color,
                icon: Some((SPRITES.weapon_icons.0, frame)),
            }
        }
        UpgradeChoice::NewPassive { passive_id } | UpgradeChoice::UpgradePassive { passive_id, .. } => {
            let p = data::passive(passive_id);
            Choice {
                name: p.map_or(passive_id.0, |p| p.name.0).into(),
                words: p.map_or("", |p| p.description.0),
                level: match of {
                    UpgradeChoice::UpgradePassive { new_level, .. } => step(*new_level),
                    _ => new(),
                },
                color: p.map_or("#a86ad4", |p| p.color.0),
                icon: Some((SPRITES.passive_icons.0, p.map_or(0, |p| p.icon_frame))),
            }
        }
        UpgradeChoice::NewCatalyst { catalyst_id } | UpgradeChoice::UpgradeCatalyst { catalyst_id, .. } => {
            let c = data::catalyst(catalyst_id);
            let (level, at) = match of {
                UpgradeChoice::UpgradeCatalyst { new_level, .. } => {
                    (step(*new_level), (*new_level as usize).saturating_sub(1))
                }
                _ => (new(), 0),
            };
            Choice {
                name: c.map_or(catalyst_id.0, |c| c.name.0).into(),
                words: c.and_then(|c| c.descriptions.get(at)).map_or("", |words| words.0),
                level,
                color: c.map_or("#c084fc", |c| c.color.0),
                icon: Some((SPRITES.catalyst_icons.0, c.map_or(0, |c| c.icon_frame))),
            }
        }
        UpgradeChoice::Gold { .. } => Choice {
            name: "+25 Gold".into(),
            words: "Add 25 coins to your run total",
            level: String::new(),
            color: "#d9b44a",
            icon: None,
        },
    }
}

impl Altair {
    pub(super) fn run_view(&self) -> Html {
        let t = use_t(C);
        let Some(play) = &self.play else { return html! {} };
        let Some(run) = &play.run else {
            let (loaded, total) = play.loaded;
            let words = [("loaded", &loaded as &dyn std::fmt::Display), ("total", &total)];
            return html! {
                div class="fixed inset-0 bg-(--altair-hud-scrim) flex flex-col items-center justify-center gap-4" {
                    h1 class="text-3xl font-bold text-(--altair-accent) tracking-wider"
                        style="font-family:var(--altair-font-display)" { "ALTAIR" }
                    p class="text-sm text-(--altair-text-muted)" role="status" {
                        (t.with("loading-assets", "Loading assets... {{loaded}}/{{total}}", &words))
                    }
                    div class="w-48 h-2 bg-(--altair-surface) rounded-full overflow-hidden" {
                        div class="h-full bg-(--altair-accent) w-full origin-left transition-transform duration-150"
                            style=(scale(loaded as f64, total as f64)) {}
                    }
                }
            };
        };
        let phase = run.store.phase;
        if matches!(phase, GamePhase::Dead | GamePhase::Victory) {
            return self.game_over(run);
        }
        html! {
            div class="fixed inset-0 bg-(--altair-hud-scrim) overflow-hidden arrive" data-key="run"
                style="width:100vw;height:100dvh;touch-action:none;overscroll-behavior:none" {
                div class="contents" data-over=(act(&Msg::TipHide)) data-down=(act(&Msg::TipHide)) {
                    (render::game_canvas())
                }
                @if matches!(phase, GamePhase::Playing | GamePhase::Paused) { (self.hud(run)) }
                @if run.store.boss_active { (boss_bar(run)) }
                @if phase == GamePhase::Upgrading && !run.store.upgrade_choices.is_empty() { (self.level_up(run)) }
                @if phase == GamePhase::Paused { (self.pause_view()) }
                @if phase == GamePhase::Playing {
                    div class="absolute z-40 pointer-events-auto" data-key="pause-button"
                        style="top:calc(env(safe-area-inset-top, 0px) + 96px);right:calc(env(safe-area-inset-right, 0px) + 12px)" {
                        button type="button" data-do=(act(&Msg::Pause)) aria-label=(t.s("pause", "Pause"))
                            class="w-11 h-11 rounded-full bg-(--altair-hud-scrim)/40 border border-(--altair-hud-ink)/20 flex items-center justify-center text-(--altair-hud-ink)/60 hover:text-(--altair-hud-ink) transition-colors" {
                            (icon("Pause", 18, ""))
                        }
                    }
                    @if web::coarse() { (self.dpad()) }
                }
            }
        }
    }

    fn dpad(&self) -> Html {
        let right = self.settings.joystick_right();
        let stick = self.play.as_ref().map_or((0.0, 0.0), |play| play.stick);
        let place = if right {
            "right:calc(env(safe-area-inset-right, 0px) + 32px)"
        } else {
            "left:calc(env(safe-area-inset-left, 0px) + 32px)"
        };
        let thumb = format!(
            "will-change:transform;transform:translate({}px, {}px)",
            short(stick.0 * 40.0),
            short(stick.1 * 40.0)
        );
        html! {
            div class="absolute z-40 pointer-events-auto" data-key="stick"
                style=(["bottom:calc(env(safe-area-inset-bottom, 0px) + 32px);", place].concat()) {
                div data-stick data-gesture="" data-down=(act(&Msg::StickDown)) data-up=(act(&Msg::StickUp))
                    class="w-32 h-32 rounded-full border-2 border-(--altair-hud-ink)/20 bg-(--altair-hud-scrim)/30 flex items-center justify-center touch-none" {
                    div class="w-12 h-12 rounded-full bg-(--altair-hud-ink)/20 border border-(--altair-hud-ink)/30"
                        style=(thumb) {}
                }
            }
        }
    }

    fn slot(&self, at: usize, held: Option<&Held>, edge: &str, size_of_tint: &str) -> Html {
        let edge = if held.is_some() { edge } else { "border-(--altair-border) bg-(--altair-hud-scrim)/30" };
        let class = [
            "relative w-7 h-7 sm:w-9 sm:h-9 rounded-(--altair-radius-sm) border flex items-center justify-center overflow-hidden cursor-pointer ",
            edge,
        ]
        .concat();
        let over = if held.is_some() { Msg::TipOver(at) } else { Msg::TipHide };
        let tap = if held.is_some() { Msg::TipTap(at) } else { Msg::TipHide };
        html! {
            button type="button" class=(class) data-over=(act(&over)) data-do=(act(&tap))
                aria-label=[held.map(|held| held.name)] tabindex="-1" {
                @if let Some(held) = held {
                    span class="absolute inset-0" style=(["background-color:", held.color, size_of_tint].concat()) {}
                    (sprite_icon(held.sheet, held.icon, 24, ""))
                    span class="absolute bottom-0 right-0 text-xs font-bold bg-(--altair-hud-scrim)/70 px-0.5 leading-tight rounded-tl-sm text-(--altair-hud-ink)/90" {
                        (held.level as i64)
                        @if held.evolved { "★" }
                    }
                } @else {
                    span class="text-(--altair-hud-ink)/20 text-xs" { "—" }
                }
            }
        }
    }

    fn hud(&self, run: &SoloRun) -> Html {
        let t = use_t(C);
        let s = &run.store;
        let needed = xp_required(s.level);
        let health = if s.max_hp > 0.0 { s.hp / s.max_hp * 100.0 } else { 0.0 };
        let color = if health > 50.0 {
            "success"
        } else if health > 25.0 {
            "warning"
        } else {
            "danger"
        };
        let tip =
            self.play.as_ref().and_then(|play| play.tip.map(|(slot, _)| (slot, play.tip_at))).and_then(|(slot, at)| {
                let held = if slot < 6 { weapon(run, slot) } else { kept(run, slot - 6).map(|(_, held)| held) };
                held.map(|held| (held, at))
            });
        html! {
            div class="absolute inset-0 z-30 pointer-events-none" data-key="hud" {
                div class="flex items-center gap-3 px-3 py-2 bg-(--altair-hud-scrim)/40 pointer-events-auto"
                    data-over=(act(&Msg::TipHide))
                    style="padding-top:calc(env(safe-area-inset-top, 0px) + 8px);padding-left:calc(env(safe-area-inset-left, 0px) + 12px);padding-right:calc(env(safe-area-inset-right, 0px) + 12px)" {
                    div class="flex-1 max-w-[200px]" {
                        div class="flex items-center justify-between text-xs font-mono text-(--altair-hud-ink)/70 mb-0.5" {
                            span { "HP" }
                            span { (s.hp.ceil() as i64) "/" (s.max_hp.round() as i64) }
                        }
                        div class="h-2.5 rounded-full bg-(--altair-hud-scrim)/50 overflow-hidden" {
                            div class="h-full w-full origin-left transition-[transform,background-color] duration-200"
                                style=(format!("{};background-color:var(--altair-{color})", scale(s.hp, s.max_hp))) {}
                        }
                    }
                    div class="flex-1 max-w-[200px]" {
                        div class="flex items-center justify-between text-xs font-mono text-(--altair-hud-ink)/70 mb-0.5" {
                            span { "Lv." (s.level as i64) }
                            span { (s.xp as i64) "/" (needed as i64) }
                        }
                        div class="h-2.5 rounded-full bg-(--altair-hud-scrim)/50 overflow-hidden" {
                            div class="h-full bg-(--altair-info) w-full origin-left transition-transform duration-200"
                                style=(scale(s.xp, needed)) {}
                        }
                    }
                    div class="text-sm font-mono font-bold text-(--altair-hud-ink)/90 tabular-nums" {
                        (clock(s.time_survived))
                    }
                    div class="text-xs font-mono text-(--altair-hud-ink)/60" {
                        span class="text-(--altair-hud-ink)/90 font-bold" { (s.kills as i64) }
                        " " (t.s("kills-game-hud", "kills"))
                    }
                    div class="text-xs font-mono text-(--altair-warning)" {
                        (s.coins as i64) " "
                        span class="text-(--altair-hud-ink)/40" { (t.s("coins-game-hud", "coins")) }
                    }
                }
                div class="relative flex items-center justify-center gap-2 sm:gap-4 px-2 sm:px-3 py-1.5 bg-(--altair-hud-scrim)/30 pointer-events-auto"
                    style="padding-left:calc(env(safe-area-inset-left, 0px) + 8px);padding-right:calc(env(safe-area-inset-right, 0px) + 8px)" {
                    div class="flex gap-0.5 sm:gap-1" {
                        @for at in 0..6 {
                            @let held = weapon(run, at);
                            @let edge = if held.as_ref().is_some_and(|h| h.evolved) {
                                "border-(--altair-warning)"
                            } else {
                                "border-(--altair-border-bright)"
                            };
                            (self.slot(at, held.as_ref(), edge, "25"))
                        }
                    }
                    div class="w-px h-5 sm:h-6 bg-(--altair-hud-ink)/20" {}
                    div class="flex gap-0.5 sm:gap-1" {
                        @for at in 0..6 {
                            @let held = kept(run, at);
                            @let edge = if held.as_ref().is_some_and(|h| h.0) {
                                "border-(--altair-accent)"
                            } else {
                                "border-(--altair-rare)"
                            };
                            (self.slot(at + 6, held.as_ref().map(|h| &h.1), edge, "20"))
                        }
                    }
                }
                @if let Some((held, at)) = tip {
                    div class="rounded-(--altair-radius) bg-(--altair-hud-scrim)/85 border border-(--altair-hud-ink)/15 px-3 py-2 text-left pointer-events-auto z-50"
                        data-key="tip" role="tooltip"
                        style=(format!(
                            "position:fixed;top:calc(env(safe-area-inset-top, 0px) + 100px);width:224px;left:max(8px, min({}px, 100vw - 232px))",
                            short(at - 112.0)
                        )) {
                        div class="flex items-baseline gap-1.5 mb-1" {
                            span class="text-xs font-bold text-(--altair-hud-ink)/95" { (held.name) }
                            span class="text-xs font-mono text-(--altair-hud-ink)/50" {
                                "Lv." (held.level as i64)
                                @if held.evolved { " ★" }
                            }
                        }
                        p class="text-xs leading-relaxed text-(--altair-hud-ink)/65" { (held.words) }
                    }
                }
            }
        }
    }

    fn level_up(&self, run: &SoloRun) -> Html {
        let t = use_t(C);
        let s = &run.store;
        let level = s.level as i64;
        let count = s.upgrade_choices.len();
        html! {
            div class="absolute inset-0 z-50 flex items-center-safe justify-center-safe altair-overlay overflow-y-auto"
                data-key="level-up" style="touch-action:pan-y" {
                div class="absolute inset-0 bg-(--altair-hud-scrim)/70" {}
                div class="relative z-10 w-full max-w-2xl mx-4 my-4 sm:my-0" {
                    div class="text-center mb-4 sm:mb-6" {
                        h2 class="text-3xl font-black text-(--altair-info) tracking-wider" {
                            (t.with("level-heading", "LEVEL {{level}}", &[("level", &level)]))
                        }
                        p class="text-sm text-(--altair-text-muted) mt-1" { (t.s("choose-upgrade", "Choose an upgrade")) }
                    }
                    div class="flex gap-2 sm:gap-3 justify-center flex-wrap" {
                        @for (i, offered) in s.upgrade_choices.iter().enumerate() {
                            @let info = choice(offered);
                            @let edge = if self.focus == i {
                                "border-2 border-(--altair-accent) ring-2 ring-(--altair-accent)/30 scale-[1.03]"
                            } else {
                                "border-(--altair-border)"
                            };
                            div class="relative group" data-key=(format!("{level}-{i}-{}", info.name)) {
                                button type="button" data-do=(act(&Msg::Pick(i))) aria-current=[(self.focus == i).then_some("true")]
                                    class={
                                        "altair-scan-surface w-36 sm:w-44 p-3 sm:p-4 rounded-(--altair-radius-lg) border bg-(--altair-surface) hover:bg-(--altair-surface-hover) hover:border-(--altair-border-bright) transition-colors text-left altair-modal "
                                        (edge)
                                    }
                                    style=(format!("animation-delay:{}s", short(i as f64 * 0.05))) {
                                    div class="w-10 h-10 rounded-(--altair-radius) mb-3 flex items-center justify-center"
                                        style=(format!("background-color:{0}20;border:1px solid {0}40", info.color)) {
                                        @match info.icon {
                                            Some((sheet, frame)) => (sprite_icon(sheet, frame, 28, "")),
                                            None => (tinted("Coins", 20, "", Some(&["color:", info.color].concat()))),
                                        }
                                    }
                                    h3 class="font-bold text-sm text-(--altair-text) mb-0.5" { (info.name) }
                                    @if !info.level.is_empty() {
                                        @let color = if info.level == "NEW" { "var(--altair-success)" } else { info.color };
                                        span class="text-xs font-bold uppercase tracking-wider" style=(["color:", color].concat()) {
                                            (info.level)
                                        }
                                    }
                                    p class="text-xs text-(--altair-text-muted) mt-1 leading-tight" { (info.words) }
                                }
                                @if s.banishes_remaining > 0.0 && info.icon.is_some() {
                                    @let words = t.count("banish-title", "Banish ({{count}} left)", "Banish ({{count}} left)", s.banishes_remaining as i64);
                                    button type="button" data-do=(act(&Msg::Banish(i))) title=(words) aria-label=(words)
                                        class="absolute -top-2 -right-2 w-6 h-6 rounded-full bg-(--altair-danger) text-(--altair-hud-ink) flex items-center justify-center opacity-0 group-hover:opacity-100 focus-visible:opacity-100 pointer-coarse:opacity-100 transition-opacity" {
                                        (icon("X", 12, ""))
                                    }
                                }
                            }
                        }
                    }
                    div class="text-center mt-3 text-xs text-(--altair-text-dim) font-mono hidden sm:block" {
                        (t.with(
                            "keyboard-hint-level-up-screen",
                            "[A/D] or [←/→] navigate · [Space] select · [1-{{count}}] quick pick",
                            &[("count", &count)],
                        ))
                    }
                    @if s.rerolls_remaining > 0.0 {
                        div class="text-center mt-4" {
                            button type="button" data-do=(act(&Msg::Reroll))
                                class="inline-flex items-center gap-2 px-4 py-2 rounded-(--altair-radius) bg-(--altair-surface) border border-(--altair-border) text-sm font-medium text-(--altair-text-muted) hover:text-(--altair-text) hover:bg-(--altair-surface-hover) transition-colors" {
                                (icon("RotateCcw", 14, ""))
                                (t.count("reroll", "Reroll ({{count}} left)", "Reroll ({{count}} left)", s.rerolls_remaining as i64))
                            }
                        }
                    }
                }
            }
        }
    }

    fn pause_view(&self) -> Html {
        let t = use_t(C);
        let focus = |i: usize| if self.focus == i { " ring-2 ring-(--altair-accent)/50 scale-[1.03]" } else { "" };
        let button = |msg: Msg, i: usize, class: &str, words: &str| {
            html! {
                button type="button" data-do=(act(&msg)) class=([class, focus(i)].concat()) { (words) }
            }
        };
        html! {
            div class="absolute inset-0 z-50 flex flex-col items-center justify-center altair-overlay" data-key="paused" {
                div class="absolute inset-0 bg-(--altair-hud-scrim)/70" {}
                div class="altair-scan-surface absolute inset-0 sm:relative sm:inset-auto z-10 flex flex-col items-center justify-center bg-(--altair-surface) sm:rounded-(--altair-radius-lg) sm:p-8 p-6" {
                    h2 class="text-5xl font-black text-(--altair-text) mb-8 tracking-wider" {
                        (t.s("paused-heading", "PAUSED"))
                    }
                    div class="flex flex-col gap-3 w-56 sm:w-48" {
                        (button(Msg::Pause, 0, "py-3 bg-(--altair-accent) hover:bg-(--altair-accent-hover) text-(--altair-accent-fg) font-bold rounded-(--altair-radius) tracking-widest uppercase transition-colors", t.s("resume", "Resume")))
                        (button(Msg::PauseSettings, 1, "py-3 bg-(--altair-surface-hover) hover:bg-(--altair-surface) border border-(--altair-border) text-(--altair-text) font-bold rounded-(--altair-radius) tracking-widest uppercase transition-colors", t.s("settings", "Settings")))
                        (button(Msg::Abandon, 2, "py-3 bg-(--altair-surface-hover) hover:bg-(--altair-surface) border border-(--altair-border) text-(--altair-text-muted) hover:text-(--altair-text) font-bold rounded-(--altair-radius) tracking-widest uppercase transition-colors text-sm", t.s("quit-to-menu", "Quit to Menu")))
                    }
                    div class="text-(--altair-text-dim) text-xs font-mono mt-6" {
                        (t.s("keyboard-hint", "[Esc] resume · [W/S] navigate · [Space] select"))
                    }
                }
            }
        }
    }

    fn game_over(&self, run: &SoloRun) -> Html {
        let t = use_t(C);
        let s = &run.store;
        let victory = s.phase == GamePhase::Victory;
        let focus = |i: usize| if self.focus == i { " ring-2 ring-(--altair-accent)/50 scale-[1.02]" } else { "" };
        let greed = self.meta.level("meta_greed");
        let greed_times = format!("{:.1}", 1.0 + greed * 0.1);
        let heat_times = format!("{:.2}", data::heat_modifiers(s.heat).payout);
        let total = self.payout();
        let stat = |name: &str, value: String, words: &str| {
            html! {
                div class="text-center p-2 rounded-(--altair-radius) bg-(--altair-bg-subtle)" {
                    (icon(name, 16, "mx-auto mb-1 text-(--altair-text-muted)"))
                    div class="text-lg font-bold text-(--altair-text)" { (value) }
                    div class="text-xs text-(--altair-text-dim)" { (words) }
                }
            }
        };
        let line = |words: &str, value: String, color: &str| {
            html! {
                div class="flex justify-between text-(--altair-text-muted)" {
                    span { (words) }
                    span class=(color) { (value) }
                }
            }
        };
        let b = &s.coin_breakdown;
        let paid = [
            (b.enemy_drops, t.s("enemy-drops", "Enemy drops"), "text-(--altair-text)"),
            (b.boss_kills, t.s("boss-kills", "Boss kills"), "text-(--altair-text)"),
            (b.chest_drops, t.s("treasure-chests", "Treasure chests"), "text-(--altair-text)"),
            (b.survival_bonus, t.s("survival-bonus", "Survival bonus"), "text-(--altair-text)"),
            (b.kill_milestones, t.s("kill-milestones", "Kill milestones"), "text-(--altair-text)"),
            (b.completion_bonus, t.s("completion-bonus", "Completion bonus"), "text-(--altair-text)"),
            (b.first_clear_bonus, t.s("first-clear-bonus", "First clear bonus"), "text-(--altair-success)"),
        ];
        let time = clock(s.time_survived);
        html! {
            div class="absolute inset-0 z-50 flex items-center justify-center altair-overlay" data-key="game-over" {
                div class="absolute inset-0 bg-(--altair-hud-scrim)/80" {}
                div class="altair-scan-surface relative z-10 w-full max-w-md mx-4 bg-(--altair-surface) border border-(--altair-border) rounded-(--altair-radius-lg) p-6 altair-modal max-h-[100dvh] overflow-y-auto" {
                    div class="text-center mb-6" {
                        @if victory {
                            (icon("Trophy", 48, "w-12 h-12 text-(--altair-warning) mx-auto mb-2"))
                            h2 class="text-3xl font-black text-(--altair-warning) tracking-wider" { (t.s("victory", "VICTORY")) }
                            p class="text-(--altair-text-muted) text-sm" { (t.s("victory-subtitle", "You survived 20:00!")) }
                        } @else {
                            (icon("Skull", 48, "w-12 h-12 text-(--altair-danger) mx-auto mb-2"))
                            h2 class="text-3xl font-black text-(--altair-danger) tracking-wider" { (t.s("defeated", "DEFEATED")) }
                            p class="text-(--altair-text-muted) text-sm" {
                                (t.with("defeated-subtitle", "You fell at {{time}}", &[("time", &time)]))
                            }
                        }
                    }
                    div class="grid grid-cols-3 gap-3 mb-6" {
                        (stat("Clock", time.clone(), t.s("stat-time", "Time")))
                        (stat("Crosshair", (s.kills as i64).to_string(), t.s("stat-kills", "Kills")))
                        (stat("Layers", format!("Lv.{}", s.level as i64), t.s("stat-level", "Level")))
                    }
                    div class="mb-6 p-3 rounded-(--altair-radius) bg-(--altair-bg-subtle) border border-(--altair-border)" {
                        div class="flex items-center gap-2 mb-2" {
                            (icon("Coins", 16, "text-(--altair-warning)"))
                            span class="text-sm font-bold text-(--altair-text)" { (t.s("coin-payout", "Coin Payout")) }
                        }
                        div class="flex flex-col gap-1 text-xs" {
                            @for (coins, words, color) in paid {
                                @if coins > 0.0 { (line(words, format!("+{}", coins as i64), color)) }
                            }
                            div class="border-t border-(--altair-border) pt-1 mt-1" {
                                (line(t.s("subtotal", "Subtotal"), (s.coins as i64).to_string(), "text-(--altair-text)"))
                                @if greed > 0.0 {
                                    (line(
                                        &t.with("greed-multiplier", "Greed (×{{multiplier}})", &[("multiplier", &greed_times)]),
                                        format!("×{greed_times}"),
                                        "text-(--altair-success)",
                                    ))
                                }
                                @if s.double_time {
                                    (line(t.s("double-time-game-over-screen", "Double Time (×1.5)"), "×1.5".into(), "text-(--altair-warning)"))
                                }
                                @if s.heat > 0.0 {
                                    (line(
                                        &t.with("heat-multiplier", "Heat {{tier}} (×{{multiplier}})", &[("tier", &(s.heat as i64)), ("multiplier", &heat_times)]),
                                        format!("×{heat_times}"),
                                        "text-(--altair-amber)",
                                    ))
                                }
                            }
                            div class="flex justify-between font-bold text-sm pt-1" {
                                span class="text-(--altair-warning)" { (t.s("total", "Total")) }
                                span class="text-(--altair-warning)" {
                                    (t.count("total-coins", "{{count}} coin", "{{count}} coins", total as i64))
                                }
                            }
                        }
                    }
                    div class="flex flex-col gap-2" {
                        button type="button" data-do=(act(&Msg::Again))
                            class=(["py-3 rounded-(--altair-radius-lg) font-bold text-(--altair-accent-fg) bg-(--altair-accent) hover:bg-(--altair-accent-hover) transition-colors", focus(0)].concat()) {
                            (t.s("play-again", "Play Again"))
                        }
                        button type="button" data-do=(act(&Msg::ToShop))
                            class=(["py-2.5 rounded-(--altair-radius-lg) font-semibold text-(--altair-text) bg-(--altair-surface-hover) border border-(--altair-border) hover:bg-(--altair-surface-active) transition-colors", focus(1)].concat()) {
                            (t.s("meta-shop", "Meta Shop"))
                        }
                        button type="button" data-do=(act(&Msg::ToMenu))
                            class=(["py-2 min-h-11 rounded-(--altair-radius-lg) font-medium text-(--altair-text-muted) hover:text-(--altair-text) transition-colors text-sm", focus(2)].concat()) {
                            (t.s("main-menu", "Main Menu"))
                        }
                    }
                }
            }
        }
    }
}

/// `BossHealthBar`.
fn boss_bar(run: &SoloRun) -> Html {
    let Some((enemy, def)) = run
        .world
        .enemies
        .iter()
        .find(|enemy| enemy.is_boss)
        .and_then(|enemy| Some((enemy, data::boss(&enemy.boss_id?)?)))
    else {
        return html! {};
    };
    html! {
        div class="absolute inset-x-0 z-40 pointer-events-none px-4" data-key="boss"
            style="top:calc(env(safe-area-inset-top, 0px) + 64px);padding-left:calc(env(safe-area-inset-left, 0px) + 16px);padding-right:calc(env(safe-area-inset-right, 0px) + 16px)" {
            div class="max-w-xl mx-auto" {
                div class="flex items-center justify-between mb-1" {
                    div {
                        span class="text-xs font-mono text-(--altair-text-dim) uppercase tracking-wider" { (def.title) }
                        h3 class="text-sm font-bold text-(--altair-hud-ink) leading-tight" { (def.name) }
                    }
                    span class="text-xs font-mono text-(--altair-text-dim)" {
                        "Phase " (number(enemy.boss_phase.unwrap_or(0.0))) "/" (def.phases.len())
                    }
                }
                div class="h-3 rounded-full bg-(--altair-hud-scrim)/60 overflow-hidden border border-(--altair-hud-ink)/10" {
                    div class="h-full w-full origin-left transition-[transform,background-color] duration-300"
                        style=(format!("{};background-color:{1};box-shadow:0 0 8px {1}", scale(enemy.hp, enemy.max_hp), def.color)) {}
                }
            }
        }
    }
}
