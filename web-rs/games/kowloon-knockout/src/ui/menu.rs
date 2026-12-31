//! `MainMenu.tsx`, `GraphicsSettings.tsx`, `CharacterSelect.tsx` and `ModelPicker.tsx`.

use kit::{Html, T, act, html, use_t};

use super::{App, Msg, NS, Panel, save};
use crate::engine::{Class, TABLES, classes, fighter_def, model};

const DIFFICULTIES: [(&str, &str, f64); 3] =
    [("easy", "EASY", 0.35), ("medium", "MEDIUM", 0.55), ("hard", "HARD", 0.8)];

fn panel_button(app: &App, panel: Panel, word: &str) -> Html {
    html! {
        button.neon-button.neon-button-controls.kk-util type="button" aria-expanded=(app.panel == Some(panel))
            data-do=(act(&Msg::Panel(panel))) { (word) }
    }
}

/// The street behind the menu, with the duel on it: one canvas, over the CSS gradient that stands there until it is
/// drawn. `canvas`: (drawn, in chunky pixels); None for the cover.
pub fn street(canvas: Option<(bool, bool)>) -> Html {
    html! {
        div.kk-scene aria-hidden="true" {
            @if !canvas.is_some_and(|(drawn, _)| drawn) {
                span.kk-scene__fallback {}
            }
            @if let Some((drawn, pixel)) = canvas {
                canvas.kk-scene__canvas data-canvas data-ready=[drawn.then_some("true")]
                    style=[pixel.then_some("image-rendering:pixelated")] {}
            }
            span.kk-scene__scrim {}
        }
    }
}

pub fn main(app: &App) -> Html {
    let t = use_t(NS);
    html! {
        div.menu-container.kk-menu data-key="menu" {
            (street(Some(app.show.menu_canvas(app))))
            div.kk-menu__scroll {
                div.menu-content {
                    div.title-container {
                        h1.game-title {
                            img.kk-logo src="/images/games/logos/kowloon-knockout.svg"
                                alt=(t.s("game-title", "Kowloon Knockout")) width="1120" height="567" decoding="async"
                                fetchpriority="high";
                        }
                        div.title-tagline { (t.s("menu-tagline", "HONG KONG • 1997")) }
                        span.kk-ticket aria-hidden="true" { "REEL 07 · FRAME 19A" }
                    }
                    div.menu-buttons {
                        button.neon-button.neon-button-fight type="button" data-do=(act(&Msg::Fight)) {
                            (t.s("fight", "FIGHT"))
                        }
                        button.neon-button.neon-button-versus type="button" data-do=(act(&Msg::Versus)) {
                            (t.s("versus", "VERSUS"))
                        }
                        button.neon-button.neon-button-controls type="button" data-do=(act(&Msg::Training)) {
                            (use_t("f-action").s("kk-training", "TRAINING"))
                        }
                        (panel_button(app, Panel::Controls, t.s("how-to-play", "HOW TO PLAY")))
                        (panel_button(app, Panel::Combos, t.s("combos", "COMBOS")))
                        (panel_button(app, Panel::Graphics, t.s("graphics", "GRAPHICS")))
                        // A link, so that it can be followed without the game.
                        a.neon-button.neon-button-controls.kk-util.kk-quit href="/games" {
                            (t.s("quit", "QUIT"))
                        }
                    }
                    @match app.panel {
                        Some(Panel::Controls) => (controls(t)),
                        Some(Panel::Combos) => (combos(t)),
                        Some(Panel::Graphics) => (graphics(app, t)),
                        None => {}
                    }
                }
                div.menu-footer { span { (t.s("press-start", "PRESS START")) } }
            }
        }
    }
}

fn close(t: T) -> Html {
    html! {
        button.neon-button.neon-button-close type="button" data-do=(act(&Msg::ClosePanel)) { (t.s("close", "CLOSE")) }
    }
}

fn controls(t: T) -> Html {
    let moves = [
        ("A", "←", t.s("move-left", "Move Left")),
        ("D", "→", t.s("move-right", "Move Right")),
        ("S", "↓", t.s("block", "Block")),
    ];
    let punches = [
        ("J", t.s("jab", "Jab"), t.s("jab-desc", "(fast, low dmg)")),
        ("K", t.s("cross", "Cross"), t.s("cross-desc", "(med speed/dmg)")),
        ("L", t.s("hook", "Hook"), t.s("hook-desc", "(slow, high dmg)")),
        ("U", t.s("uppercut", "Uppercut"), t.s("uppercut-desc", "(slowest, max dmg)")),
    ];
    let chains = [
        ("J → K", t.s("one-two", "One-Two"), "(+20%)"),
        ("J → K → L", t.s("classic-triple", "Classic Triple"), "(+35%)"),
        ("J → J → U", t.s("body-breaker", "Body Breaker"), "(+30%)"),
        ("K → L → U", t.s("haymaker", "Haymaker"), "(+50%)"),
        ("J → K → L → U", t.s("fury-combo", "Fury Combo"), "(+75%)"),
    ];
    html! {
        div.controls-modal role="region" aria-label=(t.s("controls", "CONTROLS")) data-key="controls" {
            h2.controls-title { (t.s("controls", "CONTROLS")) }
            p.controls-touch-note { (t.s("touch-note", "On a phone or tablet, use the on-screen stick and punch buttons.")) }
            div.controls-grid {
                div.controls-section {
                    h3 { (t.s("movement", "MOVEMENT")) }
                    @for (key, arrow, what) in moves {
                        div.control-row { kbd { (key) } " / " kbd { (arrow) } span { (what) } }
                    }
                }
                div.controls-section {
                    h3 { (t.s("punches", "PUNCHES")) }
                    @for (key, name, about) in punches {
                        div.control-row { kbd { (key) } span { (name) " " small { (about) } } }
                    }
                }
                div.controls-section.combos-section {
                    h3 { (t.s("combos", "COMBOS")) }
                    @for (keys, name, more) in chains {
                        div.control-row { span.combo-keys { (keys) } span { (name) " " small { (more) } } }
                    }
                }
            }
            (close(t))
        }
    }
}

fn combos(t: T) -> Html {
    use crate::engine::Punch;
    let key = |punch: &Punch| match punch {
        Punch::Jab => "J",
        Punch::Cross => "K",
        Punch::Hook => "L",
        Punch::Uppercut => "U",
    };
    html! {
        div.controls-modal role="region" aria-label=(t.s("combos", "COMBOS")) data-key="combos" {
            h2.controls-title { (t.s("combos", "COMBOS")) }
            div.controls-grid {
                div.controls-section.combos-section {
                    @for combo in TABLES.combos.iter() {
                        div.control-row {
                            span.combo-keys { (combo.sequence.iter().map(key).collect::<Vec<_>>().join(" → ")) }
                            span {
                                (combo.display_name.replace(['★', '!'], "").trim()) " "
                                small { "(+" (kit::js::round((combo.bonus_damage_multiplier - 1.0) * 100.0)) "%)" }
                            }
                        }
                    }
                }
            }
            (close(t))
        }
    }
}

fn choices(app_choice: &str, list: &[(&str, &'static str, &'static str)], msg: fn(usize) -> Msg, t: T) -> Html {
    html! {
        @for (i, (value, key, english)) in list.iter().enumerate() {
            button class={ "neon-button neon-button-controls" (if app_choice == *value { " is-active" } else { "" }) }
                type="button" aria-pressed=(app_choice == *value) data-do=(act(&msg(i))) { (t.s(key, english)) }
        }
    }
}

fn graphics(app: &App, t: T) -> Html {
    let fighters = t.s("menu-fighters", "Menu fighters");
    html! {
        div.kk-graphics-panel role="region" aria-label=(t.s("graphics", "GRAPHICS")) data-key="graphics" {
            h2.controls-title { (t.s("graphics", "GRAPHICS")) }
            div.kk-graphics-presets { (choices(&app.graphics.preference, &save::PRESETS, Msg::Quality, t)) }
            h3.kk-graphics-subtitle { (fighters) }
            div.kk-graphics-presets role="group" aria-label=(fighters) {
                (choices(&app.graphics.menu_fighters, &save::MENU_FIGHTERS, Msg::MenuFighters, t))
            }
            p.kk-graphics-hint {
                (t.s("menu-fighters-hint", "The two fighters sparring behind the menu. Smooth is sharp and anti-aliased, Pixel matches the street, Off saves battery."))
            }
            // The frames a second of the last match come from the arena, which is not drawn here yet.
            div.kk-graphics-fps { (t.s("recent-fps", "Recent FPS")) ": —" }
            p.kk-graphics-hint {
                (t.s("graphics-hint", "Auto adapts quality to keep the frame rate smooth. Pick a level to lock it."))
            }
            (close(t))
        }
    }
}

pub fn chip(on: bool, disabled: bool, msg: &Msg, word: &str) -> Html {
    html! {
        button class={ "option-chip" (if on { " option-chip-active" } else { "" }) } type="button"
            disabled[disabled] aria-pressed=(on) data-do=(act(msg)) { (word) }
    }
}

pub fn row(label: &str, chips: Html) -> Html {
    html! {
        div.option-row role="group" aria-label=(label) {
            span.option-label aria-hidden="true" { (label) }
            div.option-chips { (chips) }
        }
    }
}

/// Ten cells: the value rounds to the nearest tenth.
fn stat(label: &str, value: f64, max: f64, color: &str) -> Html {
    let percent = kit::js::round((value / max * 100.0).min(100.0) / 10.0) * 10;
    html! {
        div.stat-bar {
            span.stat-label { (label) }
            div.stat-track role="img" aria-label={ (label) " " (percent / 10) " / 10" } {
                div.stat-fill style={ "background-color:" (color) ";box-shadow:0 0 6px " (color) "60;clip-path:inset(0 " (100 - percent) "% 0 0)" } {}
            }
        }
    }
}

/// The initials a roster slot shows.
fn initials(name: &str) -> String {
    name.split(' ').filter_map(|word| word.chars().next()).collect()
}

pub fn model_picker(app: &App) -> Html {
    let t = use_t(NS);
    let label = t.s("model", "MODEL");
    let current = model(if app.roster.has(app.model) { app.model } else { crate::engine::DEFAULT_MODEL });
    let mut groups: Vec<&str> = Vec::new();
    for def in TABLES.models.iter().filter(|def| app.roster.has(&def.id)) {
        if !groups.contains(&def.group.0) {
            groups.push(def.group.0);
        }
    }
    html! {
        div.kk-model-picker {
            button.kk-model-toggle type="button" aria-expanded=(app.models_open) aria-controls="kk-models"
                data-do=(act(&Msg::Models)) {
                span.kk-model-toggle__label { (label) }
                span.kk-model-toggle__value { (current.label) }
                span.kk-model-toggle__caret aria-hidden="true" { (if app.models_open { "▲" } else { "▼" }) }
            }
            @if app.models_open {
                div.kk-model-list id="kk-models" role="group" aria-label=(label) {
                    @for group in groups {
                        div.kk-model-group data-key=(group) {
                            h3 { (if group == "Kowloon" { t.s("model-group-kowloon", "Kowloon") } else { group }) }
                            div.kk-model-grid {
                                @for def in TABLES.models.iter().filter(|def| def.group.0 == group && app.roster.has(&def.id)) {
                                    button.kk-model-card type="button" data-key=(def.id) aria-pressed=(def.id.0 == app.model)
                                        data-do=(act(&Msg::Model(def.id.0.to_owned()))) { (def.label) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn roster_slot(app: &App, class: Class) -> Html {
    let def = fighter_def(class);
    let on = app.class() == class;
    html! {
        li {
            button class={ "roster-slot" (if on { " roster-slot-selected" } else { "" }) } type="button"
                style={ "--seat:" (def.color) } aria-pressed=(on) aria-label=(def.name)
                data-do=(act(&Msg::Class(class))) {
                span.roster-slot-code aria-hidden="true" { (initials(&def.name)) }
            }
        }
    }
}

pub fn select(app: &App) -> Html {
    let t = use_t(NS);
    let def = fighter_def(app.class());
    let stats = def.stats;
    let next = if app.multiplayer { t.s("next", "NEXT") } else { t.s("fight-bang", "FIGHT!") };
    html! {
        div.kk-screen.kk-select data-key="select" {
            div.kk-head { h1.kk-title { (t.s("choose-fighter", "CHOOSE YOUR FIGHTER")) } }
            section.kk-panel.kk-select__stage style={ "--c:" (def.color) ";--seat:" (def.color) }
                aria-label=(t.s("fighter-detail", "Selected fighter")) {
                div.kk-stage__preview {
                    div.kk-model-preview data-key="preview" style="width:100%;height:100%" {
                        canvas data-canvas aria-hidden="true" style="width:100%;height:100%;display:block" {}
                    }
                }
                div.kk-stage__info {
                    div.kk-stage__nav {
                        button.carousel-arrow type="button" aria-label=(t.s("previous-fighter", "Previous fighter"))
                            data-do=(act(&Msg::Step(-1))) { "◀" }
                        h2.fighter-name data-key=(def.name) aria-live="polite"
                            style={ "color:" (def.accent) ";text-shadow:0 0 4px " (def.color) ", 0 0 14px " (def.color) } {
                            (def.name)
                        }
                        button.carousel-arrow type="button" aria-label=(t.s("next-fighter", "Next fighter"))
                            data-do=(act(&Msg::Step(1))) { "▶" }
                    }
                    p.fighter-desc { (def.description) }
                    div.stat-bars {
                        (stat(t.s("stat-health", "HEALTH"), stats.max_health, 130.0, &def.color))
                        (stat(t.s("stat-power", "POWER"), stats.power * 100.0 / 1.8, 100.0, &def.color))
                        (stat(t.s("stat-speed", "SPEED"), stats.move_speed * 100.0 / 2.5, 100.0, &def.color))
                        (stat(t.s("stat-defense", "DEFENSE"), stats.defense * 100.0 / 1.4, 100.0, &def.color))
                    }
                }
            }
            ul.roster-strip aria-label=(t.s("roster", "Fighter roster")) {
                @for class in classes() { (roster_slot(app, class)) }
            }
            (model_picker(app))
            @if !app.multiplayer {
                section.kk-panel.kk-panel--cyan.match-options aria-label=(t.s("match-options", "Match options")) {
                    (row(t.s("fighters", "FIGHTERS"), html! {
                        @for n in 2..=4u8 { (chip(app.count == n, false, &Msg::Count(n), ["2", "3", "4"][usize::from(n - 2)])) }
                    }))
                    (row(t.s("mode", "MODE"), html! {
                        (chip(app.mode == crate::engine::world::Mode::Ffa, false, &Msg::Teams(false), t.s("ffa", "FREE-FOR-ALL")))
                        (chip(app.mode == crate::engine::world::Mode::Teams, !app.count.is_multiple_of(2), &Msg::Teams(true), t.s("teams", "TEAMS")))
                    }))
                    (row(t.s("cpu", "CPU"), html! {
                        @for (key, english, value) in DIFFICULTIES {
                            (chip((app.difficulty - value).abs() < 0.01, false, &Msg::Difficulty(value), t.s(key, english)))
                        }
                    }))
                }
            }
            div.kk-actions {
                button.neon-button.neon-button-back type="button" data-do=(act(&Msg::Back)) { (t.s("back", "BACK")) }
                button.neon-button.neon-button-fight.fight-button-large type="button" data-do=(act(&Msg::Next)) { (next) }
            }
        }
    }
}
