//! `BestiaryScreen.tsx`, `CodexPanel.tsx` and `data/codex.ts`: the codex is a view over the bestiary.

use kit::{Html, act, html, number, use_t};
use serde::{Deserialize, Serialize};

use super::icons::{icon, tinted};
use super::store::{Obj, Sighting, sighting};
use super::{Altair, C, Msg};
use crate::engine::data::{BOSSES, BossDef, CODEX, ENEMIES, EnemyDef};
use crate::render::sprite_icon;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tab {
    Enemies,
    Bosses,
}

const TIERS: [(u8, &str, &str); 6] = [
    (1, "Fodder", "var(--altair-text-muted)"),
    (2, "Threats", "var(--altair-info)"),
    (3, "Elites", "var(--altair-success)"),
    (4, "Dangerous", "var(--altair-rare)"),
    (5, "Nightmare", "var(--altair-warning)"),
    (6, "Cataclysm", "var(--altair-danger)"),
];

fn enemy_sheet(id: &str) -> String {
    format!("/sprites/altair/enemies/{}.png", id.replace('_', "-"))
}

fn boss_sheet(id: &str) -> String {
    let name = if id == "elder_lich_malachar" { "elder-lich".to_owned() } else { id.replace('_', "-") };
    format!("/sprites/altair/bosses/{name}.png")
}

/// The sheet's first picture; its shape alone for what has not been met.
fn preview(sheet: &str, size: u32, known: bool) -> Html {
    html! {
        span class="block" style=[(!known).then_some("filter:brightness(0) invert(0.1) sepia(1) hue-rotate(190deg) saturate(2)")] {
            (sprite_icon(sheet, 0, size, "block"))
        }
    }
}

fn card_class(chosen: bool, known: bool, shape: &str) -> String {
    let edge = if chosen {
        "border-(--altair-accent) bg-(--altair-accent)/10"
    } else if known {
        "border-(--altair-border) bg-(--altair-surface) hover:border-(--altair-border-bright)"
    } else {
        "border-(--altair-border)/30 bg-(--altair-surface)/50 opacity-60 hover:opacity-80"
    };
    [shape, " rounded-(--altair-radius) border transition ", edge].concat()
}

const DETAIL: &str = "p-3 rounded-(--altair-radius) bg-(--altair-surface) border border-(--altair-border)/50 space-y-2";
const UNKNOWN: &str = "p-3 rounded-(--altair-radius) bg-(--altair-surface) border border-(--altair-border)/50 text-center text-(--altair-text-dim) text-xs";

fn spawns(seconds: f64) -> String {
    let s = seconds as i64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The three counts of a creature that has been met.
fn counts(seen: Sighting, killed_key: &str, killed: &'static str) -> Html {
    let t = use_t(C);
    let line = |name: &str, color: &str, words: std::borrow::Cow<'static, str>| {
        html! {
            div class=(["flex items-center gap-1 ", color].concat()) {
                (icon(name, 12, ""))
                span { (words) }
            }
        }
    };
    let felled = number(seen.killed);
    html! {
        div class="flex gap-4 text-xs" {
            (line("Eye", "text-(--altair-text-muted)", t.count("stat-encountered", "{{count}} encountered", "{{count}} encountered", seen.encountered as i64)))
            (line("Sword", "text-(--altair-success)", t.with(killed_key, killed, &[("count", &felled)])))
            (line("Skull", "text-(--altair-danger)", t.count("stat-deaths", "{{count}} death", "{{count}} deaths", seen.killed_by as i64)))
        }
    }
}

fn number_line(key: &str, english: &'static str, value: f64) -> Html {
    let t = use_t(C);
    html! { span { (t.with(key, english, &[("value", &kit::js::short(value))])) } }
}

fn enemy_card(enemy: &EnemyDef, seen: Sighting, chosen: bool) -> Html {
    let t = use_t(C);
    let known = seen.encountered > 0.0;
    let next = (!chosen).then(|| enemy.id.0.to_owned());
    html! {
        button type="button" data-key=(enemy.id) data-do=(act(&Msg::Creature(next)))
            aria-expanded=(if chosen { "true" } else { "false" })
            class=(card_class(chosen, known, "flex flex-col items-center gap-1 p-2")) {
            (preview(&enemy_sheet(&enemy.id), 40, known))
            span class="text-xs font-semibold text-(--altair-text) truncate w-full text-center" {
                @if known { (enemy.name) } @else { "???" }
            }
            @if known && seen.killed > 0.0 {
                span class="text-xs text-(--altair-text-dim)" {
                    (t.count("kills-count", "{{count}} kill", "{{count}} kills", seen.killed as i64))
                }
            }
        }
    }
}

fn enemy_detail(enemy: &EnemyDef, seen: Sighting, color: &str) -> Html {
    let t = use_t(C);
    if seen.encountered <= 0.0 {
        return html! {
            div class=(["mt-2 ", UNKNOWN].concat()) {
                (t.s("enemy-undiscovered", "Undiscovered — encounter this enemy to learn more."))
            }
        };
    }
    html! {
        div class=(["mt-2 ", DETAIL].concat()) {
            div class="flex items-center gap-2" {
                span class="text-sm font-bold text-(--altair-text)" { (enemy.name) }
                span class="text-xs px-1.5 py-0.5 rounded-full font-semibold border border-current" style=(["color:", color].concat()) {
                    (t.with("tier-badge", "Tier {{tier}}", &[("tier", &enemy.tier)]))
                }
            }
            p class="text-xs text-(--altair-text-muted) leading-relaxed" { (enemy.description) }
            (counts(seen, "stat-killed", "{{count}} killed"))
            div class="flex gap-3 text-xs text-(--altair-text-dim)" {
                (number_line("stat-hp", "HP: {{value}}", enemy.base_hp))
                (number_line("stat-dmg", "DMG: {{value}}", enemy.base_damage))
                (number_line("stat-speed", "Speed: {{value}}", enemy.base_speed))
                (number_line("stat-xp", "XP: {{value}}", enemy.xp_drop))
            }
        }
    }
}

fn boss_detail(boss: &BossDef, seen: Sighting) -> Html {
    let t = use_t(C);
    if seen.encountered <= 0.0 {
        return html! {
            div class=(UNKNOWN) {
                (t.s("boss-undiscovered", "Undiscovered — survive long enough to encounter this boss."))
            }
        };
    }
    let time = spawns(boss.spawn_time);
    html! {
        div class=(DETAIL) {
            div class="flex items-center gap-2" {
                (icon("Crown", 14, "text-(--altair-warning)"))
                span class="text-sm font-bold text-(--altair-text)" { (boss.name) }
                span class="text-xs text-(--altair-text-dim)" { (t.with("boss-spawns-at", "Spawns at {{time}}", &[("time", &time)])) }
            }
            p class="text-xs text-(--altair-text-muted) leading-relaxed" { (boss.description) }
            (counts(seen, "stat-boss-defeated", "{{count}} defeated"))
            div class="flex gap-3 text-xs text-(--altair-text-dim)" {
                (number_line("stat-hp", "HP: {{value}}", boss.base_hp))
                (number_line("stat-speed", "Speed: {{value}}", boss.base_speed))
                (number_line("stat-armor", "Armor: {{value}}", boss.armor))
                (number_line("stat-phases", "Phases: {{value}}", boss.phases.len() as f64))
            }
        }
    }
}

fn met(all: &Obj, id: &str) -> bool {
    sighting(all, id).encountered > 0.0
}

impl Altair {
    /// Entries of the codex that are open, and all of them.
    pub(super) fn codex_progress(&self) -> (usize, usize) {
        let all = self.meta.bestiary();
        (CODEX.iter().filter(|entry| met(&all, &entry.id)).count(), CODEX.len())
    }

    pub(super) fn bestiary_view(&self) -> Html {
        let t = use_t(C);
        let all = self.meta.bestiary();
        let enemies = ENEMIES.iter().filter(|e| met(&all, &e.id)).count();
        let bosses = BOSSES.iter().filter(|b| met(&all, &b.id)).count();
        let total = ENEMIES.len() + BOSSES.len();
        let discovered = t
            .count(
                "creatures-discovered",
                "{{discovered}}/{{total}} creature discovered",
                "{{discovered}}/{{total}} creatures discovered",
                total as i64,
            )
            .replace("{{discovered}}", &(enemies + bosses).to_string())
            .replace("{{total}}", &total.to_string());
        let tab = |tab: Tab, name: &str, found: usize, of: usize| {
            let on = tab == self.bestiary_tab;
            html! {
                button type="button" data-do=(act(&Msg::Tab(tab))) aria-pressed=(if on { "true" } else { "false" })
                    class={
                        "flex-1 py-2 px-3 rounded-(--altair-radius) text-xs font-semibold transition-colors "
                        (if on {
                            "bg-(--altair-accent) text-(--altair-accent-fg)"
                        } else {
                            "bg-(--altair-surface) text-(--altair-text-muted) hover:bg-(--altair-surface-hover) border border-(--altair-border)"
                        })
                    } {
                    span class="block font-bold" { (name) }
                    span class="block text-xs opacity-80 mt-0.5" {
                        (t.with("tab-discovered-count", "{{discovered}}/{{total}} discovered", &[("discovered", &found), ("total", &of)]))
                    }
                }
            }
        };
        html! {
            div class="altair-scan flex flex-col items-center flex-1 px-4 pt-4 pb-12" data-key="bestiary" {
                div class="w-full max-w-2xl flex flex-col gap-4" {
                    div class="text-center" {
                        h1 class="text-3xl font-black tracking-wider text-(--altair-accent) mb-1" style="font-family:var(--altair-font-display)" {
                            (icon("Book", 28, "inline-block mr-2 -mt-1"))
                            (t.s("bestiary-title", "BESTIARY"))
                        }
                        p class="text-(--altair-text-muted) text-xs" { (discovered) }
                    }
                    @if self.codex_open {
                        (self.codex_view())
                    } @else {
                        button type="button" data-do=(act(&Msg::Codex(true)))
                            class="py-2 rounded-(--altair-radius) text-sm font-semibold text-(--altair-text) bg-(--altair-surface) border border-(--altair-border) hover:bg-(--altair-surface-hover)" {
                            (use_t("f-worlds").s("codex-open", "Codex"))
                            (self.codex_badge())
                        }
                        div class="flex gap-1.5" {
                            (tab(Tab::Enemies, t.s("tab-enemies", "Enemies"), enemies, ENEMIES.len()))
                            (tab(Tab::Bosses, t.s("tab-bosses", "Bosses"), bosses, BOSSES.len()))
                        }
                        div class="flex-1" {
                            @match self.bestiary_tab {
                                Tab::Enemies => (self.enemy_grid(&all)),
                                Tab::Bosses => (self.boss_grid(&all)),
                            }
                        }
                    }
                    button type="button" data-do=(act(&Msg::CloseBestiary))
                        class="mt-4 py-3 rounded-(--altair-radius-lg) font-semibold text-(--altair-text) bg-(--altair-surface) border border-(--altair-border) hover:bg-(--altair-surface-hover) transition-colors" {
                        (t.s("back", "Back"))
                    }
                }
            }
        }
    }

    fn enemy_grid(&self, all: &Obj) -> Html {
        let t = use_t(C);
        let chosen = self.creature.as_deref();
        html! {
            div class="space-y-4" data-key="enemies" {
                @for (tier, name, color) in TIERS {
                    @if ENEMIES.iter().any(|e| e.tier == tier) {
                        div {
                            div class="flex items-center gap-2 mb-2" {
                                (tinted("Skull", 14, "", Some(&["color:", color].concat())))
                                h3 class="text-sm font-bold" style=(["color:", color].concat()) {
                                    (t.with("tier-heading", "Tier {{tier}} — {{name}}", &[("tier", &tier), ("name", &name)]))
                                }
                                div class="flex-1 h-px bg-(--altair-border)" {}
                            }
                            div class="grid grid-cols-4 sm:grid-cols-6 gap-2" {
                                @for enemy in ENEMIES.iter().filter(|e| e.tier == tier) {
                                    (enemy_card(enemy, sighting(all, &enemy.id), chosen == Some(enemy.id.0)))
                                }
                            }
                            @if let Some(enemy) = ENEMIES.iter().find(|e| e.tier == tier && chosen == Some(e.id.0)) {
                                (enemy_detail(enemy, sighting(all, &enemy.id), color))
                            }
                        }
                    }
                }
            }
        }
    }

    fn boss_grid(&self, all: &Obj) -> Html {
        let t = use_t(C);
        let chosen = self.creature.as_deref();
        html! {
            div class="space-y-3" data-key="bosses" {
                div class="grid grid-cols-2 sm:grid-cols-4 gap-3" {
                    @for boss in &BOSSES {
                        @let seen = sighting(all, &boss.id);
                        @let known = seen.encountered > 0.0;
                        @let on = chosen == Some(boss.id.0);
                        button type="button" data-key=(boss.id)
                            data-do=(act(&Msg::Creature((!on).then(|| boss.id.0.to_owned()))))
                            aria-expanded=(if on { "true" } else { "false" })
                            class=(card_class(on, known, "flex flex-col items-center gap-1.5 p-3")) {
                            (preview(&boss_sheet(&boss.id), 56, known))
                            span class="text-xs font-bold text-(--altair-text) truncate w-full text-center" {
                                @if known { (boss.name) } @else { "???" }
                            }
                            span class="text-xs text-(--altair-text-dim)" {
                                @if known { (spawns(boss.spawn_time)) } @else { "??:??" }
                            }
                            @if known && seen.killed > 0.0 {
                                span class="text-xs text-(--altair-success)" {
                                    (t.count("defeated-count", "{{count}} defeated", "{{count}} defeated", seen.killed as i64))
                                }
                            }
                        }
                    }
                }
                @if let Some(boss) = BOSSES.iter().find(|b| chosen == Some(b.id.0)) {
                    (boss_detail(boss, sighting(all, &boss.id)))
                }
            }
        }
    }

    /// Lore entries, unlocked by meeting each creature, with cards to share.
    fn codex_view(&self) -> Html {
        let t = use_t("f-worlds");
        let all = self.meta.bestiary();
        let (found, total) = self.codex_progress();
        let pct = (found * 100 + total / 2).checked_div(total).unwrap_or(0);
        let progress = t
            .count(
                "codex-progress",
                "{{found}}/{{total}} entry - {{pct}}% complete",
                "{{found}}/{{total}} entries - {{pct}}% complete",
                total as i64,
            )
            .replace("{{found}}", &found.to_string())
            .replace("{{total}}", &total.to_string())
            .replace("{{pct}}", &pct.to_string());
        html! {
            div class="flex flex-col gap-3" data-key="codex" {
                div class="text-center" {
                    h2 class="text-xl font-black tracking-wider text-(--altair-accent)" { (t.s("codex-title", "CODEX")) }
                    p class="text-xs text-(--altair-text-muted)" { (progress) }
                }
                ul class="flex flex-col gap-2" {
                    @for entry in &CODEX {
                        @let open = met(&all, &entry.id);
                        li class="rounded-(--altair-radius) border border-(--altair-border) bg-(--altair-surface) p-3" {
                            div class="flex items-center justify-between gap-2" {
                                span class="font-semibold text-(--altair-text)" {
                                    @if open { (entry.name) } @else { (t.s("codex-locked-name", "Unknown")) }
                                }
                                @if open {
                                    button type="button" class="flex items-center gap-1 text-xs text-(--altair-accent) min-h-11"
                                        data-do=(act(&Msg::Share(entry.id.0.to_owned()))) {
                                        (icon("Share2", 14, ""))
                                        (t.s("codex-share", "Share card"))
                                    }
                                } @else {
                                    (icon("Lock", 14, "text-(--altair-text-dim)"))
                                }
                            }
                            p class="mt-1 text-sm italic text-(--altair-text-muted)" {
                                @if open { (entry.lore) } @else { (t.s("codex-locked", "Meet this creature in a run to unlock its entry.")) }
                            }
                        }
                    }
                }
                button type="button" data-do=(act(&Msg::Codex(false)))
                    class="py-2 rounded-(--altair-radius) text-sm font-semibold text-(--altair-text) bg-(--altair-surface) border border-(--altair-border)" {
                    (t.s("codex-back", "Back to bestiary"))
                }
            }
        }
    }
}
