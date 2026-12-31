//! The menu and what opens from it, and the end of a run (`ui/VoidBreakerUI.tsx`, `BossRush.tsx`).

use kit::js::short;
use kit::{Html, act, html, number, use_t};

use super::{Breaker, Moment, Msg, NS, Panel, Share};
use crate::engine::data::{self, CHARACTERS, MODIFIERS, NODES, WEAPONS};
use crate::engine::meta::{Meta, combine, cost};

/// What every button of the site's begins with (`components/ui/button.tsx`), and its plain variant's colours.
const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3";
const PLAIN: &str = "bg-site-surface hover:bg-site-bg-subtle";
const BACK: &str =
    "flex items-center gap-1.5 text-zinc-500 hover:text-[#d4af37] text-sm transition-colors pointer-coarse:min-h-11";
const PAGE: &str = "app-safe-pad absolute inset-0 z-40 pointer-events-auto overflow-y-auto bg-[#0d0d14]";
const FADE: &str = "animation:vb-fade-in 0.25s ease-out both";
const DONE: &str = "w-full bg-[#1a1a24] hover:bg-[#252530] text-[#d4af37] border-[#c9a227]/40";

/// `BUTTON` with a look of its own, merged as `cn` merges them on the React page: a class of the look takes the place
/// of the button's of the same kind.
fn classes(look: &str) -> String {
    let has = |any: &[&str]| look.split_whitespace().any(|word| any.contains(&word));
    let size = has(&["text-xs", "text-base", "text-lg"]);
    let weight = has(&["font-bold", "font-black", "font-semibold"]);
    let sides = has(&["px-3", "px-8"]);
    let display = has(&["flex"]);
    let kept = BUTTON.split_whitespace().filter(|&word| {
        !(size && word == "text-sm"
            || weight && word == "font-medium"
            || sides && word == "px-4"
            || display && word == "inline-flex")
    });
    kept.chain(look.split_whitespace()).collect::<Vec<_>>().join(" ")
}

/// A drawing from the React page's own set (`data/icons.json`).
fn icon(name: &str, class: &str) -> Html {
    // The table's markup, with a class of this crate's.
    Html::from_already_escaped(data::ICONS.get(name).map_or_else(String::new, |svg| svg.replace("@class@", class)))
}

fn button(msg: &Msg, look: &str, inside: Html) -> Html {
    html! { button type="button" data-do=(act(msg)) class=(classes(look)) { (inside) } }
}

fn back() -> Html {
    html! {
        button type="button" data-do=(act(&Msg::Close)) class=(BACK) {
            (icon("arrow-left", "w-4 h-4")) " " (use_t(NS).s("back", "Back"))
        }
    }
}

/// A day, as the page's language writes it.
fn day(ms: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    return super::art::day(ms);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = ms;
        String::new()
    }
}

/// How long ago, for the two saves of a conflict: neither format says when it was written.
fn unknown_time() -> &'static str {
    use_t("shared").s("save-conflict-unknown", "unknown")
}

/// `summarizeVoidBreakerSave`: the headline, and the figures.
fn summary(save: &Meta) -> (String, Vec<(&'static str, String)>) {
    let t = use_t(NS);
    // Not in the game's catalog: English in React too.
    let headline = t.of("save-summary-cores", "{{cores}} cores banked").replace("{{cores}}", &number(save.earned()));
    let lines = vec![
        (t.of("save-summary-unspent", "Cores unspent"), number(save.cores.floor().max(0.0))),
        (t.of("save-summary-upgrades", "Forge upgrades"), number(save.total_levels())),
        (t.of("save-summary-characters", "Characters"), number(save.unlocked.len() as f64)),
        (t.of("save-summary-weapons", "Weapons"), number(save.unlocked_weapons.len() as f64)),
    ];
    (headline, lines)
}

impl Breaker {
    /// The two saves, neither of which contains the other. It cannot be dismissed.
    pub(super) fn conflict(&self, local: &Meta, cloud: &Meta) -> Html {
        let t = use_t("shared");
        let text = t.with(
            "save-conflict-text-named",
            "This device and your account each hold a different {{game}} save, and neither one contains the other — you played in both places. Pick the one to keep. The other is replaced and cannot be recovered.",
            &[("game", &"Void Breaker")],
        );
        let sides = [
            (
                false,
                t.s("save-conflict-cloud", "On your account"),
                t.s("save-conflict-cloud-note", "Follows you to every device."),
                summary(cloud),
            ),
            (
                true,
                t.s("save-conflict-local", "On this device"),
                t.s("save-conflict-local-note", "Played here, signed out or offline."),
                summary(local),
            ),
        ];
        html! {
            div class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 pointer-events-auto" data-key="conflict" {
                div role="dialog" aria-modal="true" aria-label=(t.s("save-conflict-title", "You have two saves"))
                    class="vb-conflict flex w-[calc(100dvw-1.5rem)] max-w-2xl flex-col overflow-hidden rounded-2xl border border-[#3a3b42] bg-[#27282c] text-[#e8e8ec]" style="max-height:calc(100dvh - 1.5rem)" {
                    div class="shrink-0 p-4 pb-3 sm:p-6 sm:pb-4" {
                        h2 class="text-base font-semibold sm:text-xl" { (t.s("save-conflict-title", "You have two saves")) }
                        p class="mt-2 text-xs leading-relaxed sm:text-sm text-[#9a9ba4]" { (text) }
                    }
                    div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4 sm:px-6 sm:pb-6" {
                        div class="grid grid-cols-2 gap-3" {
                            @for (keep_local, title, note, (headline, lines)) in &sides {
                                div class="flex flex-col gap-2 p-3 sm:gap-3 sm:p-4 rounded-xl bg-[#202124] border border-[#3a3b42]" {
                                    span class="text-sm font-semibold" { (title) }
                                    p class="text-xl font-semibold tabular-nums break-words sm:text-2xl" { bdi { (headline) } }
                                    dl class="flex flex-col gap-1 text-xs sm:text-sm" {
                                        @for (label, value) in lines {
                                            div class="flex items-baseline justify-between gap-2" {
                                                dt class="min-w-0 text-[#9a9ba4]" { (label) }
                                                dd class="shrink-0 font-medium tabular-nums" { bdi { (value) } }
                                            }
                                        }
                                        div class="flex items-baseline justify-between gap-2" {
                                            dt class="min-w-0 text-[#9a9ba4]" { (t.s("save-conflict-saved", "Last saved")) }
                                            dd class="shrink-0 font-medium tabular-nums" { bdi { (unknown_time()) } }
                                        }
                                    }
                                    p class="text-xs text-[#6a6b74]" { (note) }
                                    button type="button" data-do=(act(&Msg::Keep(*keep_local))) class="mt-auto w-full px-3 py-2 text-sm font-semibold rounded-lg bg-[#6ea8d9] text-[#06121c] pointer-coarse:min-h-11" {
                                        (t.s("save-conflict-keep", "Keep this one"))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn panel_view(&self, panel: Panel) -> Html {
        match panel {
            Panel::Settings => self.settings(),
            Panel::Forge => self.forge_view(),
            Panel::Help => help(),
            Panel::Lore => lore(),
        }
    }

    fn settings(&self) -> Html {
        let t = use_t(NS);
        let p = &self.prefs;
        let slider = |id: &str, name: &str, value: u32, msg: Msg| {
            html! {
                div {
                    div class="flex justify-between items-center mb-2" {
                        label for=(id) class="text-sm text-zinc-400" { (name) }
                        span class="text-xs text-[#d4af37] font-mono tabular-nums" { (value) "%" }
                    }
                    input id=(id) type="range" min="0" max="100" step="5" value=(value) data-input=(act(&msg)) class="vb-range w-full";
                }
            }
        };
        let choice = |msg: Msg, on: bool, lit: &str, name: &str| {
            html! {
                button type="button" data-do=(act(&msg)) aria-pressed=(if on { "true" } else { "false" })
                    class=(classes(&["flex-1 ", if on { lit } else { "bg-[#1a1a24] text-zinc-400 border-[#2a2a3a]" }].concat())) { (name) }
            }
        };
        const CYAN: &str = "bg-[#00f5ff]/15 text-[#00f5ff] border-[#00f5ff]/50";
        html! {
            div class=(PAGE) data-key="settings" {
                div class="vb-anim max-w-sm mx-auto px-6 py-10 space-y-6" style=(FADE) {
                    (back())
                    h2 class="text-xl font-bold text-[#d4af37] flex items-center gap-2" {
                        (icon("settings", "w-5 h-5")) " " (t.s("settings", "Settings"))
                    }
                    div class="space-y-4" {
                        (slider("vb-music", t.s("music-volume", "Music Volume"), p.music, Msg::MusicVolume("$value".into())))
                        (slider("vb-sfx", t.s("sfx-volume", "Sound Effects"), p.sfx, Msg::SfxVolume("$value".into())))
                        div {
                            p class="text-sm text-zinc-400" { (t.s("renderer", "Renderer")) }
                            div class="flex gap-2 mt-2" {
                                (choice(Msg::Renderer(true), p.three, CYAN, t.s("renderer-3d", "3D")))
                                (choice(Msg::Renderer(false), !p.three, "bg-[#d4af37]/15 text-[#d4af37] border-[#c9a227]/50", t.s("renderer-2d", "2D")))
                            }
                            p class="text-[10px] text-zinc-600 font-mono mt-1.5" { (t.s("renderer-note", "Switching reloads the page.")) }
                        }
                        div {
                            p class="text-sm text-zinc-400" { (t.s("reduced-effects", "Reduced Effects")) }
                            div class="flex gap-2 mt-2" {
                                (choice(Msg::ReducedFx(false), !p.reduced, CYAN, t.s("fx-full", "Full")))
                                (choice(Msg::ReducedFx(true), p.reduced, "bg-[#00ff88]/15 text-[#00ff88] border-[#00ff88]/50", t.s("fx-reduced", "Reduced")))
                            }
                            p class="text-[10px] text-zinc-600 font-mono mt-1.5" {
                                (t.s("reduced-effects-note", "Less shake, flashing, and chromatic aberration."))
                            }
                        }
                    }
                    (button(&Msg::Close, DONE, html! { (t.s("done", "Done")) }))
                }
            }
        }
    }

    fn forge_view(&self) -> Html {
        let t = use_t(NS);
        let meta = &self.forge.meta;
        html! {
            div class=(PAGE) data-key="forge" {
                div class="vb-anim max-w-md mx-auto px-6 py-10 space-y-6" style=(FADE) {
                    (back())
                    div class="flex items-center justify-between" {
                        h2 class="text-xl font-bold text-[#d4af37] flex items-center gap-2" {
                            (icon("hexagon", "w-5 h-5")) " " (t.s("void-forge", "Void Forge"))
                        }
                        div class="vb-cores text-[#d4af37] font-mono font-bold text-sm" { "◈ " (number(meta.cores)) }
                    }
                    p class="text-[11px] text-zinc-500 -mt-2" {
                        (t.s("forge-blurb", "Spend Void Cores on permanent upgrades. Cores are earned every run."))
                    }
                    div class="space-y-2" {
                        @for n in &NODES {
                            @let level = meta.level(n.id);
                            @let maxed = level >= n.max_level;
                            @let affordable = meta.can_buy(n.id);
                            div class="bg-[#1a1a24] border border-[#2a2a3a] rounded-lg p-3 flex items-center gap-3" {
                                div class="text-2xl w-7 text-center shrink-0" style={ "color:" (n.color) } { (n.icon) }
                                div class="flex-1 min-w-0" {
                                    div class="flex items-center gap-2" {
                                        span class="font-bold font-mono text-sm" style={ "color:" (n.color) } { (n.name) }
                                        span class="text-[9px] font-mono text-zinc-500" {
                                            (t.with("forge-lvl", "LV {{lvl}}/{{max}}", &[("lvl", &level), ("max", &n.max_level)]))
                                        }
                                    }
                                    div class="text-[11px] text-zinc-400 leading-snug" { (n.description) }
                                    div class="flex gap-1 mt-1" {
                                        @for i in 0..n.max_level {
                                            div class="h-1 flex-1 rounded-full" style={ "background:" (if i < level { n.color.0 } else { "#2a2a3a" }) } {}
                                        }
                                    }
                                }
                                button type="button" data-do=(act(&Msg::Buy(n.id))) disabled[maxed || !affordable]
                                    aria-label={ (n.name) " " @if !maxed { "◈ " (short(cost(n.id, level))) } }
                                    class=(classes(&["shrink-0 text-xs font-mono px-3 ", if maxed { "bg-[#1a1a24] text-zinc-600 border-[#2a2a3a]" } else if affordable { "bg-[#d4af37]/15 text-[#d4af37] border-[#c9a227]/50 hover:bg-[#d4af37]/25" } else { "bg-[#1a1a24] text-zinc-600 border-[#2a2a3a]" }].concat())) {
                                    @if maxed { (t.s("forge-max", "MAX")) } @else { "◈ " (short(cost(n.id, level))) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn menu(&self) -> Html {
        let t = use_t(NS);
        let meta = &self.forge.meta;
        const CORNER: &str = "w-9 h-9 pointer-coarse:w-11 pointer-coarse:h-11 rounded-full bg-[#1a1a24] border border-[#c9a227]/30 flex items-center justify-center hover:bg-[#252530] transition-colors";
        let quiet = "w-full py-2 border-[#2a2a3a] text-zinc-500 hover:text-[#d4af37] hover:border-[#c9a227]/40";
        html! {
            div class="absolute inset-0 z-40 pointer-events-auto overflow-hidden bg-[#0d0d14]" data-key="menu" {
                div class="app-safe-pad relative h-full flex items-center-safe justify-center-safe overflow-y-auto" {
                    div class="vb-anim vb-menu text-center space-y-4 sm:space-y-5 w-full max-w-md px-4 pt-16 pb-6 sm:pt-6"
                        style="animation:vb-scale-in 0.4s cubic-bezier(0.22,1.2,0.36,1) both" {
                        div class="absolute top-[calc(1rem+var(--safe-top))] right-[calc(1rem+var(--safe-right))] flex items-center gap-2" {
                            button type="button" data-do=(act(&Msg::Open(Panel::Settings))) aria-label=(t.s("settings", "Settings")) class=(CORNER) {
                                (icon("settings", "w-4 h-4 text-[#d4af37]"))
                            }
                            button type="button" data-do=(act(&Msg::Mute))
                                aria-label=(if self.prefs.muted { t.s("menu-unmute", "Unmute") } else { t.s("menu-mute", "Mute") }) class=(CORNER) {
                                @if self.prefs.muted { (icon("volume-x", "w-4 h-4 text-zinc-600")) }
                                @else { (icon("volume", "w-4 h-4 text-[#d4af37]")) }
                            }
                        }
                        div class="space-y-1.5" {
                            h1 class="text-4xl sm:text-6xl font-black tracking-tighter text-[#d4af37] drop-shadow-[0_0_20px_rgba(212,175,55,0.3)]" { "VOID BREAKER" }
                        }
                        p class="text-zinc-500 text-xs leading-relaxed max-w-xs mx-auto" {
                            (t.s("instructions", "Collect shards. Dash. Focus to slow time. Detonate when overwhelmed. Survive the waves."))
                        }
                        div class="bg-[#0a0a18] border border-[#00f5ff]/15 rounded-lg p-2.5 text-left" {
                            div class="text-[9px] text-[#00f5ff]/60 font-mono mb-2 tracking-[0.2em] uppercase" { (t.s("voidrunner", "Voidrunner")) }
                            div class="flex gap-1.5" {
                                @for c in &CHARACTERS {
                                    @let selected = c.id == self.character;
                                    @let unlocked = meta.has_character(c.id);
                                    button type="button" data-do=(act(&Msg::Character(c.id))) aria-pressed=(if selected { "true" } else { "false" })
                                        title={ (c.name) @if !unlocked { " — ◈" (short(c.unlock_cost)) } }
                                        aria-label={ (c.name) @if !unlocked { " — ◈" (short(c.unlock_cost)) } }
                                        class={ "vb-runner relative flex-1 rounded-lg py-2 border flex flex-col items-center gap-0.5 transition " (if selected { "" } else { "opacity-60 hover:opacity-100" }) }
                                        style={ "border-color:" (if selected { c.color.0 } else { "#2a2a3a" }) ";background:" @if selected { (c.color) "18" } @else { "transparent" } } {
                                        span class="text-lg leading-none" style={ "color:" (if unlocked { c.color.0 } else { "#555" }) } { (c.icon) }
                                        @if unlocked {
                                            span class="text-[9px] font-mono" style={ "color:" (if selected { c.color.0 } else { "#888" }) } { (c.name) }
                                        } @else {
                                            span class={ "text-[9px] font-mono " (if meta.cores >= c.unlock_cost { "text-[#d4af37]" } else { "text-zinc-600" }) } { "🔒 ◈" (short(c.unlock_cost)) }
                                        }
                                    }
                                }
                            }
                            div class="text-[10px] text-zinc-400 mt-2 leading-snug min-h-[28px]" { (data::character(self.character).description) }
                        }
                        div class="bg-[#0a0a18] border border-[#ffaa00]/15 rounded-lg p-2.5 text-left" {
                            div class="text-[9px] text-[#ffaa00]/60 font-mono mb-2 tracking-[0.2em] uppercase" { (t.s("weapon", "Weapon")) }
                            div class="flex gap-1.5" {
                                @for w in &WEAPONS {
                                    @let selected = w.id == self.weapon;
                                    @let unlocked = meta.has_weapon(w.id);
                                    button type="button" data-do=(act(&Msg::Weapon(w.id))) aria-pressed=(if selected { "true" } else { "false" })
                                        title={ (w.name) " — " @if unlocked { (w.title) } @else { "◈" (short(w.unlock_cost)) } }
                                        aria-label={ (w.name) @if !unlocked { " — ◈" (short(w.unlock_cost)) } }
                                        class={ "vb-weapon relative flex-1 rounded-lg py-2 border flex flex-col items-center gap-0.5 transition " (if selected { "" } else { "opacity-60 hover:opacity-100" }) }
                                        style={ "border-color:" (if selected { w.color.0 } else { "#2a2a3a" }) ";background:" @if selected { (w.color) "18" } @else { "transparent" } } {
                                        span class="text-lg leading-none" style={ "color:" (if unlocked { w.color.0 } else { "#555" }) } { (w.icon) }
                                        @if unlocked {
                                            span class="text-[9px] font-mono truncate max-w-full px-0.5" style={ "color:" (if selected { w.color.0 } else { "#888" }) } { (w.name) }
                                        } @else {
                                            span class={ "text-[9px] font-mono " (if meta.cores >= w.unlock_cost { "text-[#d4af37]" } else { "text-zinc-600" }) } { "🔒 ◈" (short(w.unlock_cost)) }
                                        }
                                    }
                                }
                            }
                            div class="text-[10px] text-zinc-400 mt-2 leading-snug min-h-[28px]" { (data::weapon(self.weapon).description) }
                        }
                        div class="bg-[#0a0a18] border border-[#ff5577]/15 rounded-lg p-2.5 text-left" {
                            div class="flex items-center justify-between mb-2" {
                                span class="text-[9px] text-[#ff5577]/70 font-mono tracking-[0.2em] uppercase" { (t.s("modifiers", "Modifiers")) }
                                @if !self.prefs.mods.is_empty() {
                                    span class="text-[9px] text-[#d4af37] font-mono" { "◈ ×" (two(combine(&self.prefs.mods).1)) }
                                }
                            }
                            div class="flex flex-wrap gap-1.5" {
                                @for m in &MODIFIERS {
                                    @let on = self.prefs.mods.contains(&m.id);
                                    button type="button" data-do=(act(&Msg::Modifier(m.id))) title=(m.description) aria-pressed=(if on { "true" } else { "false" })
                                        class={ "text-[10px] font-mono px-2 py-1 pointer-coarse:min-h-11 pointer-coarse:px-3 rounded border transition " (if on { "" } else { "opacity-50 hover:opacity-90" }) }
                                        style={ "border-color:" (if on { m.color.0 } else { "#2a2a3a" }) ";background:" @if on { (m.color) "18" } @else { "transparent" } ";color:" (if on { m.color.0 } else { "#888" }) } {
                                        (m.icon) " " (m.name) " " span class="opacity-70" { "+" (kit::js::round(m.core_bonus * 100.0)) "%" }
                                    }
                                }
                            }
                        }
                        @if let Some(save) = &self.save {
                            div class="bg-[#0a0a18] border border-[#00f5ff]/20 rounded-lg p-3 text-left" {
                                div class="text-[10px] text-[#00f5ff]/60 font-mono mb-1" { (t.s("saved-progress", "SAVED PROGRESS")) }
                                div class="flex justify-between items-center" {
                                    div {
                                        span class="text-zinc-300 text-sm" { (t.with("wave-number", "Wave {{wave}}", &[("wave", &short(save.wave))])) }
                                        span class="text-[#d4af37] text-[10px] ml-2 font-mono" { (number(save.score)) " pts" }
                                        span class="text-zinc-600 text-[10px] ml-2 font-mono" { (day(save.saved_at)) }
                                    }
                                    button type="button" data-do=(act(&Msg::ClearSave)) class="text-[10px] text-zinc-600 hover:text-red-400 font-mono transition-colors pointer-coarse:min-h-11 pointer-coarse:px-3" {
                                        "✕ " (t.s("clear", "Clear"))
                                    }
                                }
                                button type="button" data-do=(act(&Msg::Continue)) style="box-shadow:0 0 15px rgba(0,245,255,0.1)"
                                    class=(classes("w-full mt-2 py-2 bg-[#00f5ff]/10 hover:bg-[#00f5ff]/20 text-[#00f5ff] font-bold border-[#00f5ff]/40 font-mono tracking-wider")) {
                                    "▶ " (t.with("continue-from-wave", "CONTINUE FROM WAVE {{wave}}", &[("wave", &short(save.wave))]))
                                }
                            }
                        }
                        @if self.signed_in && self.assists_on {
                            @let a = use_t("game-assists");
                            p class="text-center text-xs text-zinc-400" role="status" data-testid="assist-start-notice" {
                                (a.s("start-notice", "Assists on: this run will not be ranked.")) " "
                                a href="/settings/game-assists" class="underline" { (a.s("start-notice-link", "Change assists")) }
                            }
                        }
                        @if !self.signed_in {
                            (button(&Msg::Login, "w-full bg-[#0a0a18] hover:bg-[#14141f] text-[#00f5ff] font-bold py-3 border-[#00f5ff]/30",
                                html! { (t.s("sign-in-to-play", "Sign In to Play")) }))
                        } @else {
                            button type="button" data-do=(act(&Msg::Play)) style="box-shadow:0 0 20px rgba(0,245,255,0.15)"
                                class=(classes("vb-play w-full py-3 text-lg font-bold bg-[#0a0a18] hover:bg-[#14141f] text-[#00f5ff] border-[#00f5ff]/40")) {
                                (icon("play", "w-5 h-5 mr-2")) " "
                                (if self.save.is_some() { t.s("new-game", "New Game") } else { t.s("play", "Play") })
                            }
                        }
                        (button(&Msg::Open(Panel::Forge), "vb-forge w-full py-2 border-[#c9a227]/30 text-[#d4af37] bg-site-surface hover:bg-[#d4af37]/10 hover:border-[#c9a227]/60",
                            html! {
                                (icon("hexagon", "w-4 h-4")) " " (t.s("void-forge", "Void Forge"))
                                span class="font-mono text-xs opacity-80" { "◈ " (number(meta.cores)) }
                            }))
                        (self.rush_menu())
                        div class="flex gap-2" {
                            (button(&Msg::Open(Panel::Help), &["flex-1 ", PLAIN, " py-2 border-[#2a2a3a] text-zinc-500 hover:text-[#d4af37] hover:border-[#c9a227]/40"].concat(),
                                html! { (icon("gamepad", "w-4 h-4 mr-2")) " " (t.s("how-to-play", "How to Play")) }))
                            (button(&Msg::Open(Panel::Lore), &["flex-1 ", PLAIN, " py-2 border-[#2a2a3a] text-zinc-500 hover:text-[#d4af37] hover:border-[#c9a227]/40"].concat(),
                                html! { (icon("book-open", "w-4 h-4 mr-2")) " " (t.s("story", "Story")) }))
                        }
                        a href="/games" class=(classes(&[quiet, " ", PLAIN].concat())) {
                            (icon("log-out", "w-4 h-4 mr-2")) " " (t.s("quit", "Quit"))
                        }
                        (self.leaderboard(5, ""))
                        div class="text-[9px] text-zinc-600 font-mono space-y-0.5" {
                            p class="hidden sm:block" { (t.s("controls-desktop", "WASD move · Mouse aim · Shift dash · F focus · Space detonate · Esc pause")) }
                            p class="sm:hidden" { (t.s("controls-touch", "Touch controls during gameplay")) }
                        }
                    }
                }
            }
        }
    }

    fn leaderboard(&self, rows: usize, list: &str) -> Html {
        let t = use_t(NS);
        html! {
            @if !self.board.is_empty() {
                div class="vb-board bg-[#1a1a24] border border-[#c9a227]/20 rounded-lg p-3" {
                    div class="flex items-center gap-2 mb-2" {
                        (icon("trophy", "w-3.5 h-3.5 text-[#d4af37]"))
                        span class="text-[10px] text-[#c9a227]/80 font-bold uppercase tracking-[0.15em]" { (t.s("leaderboard", "Leaderboard")) }
                    }
                    div class={ "space-y-1 " (list) } {
                        @for (i, e) in self.board.iter().take(rows).enumerate() {
                            div class="flex justify-between text-xs" {
                                span class="text-zinc-500" { "#" (i + 1) " " (e.username) }
                                span class="text-[#d4af37] font-bold tabular-nums" { (number(e.high_score)) }
                            }
                        }
                    }
                }
            }
        }
    }

    fn rush_board(&self) -> Html {
        let t = use_t("f-action");
        html! {
            @if !self.rush_board.is_empty() {
                div class="space-y-1" {
                    div class="flex items-center gap-2 text-[10px] font-bold uppercase tracking-[0.15em] text-[#c9a227]/80" {
                        (icon("trophy", "w-3 h-3")) " " (t.s("vb-rush-board", "Boss Rush board"))
                    }
                    @for r in &self.rush_board {
                        div class="flex justify-between text-xs" {
                            span class="text-zinc-500" { "#" (short(r.rank)) " " (r.username) }
                            span class="font-bold tabular-nums text-[#d4af37]" { (number(r.score)) }
                        }
                    }
                }
            }
        }
    }

    fn rush_menu(&self) -> Html {
        let t = use_t("f-action");
        html! {
            div class="space-y-2" {
                button type="button" data-do=(act(&Msg::PlayRush)) disabled[!self.rush_unlocked]
                    class=(classes("vb-rush w-full py-2 flex items-center justify-center gap-2 border-red-500/30 text-red-300 bg-site-surface hover:bg-red-500/10")) {
                    (icon(if self.rush_unlocked { "skull" } else { "lock" }, "w-4 h-4"))
                    (t.s("vb-rush-start", "Boss Rush"))
                }
                @if !self.rush_unlocked {
                    p class="text-[10px] font-mono text-zinc-600" {
                        (t.s("vb-rush-locked", "Clear all 40 waves once to unlock Boss Rush: all eight bosses back to back."))
                    }
                }
                (self.rush_board())
            }
        }
    }

    pub(super) fn moment_words(&self, moment: &Moment) -> Vec<String> {
        let t = use_t("c-game");
        let headline = if moment.kind == "first-score" {
            t.s("moment-first", "First score on the board")
        } else {
            t.s("moment-pb", "New personal best")
        };
        let mut words = vec![headline.to_owned()];
        if let Some(previous) = moment.previous {
            words.push(
                t.with("moment-previous", "Previous best {{value}}", &[("value", &number(previous))]).into_owned(),
            );
        }
        if let Some(rank) = moment.rank {
            words.push(t.with("moment-rank", "Rank #{{rank}}", &[("rank", &number(rank))]).into_owned());
        }
        words
    }

    /// The personal best just set: told, and to be shared.
    fn moment(&self) -> Html {
        let t = use_t("c-game");
        let Some(moment) = &self.sent.moment else { return html! {} };
        let words = self.moment_words(moment);
        html! {
            div role="status" aria-live="polite" data-key="moment" class="vb-moment pointer-events-auto fixed left-1/2 top-[calc(var(--safe-top,0px)+1rem)] z-50 flex w-[min(92vw,22rem)] -translate-x-1/2 items-center gap-3 rounded-2xl border border-[#c9a227]/40 bg-[#1a1a24] p-4" {
                span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-[#d4af37] text-[#0d0d14]" { (icon("trophy", "h-5 w-5")) }
                span class="min-w-0 flex-1" {
                    span class="block text-xs font-medium uppercase tracking-wide text-zinc-400" { (words[0]) }
                    span class="block text-lg font-semibold tabular-nums text-[#e8e2c8]" { (number(moment.score)) }
                    @if words.len() > 1 { span class="block truncate text-xs text-zinc-400" { (words[1..].join(" · ")) } }
                }
                button type="button" data-do=(act(&Msg::Share)) class="flex h-9 pointer-coarse:h-11 shrink-0 items-center gap-1.5 rounded-full bg-[#d4af37] px-3 text-sm font-medium text-[#0d0d14]" {
                    (t.s("moment-share", "Share"))
                }
                button type="button" data-do=(act(&Msg::DismissMoment)) aria-label=(t.s("moment-dismiss", "Dismiss")) class="flex h-9 w-9 pointer-coarse:h-11 pointer-coarse:w-11 shrink-0 items-center justify-center rounded-full text-zinc-400" {
                    (icon("x", "h-4 w-4"))
                }
            }
            (self.share_dialog(moment))
        }
    }

    fn share_dialog(&self, moment: &Moment) -> Html {
        // The sheet's words are in the site's catalog, which a game's page does not carry.
        let t = use_t("site");
        let value = number(moment.score);
        let row = "flex w-full items-center gap-3 rounded-lg border border-[#2a2a3a] bg-[#1a1a24] px-4 py-3 text-left text-sm font-medium text-zinc-200 hover:bg-[#252530]";
        html! {
            @if let Some(share) = &self.share {
                div class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 pointer-events-auto p-4" data-key="share" {
                    div role="dialog" aria-modal="true" aria-label=(t.of("share-moment-title", "Share this moment")) class="flex w-full max-w-sm flex-col gap-2 overflow-y-auto rounded-2xl border border-[#2a2a3a] bg-[#0d0d14] p-4" style="max-height:calc(100dvh - 2rem)" {
                        h2 class="text-lg font-semibold text-[#d4af37]" { (t.of("share-moment-title", "Share this moment")) }
                        p class="text-sm text-zinc-400" { (value) }
                        @match share {
                            Share::Making => {
                                p class="py-8 text-center text-sm text-zinc-400" role="status" { (t.of("share-moment-preparing", "Preparing your card…")) }
                            }
                            Share::Made { id, url } => {
                                img src={ "/api/og/moment/" (id) } alt=(value) width="1200" height="630" class="h-auto w-full rounded-lg border border-[#2a2a3a]";
                                button type="button" data-do=(act(&Msg::CopyLink)) class=(row) { (t.of("share-moment-copy", "Copy link")) }
                                a class=(row) href={ "/share?title=&text=" (value.replace(',', "%2C")) "&url=" (url) } { (t.of("share-moment-to-feed", "Share to feed")) }
                                a class=(row) href={ "/api/og/moment/" (id) "?variant=story" } download={ "rmh-moment-" (id) ".png" } { (t.of("share-moment-download", "Download for stories")) }
                            }
                        }
                        button type="button" data-do=(act(&Msg::CloseShare)) class=(row) { (use_t(NS).s("done", "Done")) }
                    }
                }
            }
        }
    }

    pub(super) fn over(&self) -> Html {
        let t = use_t(NS);
        let Some(stats) = &self.stats else { return html! {} };
        let secs = (stats.time_survived_ms / 1000.0).floor() as u64;
        let time = [(secs / 60).to_string(), format!("{:02}", secs % 60)].join(":");
        let multi = [short(stats.max_multiplier), "x".into()].concat();
        let combo = [stats.max_combo.to_string(), "x".into()].concat();
        let game = use_t("c-game");
        let peak = if stats.max_combo > 1 {
            (t.s("stat-best-combo", "Best Combo"), combo.clone())
        } else {
            (t.s("stat-peak-multi", "Peak Multi"), multi.clone())
        };
        let record = self.sent.moment.as_ref().map(|m| match (m.kind.as_str(), m.previous) {
            ("first-score", _) => game.s("session-first-score", "Your first score on the board.").into(),
            (_, Some(previous)) => game.with(
                "session-new-best",
                "A new personal best, {{delta}} past your last one.",
                &[("delta", &number((m.score - previous).abs()))],
            ),
            _ => game.s("session-new-best-plain", "A new personal best.").into(),
        });
        let mut figures = vec![
            (t.s("stat-wave", "Wave"), stats.wave.to_string(), "text-zinc-300"),
            (t.s("stat-time", "Time"), time, "text-zinc-300"),
            (t.s("stat-kills", "Kills"), short(stats.enemies_killed), "text-zinc-300"),
            (t.s("stat-peak-multi", "Peak Multi"), multi, "text-[#d4af37]"),
        ];
        if stats.bosses_killed > 0.0 {
            figures.push((t.s("stat-bosses", "Bosses"), short(stats.bosses_killed), "text-red-400"));
        }
        if stats.max_combo > 1 {
            figures.push((t.s("stat-best-combo", "Best Combo"), combo, "text-[#c9a227]"));
        }
        let gold = "font-bold bg-[#1a1a24] hover:bg-[#252530] text-[#d4af37] border-[#c9a227]/40";
        let dim = "border-[#2a2a3a] text-zinc-500 bg-site-surface hover:bg-[#1a1a24] hover:text-[#d4af37]";
        let assists = use_t("game-assists");
        html! {
            div class="app-safe-pad absolute inset-0 flex items-center-safe justify-center-safe z-40 pointer-events-auto overflow-y-auto bg-[#0d0d14]" data-key="over" {
                (self.moment())
                div class="vb-anim vb-over max-w-md w-full px-4 space-y-3 py-6" style="animation:vb-scale-in 0.4s cubic-bezier(0.22,1.2,0.36,1) both" {
                    div class="text-center space-y-1" {
                        h2 class="text-3xl sm:text-4xl font-black tracking-tight text-[#d4af37]" { (t.s("game-over", "GAME OVER")) }
                    }
                    div class="space-y-1 text-center text-[#e8e2c8]" {
                        p {
                            span class="block text-xs opacity-70" { (game.s("session-best-moment", "Best moment")) }
                            span class="block text-lg font-semibold tabular-nums" { (peak.0) ": " (peak.1) }
                        }
                        @if let Some(record) = &record { p class="text-sm opacity-80" { (record) } }
                    }
                    div class="bg-[#1a1a24] border border-[#c9a227]/30 rounded-lg p-5 space-y-3" {
                        div class="text-center" {
                            div class="text-[10px] text-zinc-500 uppercase tracking-[0.2em]" { (t.s("score", "Score")) }
                            div class="vb-final text-3xl font-black text-[#d4af37] tabular-nums" { (number(stats.score)) }
                        }
                        div class="grid grid-cols-2 gap-3 text-center" {
                            @for (label, value, color) in &figures {
                                div {
                                    div class="text-[10px] text-zinc-600" { (label) }
                                    div class={ "text-lg font-bold " (color) } { (value) }
                                }
                            }
                        }
                    }
                    @if self.earned > 0.0 {
                        button type="button" data-do=(act(&Msg::Open(Panel::Forge))) class="vb-earned w-full bg-[#d4af37]/10 border border-[#c9a227]/40 rounded-lg p-2.5 text-center hover:bg-[#d4af37]/20 transition-colors" {
                            span class="text-[#d4af37] font-mono font-bold text-sm" {
                                (t.with("cores-earned", "+{{n}} ◈ Void Cores", &[("n", &number(self.earned))]))
                            }
                            span class="block text-[9px] text-zinc-500 font-mono mt-0.5" { (t.s("spend-in-forge", "Spend in the Void Forge →")) }
                        }
                    }
                    @if !stats.upgrades.is_empty() {
                        div class="bg-[#1a1a24] border border-[#c9a227]/20 rounded-lg p-3" {
                            div class="text-[10px] text-[#c9a227]/80 font-bold uppercase tracking-[0.15em] mb-2" { (t.s("your-build", "Your Build")) }
                            div class="flex flex-wrap gap-1.5" {
                                @for build in &stats.upgrades {
                                    @let u = data::upgrade(build.id);
                                    span class="inline-flex items-center gap-1 text-[11px] font-mono px-1.5 py-0.5 rounded border"
                                        style={ "color:" (u.color) ";border-color:" (u.color) "40;background:" (u.color) "10" } {
                                        span { (u.icon) } (u.name)
                                        @if build.count > 1 { span class="opacity-70" { "×" (build.count) } }
                                    }
                                }
                            }
                        }
                    }
                    @if !stats.boss_rush && self.sent.ranked == Some(false) {
                        p class="text-center text-[10px] font-mono text-[#c9a227]/80" role="status" data-testid="assist-not-ranked" { (assists.s("not-ranked", "Not ranked: assists were on.")) }
                    }
                    @if stats.boss_rush {
                        @let a = use_t("f-action");
                        div class="bg-[#1a1a24] border border-red-500/30 rounded-lg p-3 space-y-2" {
                            div class="text-center text-sm font-bold text-red-300" {
                                (a.with("vb-rush-result", "Boss Rush: {{n}} of 8 bosses felled", &[("n", &short(stats.bosses_killed))]))
                            }
                            @if let (true, Some(sent)) = (self.signed_in, self.sent.rush) {
                                p class="text-center text-[10px] font-mono text-[#c9a227]/80" role="status" {
                                    (if sent { a.s("vb-rush-sent", "Score submitted to the Boss Rush board") } else { a.s("vb-rush-failed", "Could not submit this score") })
                                }
                            }
                            @if self.sent.ranked == Some(false) {
                                p class="text-center text-[10px] font-mono text-[#c9a227]/80" role="status" data-testid="assist-not-ranked" { (assists.s("not-ranked", "Not ranked: assists were on.")) }
                            }
                            (self.rush_board())
                        }
                    }
                    @if !self.signed_in {
                        (button(&Msg::Login, &["w-full ", gold].concat(), html! { (t.s("sign-in-to-submit", "Sign In to Submit")) }))
                    } @else if !stats.boss_rush {
                        p class="vb-sent text-[10px] text-[#c9a227]/80 text-center font-mono" {
                            (if self.sent.submitted { t.s("score-submitted", "✓ Score submitted") } else { t.s("score-submitting", "Submitting…") })
                        }
                    }
                    div class="flex gap-2 flex-wrap" {
                        (button(if stats.boss_rush { &Msg::PlayRush } else { &Msg::Play }, &["vb-again flex-1 min-w-[100px] ", gold].concat(),
                            html! { (icon("rotate-ccw", "w-4 h-4 mr-1")) " " (t.s("again", "Again")) }))
                        button type="button" data-do=(act(&Msg::Open(Panel::Settings))) aria-label=(t.s("settings", "Settings")) class=(classes(dim)) {
                            (icon("settings", "w-4 h-4"))
                        }
                        (button(&Msg::ToMenu, &["vb-to-menu flex-1 min-w-[100px] ", dim].concat(), html! { (t.s("menu", "Menu")) }))
                    }
                    (self.leaderboard(10, "max-h-32 overflow-y-auto"))
                }
            }
        }
    }
}

/// `toFixed(2)` of the cores' multiplier.
fn two(x: f64) -> String {
    let hundredths = (x * 100.0).round() as i64;
    [(hundredths / 100).to_string(), format!("{:02}", hundredths % 100)].join(".")
}

fn help() -> Html {
    let t = use_t(NS);
    let controls = [
        ("WASD / Arrows", t.s("hp-move", "Move")),
        ("Mouse", t.s("hp-aim", "Aim (you auto-fire)")),
        ("Shift", t.s("hp-dash", "Dash — brief invincibility")),
        ("F", t.s("hp-focus", "Focus — slow time, bonus shards")),
        ("Space", t.s("hp-detonate", "Void Burst (needs 5+ shards)")),
        ("Q / E / R / T", t.s("hp-abilities", "Abilities — unlock as you progress")),
        ("Esc", t.s("hp-pause", "Pause")),
    ];
    let tips = [
        (t.s("hp-shards-title", "Shards"), t.s("hp-shards", "Collected shards orbit you as a shield AND raise your score multiplier. Hoard them — but spend them.")),
        (t.s("hp-burst-title", "Void Burst + Surge"), t.s("hp-burst", "Detonating deals more damage the more shards you hold, and banks your multiplier as a decaying Surge — so blowing your ring is a power spike, not a reset.")),
        (t.s("hp-upgrades-title", "Upgrades"), t.s("hp-upgrades", "Clear a wave, pick 1 of 3 upgrade cards. They stack — build your run.")),
        (t.s("hp-enemies-title", "Read the enemies"), t.s("hp-enemies", "Dodge a sniper’s aim-line by moving. Flank a shielded foe (its arc blocks frontal shots) or hit it with a burst. Kill healers first.")),
        (t.s("hp-bosses-title", "Bosses"), t.s("hp-bosses", "Every 5th wave. Each has its own tricks — rotating beams, collapsing walls, inverted controls, and worse.")),
    ];
    html! {
        div class=(PAGE) data-key="help" {
            div class="vb-anim max-w-lg mx-auto px-6 py-10 space-y-6" style=(FADE) {
                (back())
                h2 class="text-xl font-bold text-[#d4af37] flex items-center gap-2" {
                    (icon("gamepad", "w-5 h-5")) " " (t.s("how-to-play", "How to Play"))
                }
                div class="bg-[#1a1a24] border border-[#c9a227]/20 rounded-lg p-4" {
                    div class="text-[10px] text-[#c9a227]/80 font-bold uppercase tracking-[0.15em] mb-3" { (t.s("controls", "Controls")) }
                    div class="space-y-1.5" {
                        @for (key, what) in controls {
                            div class="flex justify-between items-baseline gap-3 text-sm" {
                                span class="font-mono text-[#00f5ff] text-xs shrink-0" { (key) }
                                span class="text-zinc-400 text-right" { (what) }
                            }
                        }
                    }
                }
                div class="space-y-3" {
                    @for (title, body) in tips {
                        div class="bg-[#0a0a18] border border-[#c9a227]/15 rounded-lg p-3" {
                            div class="text-[#d4af37]/90 font-bold text-xs uppercase tracking-widest mb-1" { (title) }
                            p class="text-zinc-400 text-sm leading-relaxed font-light" { (body) }
                        }
                    }
                }
                (button(&Msg::Close, DONE, html! { (t.s("done", "Done")) }))
            }
        }
    }
}

/// The story, which the React page has in English alone.
fn lore() -> Html {
    let t = use_t(NS);
    let head = "text-[#d4af37]/90 font-bold text-xs uppercase tracking-widest";
    html! {
        div class=(PAGE) data-key="lore" {
            div class="vb-anim max-w-2xl mx-auto px-6 py-10 space-y-6" style=(FADE) {
                (back())
                div class="text-center space-y-2" {
                    h2 class="text-2xl sm:text-3xl font-black text-[#d4af37]" { "THE FALL OF KAI CHEN" }
                }
                div lang="en" dir="ltr" class="space-y-4 text-zinc-400 text-sm leading-relaxed font-light" {
                    p class="text-zinc-300 text-base italic border-l-2 border-[#c9a227]/40 pl-4" {
                        "\"The rain never stops in the void zones. They say it's the dead dimension crying.\""
                    }
                    div class="space-y-1" {
                        h3 class=(head) { "Hong Kong, 2047" }
                        p { "Beneath the neon towers of Kowloon, a dimensional rift split open like a wound in reality. The government called it the Collapse. Scientists called it a quantum bridge. The people of Chungking Mansions, who watched their neighbors dissolve into light, called it the Void." }
                    }
                    p { "The rift leaked entities — fragments of a dead parallel universe, drawn to living consciousness like moths to a flame. They came in waves, each breach larger than the last. The military cordoned the district. The rain turned permanent, tinted purple by the dimensional bleed. Nobody could explain the rain." }
                    div class="space-y-1" {
                        h3 class=(head) { "陈凯 — Kai Chen" }
                        p { "You were a Triad enforcer. Not a good man. Not the worst either. Just someone who understood that survival in Kowloon meant knowing when to fight and when to fold." }
                        p { "On the night of the first breach, you were in Chungking Mansions collecting a debt. The void tore through the building. Your crew — six men — were consumed in seconds. You survived because the void shards bonded to your body instead of destroying it. Nobody knows why. You don't ask anymore." }
                    }
                    p { "The shards gave you two gifts: the ability to absorb dimensional fragments as raw power, and the curse of seeing the dead dimension bleed through into reality. Every neon sign flickers with ghost-light. Every puddle reflects a sky that doesn't exist. You see it all. It never stops." }
                    div class="space-y-1" {
                        h3 class=(head) { "The Void Breaker" }
                        p { "Now you patrol the sealed zones alone. You are a void breaker — the last line between the rift and the city. Every wave is another breach. Every shard you collect is a piece of a dead universe clinging to you, orbiting your body like a shield of stolen light." }
                        p { "When the shards reach critical mass, you can detonate them — a Void Burst that shatters reality in a sphere around you. The more shards you spend, the deadlier the blast — and the power you release lingers as a Surge before it fades. Hold for the shield, or burn it all to survive." }
                    }
                    p class="text-zinc-300 italic border-l-2 border-[#c9a227]/40 pl-4" {
                        "Every fifth breach, something larger comes through. The locals call them 墮落天使 — Fallen Angels. Massive entities from the dead dimension, carrying the memory of what they once were. They do not go quietly."
                    }
                    div class="space-y-1" {
                        h3 class=(head) { "Focus" }
                        p { "The shards did something else to you. They slowed your perception of time. In moments of extreme concentration, the world crawls to a fraction of its speed. Rain hangs in the air. Enemy projectiles drift like lazy fireflies. You call it Focus. It lasts seconds. It feels like hours. It's the closest you've felt to peace since the Collapse." }
                    }
                    p class="text-center text-zinc-600 text-xs mt-6" { "— Kowloon Sealed Zone Report, File #·VB-2047-Ω —" }
                }
                div class="text-center pt-4" {
                    (button(&Msg::Close, "px-8 py-2 font-bold bg-[#1a1a24] hover:bg-[#252530] border-[#c9a227]/40 text-[#d4af37]", html! { (t.s("return", "Return")) }))
                }
            }
        }
    }
}
