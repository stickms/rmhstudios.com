//! `ClassSelectScreen.tsx`, `MetaShopScreen.tsx` and `SettingsScreen.tsx`.

use kit::data::{List, Map, Text};
use kit::{Html, act, html, use_t};

use super::icons::icon;
use super::store::BIND_ACTIONS;
use super::tables::Shop;
use super::{Altair, C, Msg, web};
use crate::engine::data::{self, CLASSES, ClassDef, META_UPGRADES, WAVES};
use crate::render::{class_sheet, sprite_icon};

static SHOP: Shop = kit::table!("shop");

const BACK: &str = "py-3 rounded-(--altair-radius-lg) font-semibold text-(--altair-text) bg-(--altair-surface) border border-(--altair-border) hover:bg-(--altair-surface-hover) transition-colors";
const ROW: &str = "py-2.5 px-4 rounded-(--altair-radius) bg-(--altair-surface) border border-(--altair-border)";
const DETAIL: &str = "px-3 py-2 rounded-(--altair-radius) bg-(--altair-bg-subtle)";

fn difficulty(of: &str) -> &'static str {
    match of {
        "Easy" => "var(--altair-success)",
        "Medium" => "var(--altair-warning)",
        _ => "var(--altair-danger)",
    }
}

fn key_label(code: &str) -> String {
    let said = match code {
        "ArrowUp" => "↑",
        "ArrowDown" => "↓",
        "ArrowLeft" => "←",
        "ArrowRight" => "→",
        "Escape" => "Esc",
        "ShiftLeft" => "L.Shift",
        "ShiftRight" => "R.Shift",
        "ControlLeft" => "L.Ctrl",
        "ControlRight" => "R.Ctrl",
        other => return other.replacen("Key", "", 1).replacen("Digit", "", 1),
    };
    said.to_owned()
}

impl Altair {
    pub(super) fn class_view(&self) -> Html {
        let t = use_t(C);
        let chosen = self.chosen.as_deref().and_then(data::class);
        html! {
            div class="altair-scan flex flex-col flex-1 px-4 pt-4 pb-12 max-w-3xl w-full mx-auto" data-key="class-select"
                data-over=(act(&Msg::DoubleTimeHint(false))) {
                h2 class="text-2xl font-bold text-(--altair-text) mb-1" { (t.s("choose-your-class", "Choose Your Class")) }
                div class="grid grid-cols-2 md:grid-cols-4 gap-3 mb-6" data-over=(act(&Msg::Lock(None))) {
                    @for (i, class) in CLASSES.iter().enumerate() {
                        (self.class_card(i, class))
                    }
                }
                @if let Some(class) = chosen { (self.class_details(class)) }
                (self.double_time_toggle())
                (self.heat_picker())
                div class="mt-auto flex gap-3" {
                    button type="button" data-do=(act(&Msg::Menu))
                        class="flex-1 py-3 rounded-(--altair-radius-lg) font-semibold text-(--altair-text-muted) bg-(--altair-surface) border border-(--altair-border) hover:bg-(--altair-surface-hover) transition-colors" {
                        (t.s("back", "Back"))
                    }
                    button type="button" data-do=(act(&Msg::Begin)) disabled[self.chosen.is_none() || self.starting.is_some()]
                        class={
                            "flex-2 py-3 rounded-(--altair-radius-lg) font-bold text-(--altair-accent-fg) transition-colors "
                            (if self.chosen.is_some() {
                                "bg-(--altair-accent) hover:bg-(--altair-accent-hover)"
                            } else {
                                "bg-(--altair-surface-active) text-(--altair-text-dim) cursor-not-allowed"
                            })
                        } {
                        (t.s("begin-run", "Begin Run"))
                    }
                }
            }
        }
    }

    fn class_card(&self, i: usize, class: &'static ClassDef) -> Html {
        let unlocked = self.meta.unlocked(&class.id);
        let chosen = self.chosen.as_deref() == Some(class.id.0);
        let edge = if chosen {
            "border-2 scale-[1.02] shadow-(--altair-shadow)"
        } else if self.focus == i {
            "border-2 border-(--altair-accent)/60 ring-1 ring-(--altair-accent)/30 bg-(--altair-surface-hover)"
        } else if unlocked {
            "border-(--altair-border) hover:border-(--altair-border-bright) hover:bg-(--altair-surface-hover)"
        } else {
            "border-(--altair-border) cursor-not-allowed"
        };
        let open = self.lock_open.as_deref() == Some(class.id.0);
        let card = [
            "relative p-4 rounded-(--altair-radius-lg) border text-left transition-colors bg-(--altair-surface) ",
            edge,
        ]
        .concat();
        let inside = html! {
            (sprite_icon(&class_sheet(&class.id), 0, 40, "block"))
            h3 class="font-bold text-sm mt-2" style=(["color:", &class.color].concat()) { (class.name) }
            span class="text-xs font-bold uppercase tracking-wider" style=(["color:", difficulty(&class.difficulty)].concat()) {
                (class.difficulty)
            }
        };
        if unlocked {
            let style = chosen.then(|| format!("border-color:{0};box-shadow:0 0 20px {0}30", class.color));
            return html! {
                button type="button" data-key=(class.id) data-do=(act(&Msg::Choose(class.id.0.to_owned()))) class=(card)
                    aria-pressed=(if chosen { "true" } else { "false" }) style=[style] {
                    (inside)
                }
            };
        }
        let t = use_t(C);
        let over = act(&Msg::Lock(Some(class.id.0.to_owned())));
        let can = class.unlock_cost > 0.0 && self.meta.coins() >= class.unlock_cost;
        let cost = class.unlock_cost as i64;
        html! {
            div data-key=(class.id) class=(card) data-over=(over) style=[open.then_some("z-index:20")] {
                div class="opacity-50" { (inside) }
                button type="button" data-do=(over) aria-expanded=(if open { "true" } else { "false" }) aria-label=(class.name)
                    class="absolute inset-0 flex items-center justify-center rounded-(--altair-radius-lg) bg-(--altair-hud-scrim)/50 z-10" {
                    (icon("Lock", 20, "text-(--altair-text-dim)"))
                }
                @if open {
                    div class="absolute top-full left-1/2 -translate-x-1/2 mt-2 z-50 w-48 p-3 rounded-(--altair-radius) bg-(--altair-surface) border border-(--altair-border) shadow-(--altair-shadow) pointer-events-auto" {
                        div class="absolute -top-1.5 left-1/2 -translate-x-1/2 w-3 h-3 rotate-45 bg-(--altair-surface) border-l border-t border-(--altair-border)" {}
                        div class="relative flex flex-col items-center text-center gap-2" {
                            (icon("Lock", 14, "text-(--altair-text-dim)"))
                            span class="text-xs font-semibold text-(--altair-text)" { (class.name) }
                            p class="text-xs text-(--altair-text-muted) leading-snug" { (class.unlock_condition) }
                            @if class.unlock_cost > 0.0 {
                                span class="flex items-center gap-1 text-xs font-bold text-(--altair-warning)" {
                                    (icon("Coins", 12, ""))
                                    (t.count("unlock-cost-coins", "{{cost}} coin", "{{cost}} coins", cost).replace("{{cost}}", &cost.to_string()))
                                }
                                button type="button" disabled[!can] data-do=(act(&Msg::Unlock(class.id.0.to_owned())))
                                    class={
                                        "w-full mt-1 py-1.5 rounded-(--altair-radius) text-xs font-semibold transition-colors text-center "
                                        (if can {
                                            "bg-(--altair-accent) hover:bg-(--altair-accent-hover) text-(--altair-accent-fg) cursor-pointer"
                                        } else {
                                            "bg-(--altair-surface-active) text-(--altair-text-dim) cursor-not-allowed pointer-events-none"
                                        })
                                    } {
                                    @if can { (t.s("purchase", "Purchase")) } @else { (t.s("not-enough-coins-label", "Not enough coins")) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn class_details(&self, class: &'static ClassDef) -> Html {
        let t = use_t(C);
        let weapon = data::weapon(&class.starting_weapon_id);
        let ability = |name: &str, color: &str, of: &data::AbilityDef, when: &str| {
            html! {
                div class=(DETAIL) {
                    div class="flex items-center gap-2 mb-1" {
                        (icon(name, 12, color))
                        span class="text-xs font-bold text-(--altair-text)" { (of.name) }
                        span class="text-xs text-(--altair-text-dim)" { (when) }
                    }
                    p class="text-xs text-(--altair-text-muted)" { (of.description) }
                }
            }
        };
        html! {
            div class="p-5 rounded-(--altair-radius-lg) border bg-(--altair-surface) mb-6 altair-modal" data-key="details"
                style=(format!("border-color:{}40", class.color)) {
                div class="flex items-start gap-4 mb-4" {
                    (sprite_icon(&class_sheet(&class.id), 0, 64, "shrink-0"))
                    div {
                        h3 class="text-xl font-bold" style=(["color:", &class.color].concat()) { (class.name) }
                        p class="text-sm text-(--altair-text-muted) italic" { (class.tagline) }
                        p class="text-xs text-(--altair-text-dim) mt-1" { (class.description) }
                    }
                }
                @if let Some(weapon) = weapon {
                    div class="flex items-center gap-2 px-3 py-2 rounded-(--altair-radius) bg-(--altair-bg-subtle) mb-3" {
                        (icon("Swords", 14, "text-(--altair-text-muted)"))
                        span class="text-xs text-(--altair-text-muted)" { (t.s("starting-weapon", "Starting weapon:")) }
                        span class="text-xs font-bold text-(--altair-text)" { (weapon.name) }
                    }
                }
                div class="flex flex-col gap-2" {
                    (ability("Shield", "text-(--altair-info)", &class.ability1, t.s("ability-innate", "Innate")))
                    (ability("Zap", "text-(--altair-warning)", &class.ability2, t.s("ability-lv10", "Lv.10")))
                }
            }
        }
    }

    fn double_time_toggle(&self) -> Html {
        let t = use_t(C);
        let name = t.s("double-time-lobby-waiting", "Double Time");
        if self.meta.double_time_unlocked() {
            let on = self.settings.double_time();
            return html! {
                button type="button" data-key="double-time" data-do=(act(&Msg::DoubleTime)) role="switch"
                    aria-checked=(if on { "true" } else { "false" })
                    class="flex items-center gap-3 px-4 py-3 rounded-(--altair-radius-lg) bg-(--altair-surface) border border-(--altair-border) mb-4 cursor-pointer select-none hover:bg-(--altair-surface-hover) transition-colors w-full text-left" {
                    div class={ "w-9 h-5 rounded-full relative transition-colors " (if on { "bg-(--altair-warning)" } else { "bg-(--altair-surface-active)" }) } {
                        div class={ "absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-(--altair-text) transition-transform" (if on { " translate-x-4" } else { "" }) } {}
                    }
                    div class="flex items-center gap-2" {
                        (icon("Zap", 16, if on { "text-(--altair-warning)" } else { "text-(--altair-text-dim)" }))
                        span class="text-sm font-semibold text-(--altair-text)" { (name) }
                        span class="text-xs text-(--altair-text-dim)" { (t.s("double-time-speed", "2x game speed")) }
                    }
                }
            };
        }
        html! {
            div class="relative mb-4" data-key="double-time-locked" data-over=(act(&Msg::DoubleTimeHint(true))) {
                button type="button" data-do=(act(&Msg::DoubleTimeHint(true)))
                    aria-expanded=(if self.double_time_hint { "true" } else { "false" })
                    class="w-full flex items-center gap-3 px-4 py-3 rounded-(--altair-radius-lg) bg-(--altair-surface) border border-(--altair-border) opacity-50 cursor-pointer select-none" {
                    div class="w-9 h-5 rounded-full relative bg-(--altair-surface-active)" {
                        div class="absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-(--altair-hud-ink)/50" {}
                    }
                    div class="flex items-center gap-2" {
                        (icon("Lock", 14, "text-(--altair-text-dim)"))
                        span class="text-sm font-semibold text-(--altair-text-dim)" { (name) }
                        span class="text-xs text-(--altair-text-dim)" { (t.s("locked", "Locked")) }
                    }
                }
                @if self.double_time_hint {
                    div class="absolute bottom-full left-1/2 -translate-x-1/2 mb-2 z-50 w-56 p-3 rounded-(--altair-radius) bg-(--altair-surface) border border-(--altair-border) shadow-(--altair-shadow)" {
                        div class="absolute -bottom-1.5 left-1/2 -translate-x-1/2 w-3 h-3 rotate-45 bg-(--altair-surface) border-r border-b border-(--altair-border)" {}
                        div class="relative flex flex-col items-center text-center gap-1.5" {
                            (icon("Zap", 16, "text-(--altair-warning)"))
                            span class="text-xs font-bold text-(--altair-text)" { (name) }
                            p class="text-xs text-(--altair-text-muted) leading-snug" {
                                (t.s("double-time-unlock-hint", "Complete a run (survive 20:00) to unlock 2x game speed mode"))
                            }
                        }
                    }
                }
            }
        }
    }

    /// Heat tiers: harder enemies, better pay. Hidden until the account has cleared the game once.
    fn heat_picker(&self) -> Html {
        let unlocked = self.heat_unlocked;
        if unlocked <= 0.0 {
            return html! {};
        }
        let t = use_t(C);
        // A saved choice above what is unlocked (another account on this browser) is shown at the cap.
        let value = self.settings.heat().min(unlocked);
        let mods = data::heat_modifiers(value);
        let pct = |m: f64| ((m - 1.0) * 100.0).round() as i64;
        let step = |name: &str, to: f64, off: bool, words: &str| {
            html! {
                button type="button" disabled[off] data-do=(act(&Msg::Heat(to))) aria-label=(words)
                    class="size-9 pointer-coarse:size-11 rounded-(--altair-radius) flex items-center justify-center border border-(--altair-border) text-(--altair-text) hover:bg-(--altair-surface-hover) disabled:opacity-40 disabled:cursor-not-allowed transition-colors" {
                    (icon(name, 14, ""))
                }
            }
        };
        let tier = value as i64;
        html! {
            div class="flex items-center gap-3 px-4 py-3 rounded-(--altair-radius-lg) bg-(--altair-surface) border border-(--altair-border) mb-4 arrive" data-key="heat" {
                (icon("Flame", 16, if value > 0.0 { "text-(--altair-amber)" } else { "text-(--altair-text-dim)" }))
                div class="flex-1 min-w-0" {
                    div class="flex items-baseline gap-2" {
                        span class="text-sm font-semibold text-(--altair-text)" { (t.s("heat-label", "Heat")) }
                        span class="text-sm font-mono text-(--altair-amber)" data-testid="heat-value" { (tier) }
                        @if tier == 0 { span class="text-xs text-(--altair-text-dim)" { (t.s("heat-standard", "Standard")) } }
                    }
                    @if tier > 0 {
                        p class="text-xs text-(--altair-text-muted)" {
                            (t.with(
                                "heat-effects",
                                "Enemies +{{hp}}% health, +{{dmg}}% damage · Coins +{{pay}}%",
                                &[("hp", &pct(mods.hp)), ("dmg", &pct(mods.damage)), ("pay", &pct(mods.payout))],
                            ))
                        }
                    }
                    @if value == unlocked && unlocked < WAVES.heat_max {
                        p class="text-xs text-(--altair-text-dim)" {
                            (t.with("heat-next", "Win at Heat {{tier}} to unlock Heat {{next}}", &[("tier", &tier), ("next", &(tier + 1))]))
                        }
                    }
                }
                (step("Minus", value - 1.0, value <= 0.0, t.s("heat-lower", "Lower Heat")))
                (step("Plus", value + 1.0, value >= unlocked.min(WAVES.heat_max), t.s("heat-raise", "Raise Heat")))
            }
        }
    }

    pub(super) fn shop_view(&self) -> Html {
        let t = use_t(C);
        let coins = self.meta.coins();
        let categories: &Map<Text> = &SHOP.categories;
        html! {
            div class="altair-scan flex flex-col flex-1 px-4 pt-4 pb-12 max-w-2xl w-full mx-auto" data-key="shop" {
                div class="flex items-center justify-between mb-6" {
                    h2 class="text-2xl font-bold text-(--altair-text)" { (t.s("meta-shop-title", "Meta Shop")) }
                    div class="flex items-center gap-2 px-4 py-2 rounded-(--altair-radius-lg) bg-(--altair-surface) border border-(--altair-warning)/30" {
                        (icon("Coins", 18, "text-(--altair-warning)"))
                        span class="text-lg font-bold text-(--altair-warning)" { (coins as i64) }
                    }
                }
                @for category in &SHOP.order {
                    div class="mb-6" {
                        h3 class="text-sm font-semibold text-(--altair-text) mb-3" { (category) }
                        div class="grid grid-cols-1 sm:grid-cols-2 gap-3" {
                            @for def in META_UPGRADES.iter().filter(|def| {
                                categories.get(&def.id).map_or("Utility", |c| c.0) == category.0
                            }) {
                                @let level = self.meta.level(&def.id);
                                @let maxed = level >= def.max_level;
                                @let cost = def.costs.get(level as usize).copied().unwrap_or(0.0);
                                div data-key=(def.id) class={
                                    "p-4 rounded-(--altair-radius-lg) border transition-colors "
                                    (if maxed {
                                        "border-(--altair-success)/30 bg-(--altair-success-dim)"
                                    } else {
                                        "border-(--altair-border) bg-(--altair-surface) hover:bg-(--altair-surface-hover)"
                                    })
                                } {
                                    div class="flex items-start justify-between mb-2" {
                                        div {
                                            h3 class="font-semibold text-sm text-(--altair-text)" { (def.name) }
                                            p class="text-xs text-(--altair-text-muted) mt-0.5" { (def.description) }
                                        }
                                        @if maxed { (icon("Check", 16, "text-(--altair-success) shrink-0")) }
                                    }
                                    div class="flex gap-1 mb-3" role="img" aria-label=(format!("Lv.{}/{}", level as i64, def.max_level as i64)) {
                                        @for i in 0..def.max_level as u32 {
                                            div class={ "h-1.5 flex-1 rounded-full " (if f64::from(i) < level { "bg-(--altair-accent)" } else { "bg-(--altair-border)" }) } {}
                                        }
                                    }
                                    @if !maxed {
                                        button type="button" data-do=(act(&Msg::Buy(def.id.0.to_owned()))) disabled[coins < cost]
                                            class={
                                                "w-full py-2 pointer-coarse:min-h-11 rounded-(--altair-radius) text-sm font-semibold transition-colors "
                                                (if coins >= cost {
                                                    "bg-(--altair-accent) hover:bg-(--altair-accent-hover) text-(--altair-accent-fg)"
                                                } else {
                                                    "bg-(--altair-surface-active) text-(--altair-text-dim) cursor-not-allowed"
                                                })
                                            } {
                                            (t.count("cost-coins", "{{count}} coin", "{{count}} coins", cost as i64))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                button type="button" data-do=(act(&Msg::Menu)) class=(["mt-auto ", BACK].concat()) { (t.s("back", "Back")) }
            }
        }
    }

    pub(super) fn settings_view(&self) -> Html {
        let t = use_t(C);
        let settings = &self.settings;
        let slider = |label: &str, attributes: (&str, &str, f64), msg: Msg, shown: String| {
            let (min, max, value) = attributes;
            html! {
                div class=(["flex items-center gap-3 ", ROW].concat()) {
                    span class="text-sm text-(--altair-text) w-14 shrink-0" { (label) }
                    input type="range" aria-label=(label) min=(min) max=(max) step="1" value=(value as i64)
                        data-input=(act(&msg)) class="flex-1 h-1.5 accent-(--altair-accent) cursor-pointer" style="touch-action:none";
                    span class="text-xs text-(--altair-text-muted) w-8 text-right font-mono" { (shown) }
                }
            }
        };
        let volume = |label: &str, which: &str| {
            let percent = (settings.volume(which) * 100.0).round();
            slider(
                label,
                ("0", "100", percent),
                Msg::Volume(which.into(), "$value".into()),
                format!("{}%", percent as i64),
            )
        };
        let check = |label: &str, on: bool, msg: Msg| {
            html! {
                label class=(["flex items-center justify-between cursor-pointer ", ROW].concat()) {
                    span class="text-sm text-(--altair-text)" { (label) }
                    input type="checkbox" checked[on] data-change=(act(&msg)) class="w-4 h-4 accent-(--altair-accent)";
                }
            }
        };
        let binds = [
            t.s("move-up", "Move Up"),
            t.s("move-down", "Move Down"),
            t.s("move-left", "Move Left"),
            t.s("move-right", "Move Right"),
            t.s("pause", "Pause"),
        ];
        let heading = "text-sm font-semibold text-(--altair-text) mb-3";
        let zoom = settings.zoom();
        let side = |right: bool, words: &str| {
            let on = settings.joystick_right() == right;
            html! {
                button type="button" data-do=(act(&Msg::Joystick(if right { "right" } else { "left" }.into())))
                    aria-pressed=(if on { "true" } else { "false" })
                    class={
                        "flex-1 py-2 rounded-(--altair-radius) border font-medium transition-colors flex items-center justify-center gap-2 text-sm "
                        (if on {
                            "border-(--altair-accent) bg-(--altair-accent-dim) text-(--altair-accent)"
                        } else {
                            "border-(--altair-border) bg-(--altair-surface) text-(--altair-text-muted) hover:bg-(--altair-surface-hover)"
                        })
                    } {
                    @if right { (words) (icon("ArrowRight", 14, "")) } @else { (icon("ArrowLeft", 14, "")) (words) }
                }
            }
        };
        html! {
            div class="altair-scan flex flex-col flex-1 px-4 pt-4 pb-12 max-w-lg w-full mx-auto" data-key="settings" {
                h2 id="altair-settings-title" tabindex="-1" class="text-2xl font-bold text-(--altair-text) mb-6" {
                    (t.s("settings", "Settings"))
                }
                section class="mb-6" {
                    h3 class="text-sm font-semibold text-(--altair-text) mb-3 flex items-center gap-1.5" {
                        (icon("Volume2", 14, "")) " " (t.s("audio", "Audio"))
                    }
                    div class="flex flex-col gap-3" {
                        (volume(t.s("master", "Master"), "master"))
                        (volume(t.s("music", "Music"), "music"))
                        (volume(t.s("sfx", "SFX"), "sfx"))
                    }
                }
                section class="mb-6" {
                    div class="flex items-center justify-between mb-3" {
                        h3 class="text-sm font-semibold text-(--altair-text)" { (t.s("keybinds", "Keybinds")) }
                        button type="button" data-do=(act(&Msg::ResetBinds))
                            class="text-xs text-(--altair-text-dim) hover:text-(--altair-accent) transition-colors flex items-center gap-1" {
                            (icon("RotateCcw", 12, "")) " " (t.s("reset", "Reset"))
                        }
                    }
                    div class="flex flex-col gap-2" {
                        @for (action, label) in BIND_ACTIONS.into_iter().zip(binds) {
                            @let waiting = self.rebinding.as_deref() == Some(action);
                            div class=(["flex items-center justify-between ", ROW].concat()) {
                                span class="text-sm text-(--altair-text)" { (label) }
                                button type="button" data-do=(act(&Msg::Rebind(action.into())))
                                    class={
                                        "px-3 py-1 rounded text-sm font-mono font-bold transition-colors "
                                        (if waiting {
                                            "bg-(--altair-accent) text-(--altair-accent-fg) animate-pulse"
                                        } else {
                                            "bg-(--altair-surface-hover) text-(--altair-text) hover:bg-(--altair-surface-active)"
                                        })
                                    }
                                    style="font-family:var(--altair-font-mono)" {
                                    @if waiting { (t.s("press-a-key", "Press a key...")) } @else { (key_label(&settings.bind(action))) }
                                }
                            }
                        }
                    }
                }
                section class="mb-6" {
                    h3 class=(heading) { (t.s("gameplay", "Gameplay")) }
                    div class="flex flex-col gap-2" {
                        (check(t.s("screen-shake", "Screen Shake"), settings.screen_shake(), Msg::ScreenShake))
                        (slider(t.s("zoom", "Zoom"), ("4", "20", zoom), Msg::Zoom("$value".into()), (zoom as i64).to_string()))
                        @if self.meta.double_time_unlocked() {
                            (check(t.s("double-time", "Double Time (2× speed)"), settings.double_time(), Msg::DoubleTime))
                        }
                    }
                }
                @if web::coarse() {
                    section class="mb-6" {
                        h3 class=(heading) { (t.s("mobile", "Mobile")) }
                        div class="flex flex-col gap-2" {
                            div class=(ROW) {
                                span class="text-sm text-(--altair-text) block mb-2" { (t.s("joystick-side", "Joystick Side")) }
                                div class="flex gap-2" {
                                    (side(false, t.s("left", "Left")))
                                    (side(true, t.s("right", "Right")))
                                }
                            }
                        }
                    }
                }
                button type="button" data-do=(act(&Msg::CloseSettings)) class=(["mt-auto ", BACK].concat()) {
                    (t.s("back", "Back"))
                }
            }
        }
    }
}
