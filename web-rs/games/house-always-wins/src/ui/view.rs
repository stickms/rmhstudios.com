//! The markup, with the classes of the React components so that one sheet serves both.

use kit::{Html, act, html, number, use_t};

use super::{Gate, Haw, Msg, Question, Screen, Status, dom};
use crate::engine::cloud::{Save, figures};
use crate::engine::data::{ART, WORDS};
use crate::engine::ng::{CLEAR_ENDINGS, Rule, Slot};
use crate::engine::poker::{Card, Outcome, Phase, STAKES, SUIT_RED, SUITS, Table, hand_name, rank_label};
use crate::engine::{quests, sim::Scene};

const NS: &str = "c-house-always-wins";

fn n(value: f64) -> String {
    kit::js::short(value)
}

fn art(markup: &str) -> Html {
    Html::from_already_escaped(markup.to_owned())
}

fn canvas() -> Html {
    html! { canvas data-canvas data-pointer="canvas" data-pointer="canvas" data-jelly-zone="playfield" class="block h-full w-full" style="image-rendering:pixelated" {} }
}

fn shell(bar: Html, stage: Html, over: Html) -> Html {
    html! {
        div class="app-viewport bg-neutral-950 text-white" {
            div class="app-safe-top app-safe-x shrink-0 border-b border-neutral-800/50 z-20" {
                div class="flex items-center justify-end gap-3 px-4 py-2" {
                    div class="flex min-w-0 items-center gap-4" { (bar) }
                }
            }
            div class="app-stage-fit app-safe-x relative flex-1 min-h-0 bg-black" {
                div class="app-stage" style="--app-stage-ar:400 / 256" { (stage) }
                (over)
            }
        }
    }
}

pub fn cover() -> Html {
    shell(html! {}, canvas(), html! {})
}

pub fn view(haw: &Haw) -> Html {
    let t = use_t(NS);
    match &haw.gate {
        Gate::Loading => html! {
            div class="play-wait" role="status" style="background:#0a0a0a;color:#a3a3a3" data-key="loading" {
                div class="play-turn" {}
                p { (use_t("shared").s("loading", "Loading…")) }
            }
        },
        Gate::Conflict(local, cloud) => html! {
            div class="app-ground bg-neutral-950" data-key="ground" {}
            (conflict(haw, local, cloud))
        },
        Gate::Ready => {
            let bar = html! {
                span class="text-neutral-500 text-[10px] font-mono tracking-wide hidden lg:block" {
                    (t.s("controls-hint", "WASD/← → Move • Space Jump • Shift Dash • E Interact • M Menu"))
                }
                @if let Some(name) = &haw.name {
                    span class="min-w-0 truncate text-neutral-500 text-xs font-mono" { (name) }
                }
            };
            let playing = haw.screen == Screen::Game;
            let dialogue = haw.sim.world.line().filter(|_| playing);
            let stage = html! {
                (canvas())
                @if playing && haw.sim.scene.is_some() { (hud(haw)) }
                (toasts(haw))
                @if dialogue.is_some() { (dialog(haw)) }
            };
            let pad = playing
                && haw.coarse
                && !haw.paused
                && haw.sim.poker.is_none()
                && haw.ending.is_none()
                && dialogue.is_none();
            let over = html! {
                @if pad { (touch_pad()) }
                @if playing && haw.paused { (pause(haw)) }
                @if !playing { (menu(haw)) }
                @if let Some(table) = &haw.sim.poker { (poker(haw, table)) }
                @if let Some(ending) = &haw.ending { (ending_over(haw, ending)) }
                @if let Some(question) = haw.question { (ask(haw, question)) }
            };
            shell(bar, stage, over)
        }
    }
}

fn rule_label(rule: Rule) -> &'static str {
    let t = use_t("f-worlds");
    match rule {
        Rule::FastLasers => t.s("ng-rule-fast-lasers", "Rigged Lasers: beams cycle 40% faster"),
        Rule::HighStakes => t.s("ng-rule-high-stakes", "High Stakes: chips and tolls both cost 50% more"),
    }
}

fn hud(haw: &Haw) -> Html {
    let t = use_t(NS);
    let run = &haw.sim.save;
    let a = run.abilities;
    let moves = [(a.double_jump, "⟰", "Lucky Coin"), (a.dash, "»", "All-In Dash"), (a.wall_grip, "⌖", "Card Grip")];
    let objective = quests::current(run);
    let prompt = haw.sim.world.prompt_text().filter(|_| haw.sim.scene == Some(Scene::World));
    html! {
        div class="pointer-events-none absolute top-0 right-0 left-0 z-10 flex items-start justify-between px-4 py-3" data-key="hud" {
            div {
                div class="font-mono text-[11px] tracking-[0.25em] text-[#c8b89a] uppercase opacity-70" { (haw.area) }
                div class="mt-1 flex items-center gap-1.5" {
                    @for (has, glyph, label) in moves {
                        span title=(label) class={
                            "flex h-5 items-center gap-1 rounded px-1.5 font-mono text-[10px] tracking-wide transition-colors "
                            (if has { "bg-[#d4a054]/15 text-[#f0c674]" } else { "bg-white/3 text-[#3a342c]" })
                        } {
                            span class="text-xs leading-none" { (glyph) }
                            @if has { span class="hidden sm:inline" { (label) } }
                        }
                    }
                }
            }
            div class="flex items-center gap-4 font-mono text-sm" {
                span class="flex items-center gap-1.5 text-[#5fd2a0]" title="Vault Keys" {
                    (art(&ART.keys)) span class="tabular-nums" { (n(run.keys)) "/3" }
                }
                span class="flex items-center gap-1.5 text-[#e7c95a]" title="Chips" {
                    (art(&ART.coins)) span class="tabular-nums" { (n(run.chips)) }
                }
                span class={ "flex items-center gap-1.5 " (if run.debt > 0.0 { "text-[#c0392b]" } else { "text-[#555]" }) } title="Debt" {
                    (art(&ART.debt)) span class="tabular-nums" { (n(run.debt)) }
                }
            }
        }
        div class="pointer-events-none absolute top-16 left-1/2 z-10 w-max max-w-[calc(100%-1.5rem)] -translate-x-1/2" data-key="objective" {
            div class="flex max-w-[520px] items-center gap-2 rounded-full border border-[#2a2520]/80 bg-black/55 px-4 py-1.5 backdrop-blur-sm" {
                (art(&ART.target))
                span class="min-w-0 truncate font-mono text-[11px] leading-tight text-[#cabba0]" { (objective) }
            }
        }
        @if haw.sim.meta.slot == Slot::NgPlus {
            div class="pointer-events-none absolute bottom-3 left-3 z-10 rounded bg-black/60 px-2 py-1 font-mono text-[10px] tracking-wide text-[#f0c674]" data-key="ng" {
                (use_t("f-worlds").with("ng-tag", "NEW GAME+ {{n}}", &[("n", &n(haw.sim.meta.cycles))]))
                " · " (rule_label(haw.sim.meta.rule))
            }
        }
        @if let Some(prompt) = prompt {
            div class="pointer-events-none absolute bottom-24 left-1/2 z-10 w-max max-w-[calc(100%-1.5rem)] -translate-x-1/2" data-key="prompt" {
                div class="animate-pulse rounded text-center bg-black/70 px-3 py-1 font-mono text-xs tracking-widest text-[#f0c674]" role="status" {
                    @if let Some(action) = prompt.strip_prefix("Press E — ") {
                        span class="pointer-coarse:hidden" { (prompt) }
                        span class="hidden pointer-coarse:inline" {
                            (t.with("prompt-touch", "Tap {{use}} — {{action}}", &[("use", &t.s("touch-use", "Use")), ("action", &action)]))
                        }
                    } @else {
                        (prompt)
                    }
                }
            }
        }
    }
}

fn toasts(haw: &Haw) -> Html {
    html! {
        div class="pointer-events-none absolute bottom-32 left-1/2 z-20 flex -translate-x-1/2 flex-col items-center gap-1.5" role="status" data-key="toasts" {
            @for toast in &haw.toasts {
                div data-key=(toast.id) class="haw-toast rounded border border-white/10 bg-black/80 px-3 py-1 font-mono text-xs tracking-wide shadow-lg w-max" style={ "color:" (toast.color) } {
                    (toast.text)
                }
            }
        }
    }
}

fn dialog(haw: &Haw) -> Html {
    let t = use_t(NS);
    let world = &haw.sim.world;
    let Some(line) = world.line() else { return html! {} };
    let id = world.active_dialogue.as_ref().map_or("", |d| d.id.as_str());
    let selected = if haw.selected.0 == id { haw.selected.1 } else { 0 };
    let choices = line.choices.as_deref().unwrap_or_default();
    html! {
        div class="absolute z-20 bottom-[max(2rem,var(--safe-bottom))] left-1/2 -translate-x-1/2 w-[90%] max-w-[600px] pointer-events-auto" data-key="dialog" {
            div class="bg-[rgba(10,10,10,0.94)] border border-[#2a2520] rounded-lg px-5 py-4 shadow-2xl" aria-live="polite" {
                div class="text-[#d4a054] text-xs font-mono tracking-[0.2em] uppercase mb-2" { (line.speaker) }
                div class="text-[#c8b89a] text-sm leading-relaxed mb-3 font-light" { (line.text) }
                @if choices.is_empty() {
                    button type="button" class="mt-2 block w-full pointer-coarse:min-h-11 text-left text-[#888] text-xs font-mono" data-key="continue" data-do=(act(&Msg::Continue)) {
                        span class="pointer-coarse:hidden" { (t.s("e-continue", "[E] Continue")) }
                        span class="hidden pointer-coarse:inline" { (t.s("tap-continue", "Tap to continue")) }
                    }
                } @else {
                    div class="space-y-1 mt-3 border-t border-[#2a2520] pt-3" data-key="choices" {
                        @for (i, choice) in choices.iter().enumerate() {
                            button type="button" data-key={ (id) ":" (choice.action) } data-do=(act(&Msg::Choose(choice.action.clone()))) class={
                                "block w-full text-left px-3 py-1.5 pointer-coarse:min-h-11 rounded text-sm font-mono transition-colors "
                                (if i == selected { "text-[#d4a054] bg-[#d4a054]/10" } else { "text-[#a8821e] hover:text-[#d4a054]" })
                            } {
                                (if i == selected { "▸ " } else { "  " }) (choice.text)
                            }
                        }
                    }
                }
            }
        }
    }
}

fn pad_button(code: &str, label: &str, name: &str, more: &str) -> Html {
    html! {
        button type="button" aria-label=(name) data-pad=(code) data-gesture="" class={
            "pointer-events-auto flex h-14 min-w-14 touch-none select-none items-center justify-center rounded-full border font-mono text-xs uppercase tracking-widest border-[#d4a054]/30 bg-black/45 text-[#c8b89a] data-held:border-[#d4a054] data-held:bg-[#d4a054]/30 data-held:text-[#f0d9a8] "
            (more)
        } { (label) }
    }
}

fn touch_pad() -> Html {
    let t = use_t(NS);
    let dash = t.s("touch-dash", "Dash");
    let jump = t.s("touch-jump", "Jump");
    html! {
        div class="pointer-events-none absolute inset-x-0 bottom-0 z-20 flex select-none items-end justify-between p-3" data-key="pad" {
            div class="flex gap-2" {
                (pad_button("ArrowLeft", "◀", t.s("touch-left", "Move left"), ""))
                (pad_button("ArrowRight", "▶", t.s("touch-right", "Move right"), ""))
            }
            div class="flex items-end gap-2" {
                (pad_button("KeyE", t.s("touch-use", "Use"), t.s("touch-use-aria", "Interact"), ""))
                (pad_button("ShiftLeft", dash, t.s("touch-dash-aria", "Dash"), ""))
                (pad_button("Space", jump, t.s("touch-jump-aria", "Jump"), "h-16 min-w-16"))
            }
            button type="button" data-do=(act(&Msg::Pause(true))) aria-label=(t.s("touch-menu-aria", "Open menu")) class="pointer-events-auto absolute right-3 top-[-3.25rem] flex h-11 min-w-11 items-center justify-center rounded-full border border-[#d4a054]/30 bg-black/45 px-3 font-mono text-xs uppercase tracking-widest text-[#c8b89a]" {
                (t.s("touch-menu", "Menu"))
            }
        }
    }
}

fn sound_row(haw: &Haw, music: bool) -> Html {
    let t = use_t(NS);
    let volume = if music { &haw.music } else { &haw.sound };
    let (name, toggle) =
        if music { (t.s("menu-music", "Music"), Msg::Music) } else { (t.s("menu-sfx", "Sound FX"), Msg::Sound) };
    let title = match (music, volume.muted) {
        (true, true) => t.s("menu-unmute-music", "Unmute music"),
        (true, false) => t.s("menu-mute-music", "Mute music"),
        (false, true) => t.s("menu-unmute-sfx", "Unmute sound effects"),
        (false, false) => t.s("menu-mute-sfx", "Mute sound effects"),
    };
    let icon = match (music, volume.muted) {
        (true, true) => &ART.music_off,
        (true, false) => &ART.music,
        (false, true) => &ART.sound_off,
        (false, false) => &ART.sound,
    };
    let lit = if music { "text-[#d4a054]" } else { "text-[#5fd2a0]" };
    let slide = act(&if music { Msg::MusicVolume("$value".into()) } else { Msg::SoundVolume("$value".into()) });
    html! {
        div class="mb-2.5 flex items-center gap-3" {
            button type="button" title=(title) aria-label=(title) aria-pressed=(volume.muted) data-do=(act(&toggle)) class={
                "flex h-7 w-7 pointer-coarse:h-11 pointer-coarse:w-11 shrink-0 items-center justify-center rounded hover:bg-white/5 "
                (if volume.muted { "text-[#6b6155]" } else { lit })
            } { (art(icon)) }
            span class="w-16 font-mono text-[11px] text-[#cabba0]" { (name) }
            input type="range" aria-label=(name) min="0" max="1" step="0.05" value=(n(volume.heard())) data-input=(slide) class={
                "h-1 flex-1 cursor-pointer " (if music { "accent-[#d4a054]" } else { "accent-[#5fd2a0]" })
            };
            span class="w-7 text-right font-mono text-xs text-[#8a8074]" {
                @if volume.muted { "—" } @else { ((volume.at * 100.0).round() as i32) }
            }
        }
    }
}

const PLAIN: &str = "rounded-lg border border-[#d4a054]/30 bg-black/30 px-3 py-2 pointer-coarse:min-h-11 font-mono text-xs text-[#cabba0] transition-colors hover:bg-white/5";

fn controls() -> [(&'static str, &'static str); 6] {
    let t = use_t(NS);
    [
        (t.s("menu-ctl-move", "Move"), "A/D · ←/→"),
        (t.s("menu-ctl-jump", "Jump"), "Space / K"),
        (t.s("menu-ctl-dash", "Dash"), "Shift / J"),
        (t.s("menu-ctl-use", "Interact"), "E"),
        (t.s("menu-ctl-drop", "Drop down"), "S / ↓"),
        (t.s("menu-ctl-menu", "Menu"), "M / Esc"),
    ]
}

fn pause(haw: &Haw) -> Html {
    let t = use_t(NS);
    let run = &haw.sim.save;
    let meta = haw.sim.meta;
    html! {
        div class="app-safe-pad absolute inset-0 z-30 flex items-center-safe justify-center-safe overflow-y-auto bg-black/85 backdrop-blur-sm" role="dialog" aria-modal="true" aria-label=(t.s("menu-paused", "Paused")) data-key="pause" {
            div class="w-[26rem] max-w-[92vw] rounded-xl border border-[#2a2520] bg-[#0d0a10] p-6 shadow-2xl" {
                h2 class="mb-1 text-center text-lg font-bold tracking-wide text-[#f0c674]" { "The House Always Wins" }
                p class="mb-5 text-center font-mono text-[10px] tracking-[0.3em] text-[#8a8074] uppercase" { (t.s("menu-paused", "Paused")) }
                div class="mb-5" {
                    div class="mb-2 font-mono text-[10px] tracking-widest text-[#a8821e] uppercase" { (t.s("menu-objectives", "Objectives")) }
                    ul class="max-h-44 space-y-1 overflow-y-auto pr-1" {
                        @for objective in WORDS.objectives.0 {
                            @let done = quests::done(&objective.id, run);
                            li class={ "flex items-start gap-2 text-xs leading-snug " (if done { "text-[#5fd2a0]/70 line-through" } else { "text-[#cabba0]" }) } {
                                span class="mt-0.5 shrink-0" {
                                    @if done { (art(&ART.check)) }
                                    @else { span class="inline-block h-3 w-3 rounded-full border border-[#6b6155]" {} }
                                }
                                (objective.text)
                            }
                        }
                    }
                }
                div class="mb-4" {
                    div class="mb-2 font-mono text-[10px] tracking-widest text-[#a8821e] uppercase" { (t.s("menu-settings", "Settings")) }
                    (sound_row(haw, true))
                    (sound_row(haw, false))
                }
                @if meta.cleared {
                    div class="mb-3 text-center" {
                        @if meta.slot == Slot::NgPlus { p class="mb-1 font-mono text-[10px] text-[#a89a7a]" { (rule_label(meta.rule)) } }
                        button type="button" data-do=(act(&Msg::SwitchSlot)) class="rounded border border-[#d4a054]/30 px-3 py-1.5 pointer-coarse:min-h-11 font-mono text-xs text-[#f0c674] hover:bg-[#d4a054]/10" {
                            @if meta.slot == Slot::NgPlus { (use_t("f-worlds").s("ng-to-classic", "Switch to classic save")) }
                            @else { (use_t("f-worlds").s("ng-to-ngplus", "Switch to New Game+ save")) }
                        }
                    }
                }
                div class="mb-5 grid grid-cols-2 gap-x-4 pointer-coarse:hidden gap-y-1 font-mono text-[11px] text-[#8a8074]" {
                    @for (name, keys) in controls() { div { (name) " — " (keys) } }
                }
                div class="flex flex-wrap gap-2" {
                    button type="button" data-do=(act(&Msg::Pause(false))) class="flex-1 rounded-lg border border-[#d4a054]/30 bg-[#d4a054]/10 py-2 pointer-coarse:min-h-11 font-mono text-sm text-[#f0c674] transition-colors hover:bg-[#d4a054]/20" {
                        (t.s("menu-resume", "Resume")) span class="pointer-coarse:hidden" { " [M]" }
                    }
                    button type="button" data-do=(act(&Msg::MainMenu)) class=(PLAIN) { (t.s("menu-main-menu", "Main menu")) }
                    button type="button" data-do=(act(&Msg::Abandon)) class="rounded-lg border border-[#c0392b]/30 bg-[#c0392b]/10 px-3 py-2 pointer-coarse:min-h-11 font-mono text-xs text-[#e0604f] transition-colors hover:bg-[#c0392b]/20" {
                        (t.s("menu-abandon", "Abandon Run"))
                    }
                }
            }
        }
    }
}

fn menu_button(msg: &Msg, id: &str, item: &str, class: &str, label: &str, popup: bool) -> Html {
    html! {
        button type="button" data-haw-item=(item) data-haw-id=(id) data-do=(act(msg)) class=(class) aria-haspopup=[popup.then_some("dialog")] data-key=(id) {
            span class="haw-btn__glow" aria-hidden="true" {}
            (label)
        }
    }
}

fn menu(haw: &Haw) -> Html {
    let t = use_t(NS);
    let saves = use_t("haw-saves");
    let has_save = haw.sim.save.intro_seen;
    let balance = 1_000_000.0 + haw.sim.save.debt + haw.accrued;
    let music =
        if haw.music.muted { t.s("menu-unmute-music", "Unmute music") } else { t.s("menu-mute-music", "Mute music") };
    let sound = if haw.sound.muted {
        t.s("menu-unmute-sfx", "Unmute sound effects")
    } else {
        t.s("menu-mute-sfx", "Mute sound effects")
    };
    let status = match haw.sync.status {
        Status::Account => ("account", saves.s("save-status-account", "Saved to your account")),
        Status::Pending => ("pending", saves.s("save-status-pending", "Not saved to your account yet")),
        Status::Guest => ("guest", saves.s("save-status-device", "Saved on this device")),
    };
    html! {
        div class="haw-menu" data-key="menu" {
            div class="haw-stage" {
                (art(&ART.menu))
                div class="haw-sound" inert[haw.help] {
                    button type="button" class="haw-btn haw-btn--ghost" data-muted=(haw.music.muted) aria-pressed=(haw.music.muted) aria-label=(music) data-do=(act(&Msg::Music)) {
                        span class="haw-btn__glow" aria-hidden="true" {}
                        (art(if haw.music.muted { &ART.music_off } else { &ART.music }))
                    }
                    button type="button" class="haw-btn haw-btn--ghost" data-muted=(haw.sound.muted) aria-pressed=(haw.sound.muted) aria-label=(sound) data-do=(act(&Msg::Sound)) {
                        span class="haw-btn__glow" aria-hidden="true" {}
                        (art(if haw.sound.muted { &ART.sound_off } else { &ART.sound }))
                    }
                }
                div class="haw-content app-screen" inert[haw.help] {
                    h1 class="haw-logo haw-in" style="--haw-d:80" {
                        img class="haw-logo__img" src="/images/games/logos/house-always-wins.svg" alt=(t.s("main-logo-alt", "House Always Wins")) width="1120" height="415" draggable="false";
                        span class="haw-logo__shine" aria-hidden="true" {}
                    }
                    p class="haw-tagline haw-in" style="--haw-d:200" { (t.s("main-tagline", "Explore the abandoned Mirage Royale and outwit The House.")) }
                    div class="haw-marker haw-in" style="--haw-d:420" aria-hidden="true" {
                        span class="haw-marker__tape" {}
                        p { (t.s("main-marker-no", "Marker No. 0777")) }
                        p { (t.s("main-marker-due", "Balance due")) }
                        p class="haw-marker__amt" { span data-key=(n(balance)) { "$" (number(balance)) } }
                        p class="haw-marker__fine" { (t.s("main-marker-interest", "Interest compounds nightly")) }
                    }
                    nav class="haw-nav" aria-label=(t.s("main-nav-aria", "Main menu")) {
                        div class="haw-in" style="--haw-d:300" {
                            @let (id, label) = if has_save { ("continue", t.s("main-continue", "Continue")) } else { ("play", t.s("main-play", "Play")) };
                            (menu_button(&Msg::Play, id, "primary", "haw-btn haw-btn--primary", label, false))
                        }
                        div class="haw-nav__row haw-in" data-two=(has_save) style="--haw-d:380" {
                            @if has_save { (menu_button(&Msg::NewRun, "new", "new", "haw-btn", t.s("main-new-game", "New game"), false)) }
                            (menu_button(&Msg::Help(true), "help", "help", "haw-btn", t.s("main-how-to-play", "How to play"), true))
                        }
                        div class="haw-in" style="--haw-d:460" {
                            a href="/games" data-haw-item="quit" data-haw-id="quit" class="haw-btn haw-btn--ghost haw-btn--danger" {
                                span class="haw-btn__glow" aria-hidden="true" {}
                                (t.s("main-quit", "Quit"))
                            }
                        }
                        p class="haw-hint" { (t.s("main-keys-hint", "↑ ↓ to choose · Enter to select")) }
                        @if has_save {
                            p class="haw-hint" role="status" data-haw-save-status=(status.0) { (status.1) }
                        }
                    }
                }
                @if haw.help {
                    section class="haw-panel" aria-labelledby="haw-help-title" data-key="help" {
                        div class="haw-card" {
                            h2 id="haw-help-title" { (t.s("main-help-title", "How to play")) }
                            p { (t.s("main-help-goal", "Explore the Mirage Royale, collect chips to pay down your debt, recover three Vault Keys and face The House.")) }
                            dl data-keys-only="" {
                                @for (name, keys) in controls() { dt { (name) } dd { (keys) } }
                            }
                            p data-touch-only="" { (t.s("main-help-touch", "Use the on-screen pad to move, jump, dash and interact.")) }
                            button type="button" class="haw-btn haw-btn--primary" data-do=(act(&Msg::Help(false))) {
                                span class="haw-btn__glow" aria-hidden="true" {}
                                (t.s("main-help-back", "Back"))
                            }
                        }
                    }
                }
            }
        }
    }
}

fn card(card: Card, held: bool, at: Option<usize>, pick: bool) -> Html {
    let ink = if SUIT_RED[usize::from(card.suit % 4)] { "text-[#b3261e]" } else { "text-[#16181d]" };
    let suit = SUITS[usize::from(card.suit % 4)];
    let rank = rank_label(card.rank);
    let press = at.filter(|_| pick).map(|i| act(&Msg::Hold(i)));
    html! {
        button type="button" data-do=[press] disabled[!pick] aria-pressed=[pick.then_some(held)] aria-label={ (rank) (suit) } class={
            "relative flex h-24 w-16 flex-col justify-between rounded-md border bg-[#f4efe4] p-1.5 shadow-md transition-transform "
            (if pick { "cursor-pointer hover:-translate-y-1 " } else { "cursor-default " })
            (if held { "-translate-y-2 border-[#d4a054] ring-2 ring-[#d4a054]" } else { "border-neutral-400" })
        } {
            span class={ "text-left font-mono text-sm leading-none font-bold " (ink) } { (rank) br; (suit) }
            span class={ "text-center text-2xl leading-none " (ink) } { (suit) }
            span class={ "rotate-180 text-left font-mono text-sm leading-none font-bold " (ink) } { (rank) br; (suit) }
            @if held { span class="absolute -top-5 left-1/2 -translate-x-1/2 font-mono text-[9px] tracking-widest text-[#d4a054]" { "HELD" } }
            @if let Some(i) = at.filter(|_| pick) {
                span class="absolute -bottom-5 left-1/2 -translate-x-1/2 font-mono text-[9px] text-[#8a8074]" { "[" (i + 1) "]" }
            }
        }
    }
}

fn card_back() -> Html {
    html! {
        div class="flex h-24 w-16 items-center justify-center rounded-md border border-[#3a2c1e] bg-[#1a1322] shadow-md" {
            div class="h-[84%] w-[80%] rounded border border-[#7a5e2a]/40 bg-[repeating-linear-gradient(45deg,#241a2e_0,#241a2e_4px,#1a1322_4px,#1a1322_8px)]" {}
        }
    }
}

fn poker(haw: &Haw, table: &Table) -> Html {
    let run = &haw.sim.save;
    let label = "font-mono text-[10px] tracking-widest text-[#8a8074] uppercase";
    let gold = "rounded-lg border border-[#d4a054]/40 bg-[#d4a054]/10 px-4 py-2 pointer-coarse:min-h-11 font-mono text-sm text-[#f0c674] transition-colors hover:bg-[#d4a054]/20";
    let tint = match table.outcome {
        Some(Outcome::Win) => "#5fd2a0",
        Some(Outcome::Lose) => "#e0604f",
        _ => "#d4a054",
    };
    html! {
        div class="absolute inset-0 z-40 flex items-center-safe justify-center-safe overflow-y-auto bg-black/88 backdrop-blur-sm" data-key="poker" {
            div class="w-[40rem] max-w-[94vw] rounded-2xl border border-[#2a2520] bg-[#0d0a10] p-6 shadow-2xl" {
                div class="mb-4 flex items-center justify-between" {
                    div {
                        h2 class="font-bold tracking-wide text-[#f0c674]" { "Marlow's Table — Five-Card Draw" }
                        p class=(label) { "Heads-up vs the House" }
                    }
                    div class="flex items-center gap-4 font-mono text-xs" {
                        span class="text-[#e7c95a]" { "Chips " (n(run.chips)) }
                        span class=(if run.debt > 0.0 { "text-[#e0604f]" } else { "text-[#777]" }) { "Tab " (n(run.debt)) }
                        button type="button" data-do=(act(&Msg::Leave)) aria-label="Close" class="inline-flex size-8 items-center justify-center text-[#8a8074] hover:text-[#cabba0] pointer-coarse:size-11" {
                            span aria-hidden="true" { "✕" }
                        }
                    }
                }
                div class={ "mb-2 " (label) } { "The House" }
                div class="mb-4 flex justify-center gap-2" {
                    @if table.phase == Phase::Showdown {
                        @for c in &table.ai { (card(*c, false, None, false)) }
                    } @else {
                        @for _ in 0..5 { (card_back()) }
                    }
                }
                div class={ "mb-6 mt-6 " (label) } {
                    "You " @if table.phase == Phase::Draw { "— click cards to HOLD, then Draw" }
                }
                div class="mb-2 flex min-h-[7rem] justify-center gap-2" {
                    @if table.player.is_empty() {
                        div class="flex items-center font-mono text-sm text-[#8a8074]" { "Pick a stake to deal." }
                    } @else {
                        @for (i, c) in table.player.iter().enumerate() {
                            (card(*c, table.hold.get(i) == Some(&true), Some(i), table.phase == Phase::Draw))
                        }
                    }
                }
                div class="mt-4 min-h-[3rem]" {
                    @match table.phase {
                        Phase::Stake => div class="flex flex-col items-center gap-2" data-key="stake" {
                            p class="font-mono text-xs text-[#cabba0]" { "Wager against your tab. Win and it shrinks; lose and it grows." }
                            div class="flex gap-2" {
                                @for (i, stake) in STAKES.iter().enumerate() {
                                    button type="button" data-key={ "stake" (i) } data-do=(act(&Msg::Deal(i))) class=(gold) {
                                        "Stake " (n(*stake)) " " span class="text-[#8a8074]" { "[" (i + 1) "]" }
                                    }
                                }
                            }
                        },
                        Phase::Draw => div class="flex justify-center" data-key="draw" {
                            button type="button" data-do=(act(&Msg::Draw)) class="rounded-lg border border-[#5fd2a0]/40 bg-[#5fd2a0]/10 px-6 py-2 pointer-coarse:min-h-11 font-mono text-sm text-[#5fd2a0] transition-colors hover:bg-[#5fd2a0]/20" {
                                "Draw & Show [Enter]"
                            }
                        },
                        Phase::Showdown => div class="flex flex-col items-center gap-2" data-key="showdown" role="status" {
                            div class="flex items-center gap-3 font-mono text-sm" {
                                span class="text-[#8a8074]" { (hand_name(table.player_rank)) " vs " (hand_name(table.ai_rank)) }
                            }
                            div class="text-lg font-bold tracking-wide" style={ "color:" (tint) } {
                                @match table.outcome {
                                    Some(Outcome::Win) => "YOU WIN",
                                    Some(Outcome::Lose) => "HOUSE WINS",
                                    _ => "PUSH",
                                }
                            }
                            div class="font-mono text-xs text-[#cabba0]" { (table.message) }
                            div class="mt-1 flex gap-2" {
                                button type="button" data-key="again" data-do=(act(&Msg::Again)) class=(gold) { "Deal Again [Enter]" }
                                button type="button" data-key="leave" data-do=(act(&Msg::Leave)) class="rounded-lg border border-white/10 bg-white/5 px-4 py-1.5 pointer-coarse:min-h-11 font-mono text-sm text-[#cabba0] hover:bg-white/10" { "Leave Table [Esc]" }
                            }
                        },
                    }
                }
                div class="mt-3 text-center font-mono text-[9px] text-[#3a342c]" { "A♠ The cards don't care who's desperate." }
            }
        }
    }
}

fn ending_over(haw: &Haw, id: &str) -> Html {
    let Some(ending) = WORDS.endings.get(id).or_else(|| WORDS.endings.get("refuse")) else { return html! {} };
    let deaths = haw.sim.save.deaths;
    let worlds = use_t("f-worlds");
    let gold = "rounded-lg border border-[#d4a054]/40 bg-[#d4a054]/10 px-6 py-2.5 pointer-coarse:min-h-11 font-mono text-sm tracking-wide text-[#f0c674] transition-colors hover:bg-[#d4a054]/20";
    html! {
        // Not modal: the keyboard is not put on "Spin Again", where a second Enter would throw the run away.
        div class="app-safe-pad absolute inset-0 z-40 flex items-center-safe justify-center-safe overflow-y-auto bg-black/92 backdrop-blur-sm" role="dialog" aria-labelledby="haw-ending" data-key="ending" {
            div class="max-w-lg px-8 text-center" {
                h1 id="haw-ending" class="mb-6 text-3xl font-bold tracking-tight" style={ "color:" (ending.accent) } { (ending.title) }
                p class="mb-8 text-sm leading-relaxed text-[#cabba0]" { (ending.body) }
                div class="mb-6 font-mono text-[11px] tracking-widest text-[#8a8074]" {
                    "RUN COMPLETE · " (n(deaths)) " BUST" @if deaths != 1.0 { "S" }
                }
                @if CLEAR_ENDINGS.contains(&id) {
                    div class="mb-4" {
                        p class="mb-2 text-xs text-[#cabba0]" { (worlds.s("ng-offer", "The House shuffles the floor and changes one rule. Same casino, different luck.")) }
                        button type="button" data-do=(act(&Msg::NewGamePlus)) class=(gold) { (worlds.s("ng-start", "New Game+")) }
                    }
                }
                button type="button" data-do=(act(&Msg::SpinAgain)) class=(gold) { "Spin Again" }
            }
        }
    }
}

/// `useConfirm`'s dialog.
fn ask(haw: &Haw, question: Question) -> Html {
    let t = use_t(NS);
    let ui = use_t("c-ui");
    let title = t.s("menu-abandon-confirm", "Abandon this run? All progress, keys and chips are lost.");
    let note = (question == Question::NewRun && haw.sync.identity.is_some()).then(|| {
        use_t("haw-saves")
            .s("new-run-account-note", "The run saved on your account is replaced by the empty one, on every device.")
    });
    let button = "rounded-lg border px-4 py-2 pointer-coarse:min-h-11 text-sm";
    html! {
        div class="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4" role="dialog" aria-modal="true" aria-labelledby="haw-ask" data-key="ask" {
            div class="w-full max-w-sm rounded-xl border border-neutral-700 bg-neutral-900 p-5 text-neutral-100 shadow-2xl" {
                h2 id="haw-ask" class="flex items-center gap-2 text-base font-semibold" {
                    span class="text-[#f26d5b]" { (art(&ART.warning)) }
                    (title)
                }
                @if let Some(note) = note { p class="mt-2 text-sm text-neutral-400" { (note) } }
                div class="mt-4 flex justify-end gap-2" {
                    button type="button" data-do=(act(&Msg::Sure(false))) class={ (button) " border-neutral-600" } { (ui.s("cancel", "Cancel")) }
                    button type="button" data-do=(act(&Msg::Sure(true))) class={ (button) " border-transparent bg-[#b3261e] text-white" } { (ui.s("confirm", "Confirm")) }
                }
            }
        }
    }
}

struct Summary {
    headline: String,
    lines: Vec<(&'static str, String)>,
    saved: String,
}

/// `save-summary.ts`.
fn summary(save: &Save, now: f64) -> Summary {
    let t = use_t("haw-saves");
    let f = figures(save);
    let mut lines = vec![
        (t.s("save-summary-chips", "Chips"), n(f.chips)),
        (t.s("save-summary-debt", "Debt"), n(f.debt)),
        (t.s("save-summary-keys", "Vault keys"), [&n(f.keys), " / 3"].concat()),
        (t.s("save-summary-abilities", "Abilities"), [&n(f.abilities), " / 3"].concat()),
    ];
    if f.cycles > 0.0 {
        lines.push((t.s("save-summary-cycles", "New Game+ runs"), n(f.cycles)));
    }
    let rooms = n(f.rooms);
    let headline = if f.slot == Slot::NgPlus {
        t.with("save-summary-rooms-ngplus", "New Game+, rooms visited: {{rooms}}", &[("rooms", &rooms)])
    } else {
        t.with("save-summary-rooms", "Rooms visited: {{rooms}}", &[("rooms", &rooms)])
    };
    Summary { headline: headline.into_owned(), lines, saved: dom::ago(f.saved_at, now) }
}

/// `SaveConflictDialog`: it cannot be dismissed, and every way out is a choice.
fn conflict(haw: &Haw, local: &Save, cloud: &Save) -> Html {
    let t = use_t("shared");
    let game = use_t("haw-saves").s("save-game-name", "The House Always Wins");
    let sides = [
        (
            true,
            summary(cloud, haw.clock),
            &ART.account,
            t.s("save-conflict-cloud", "On your account"),
            t.s("save-conflict-cloud-note", "Follows you to every device."),
        ),
        (
            false,
            summary(local, haw.clock),
            &ART.device,
            t.s("save-conflict-local", "On this device"),
            t.s("save-conflict-local-note", "Played here, signed out or offline."),
        ),
    ];
    let saved = t.s("save-conflict-saved", "Last saved");
    let keep = "w-full rounded-lg bg-[#6ea8d9] px-3 py-2 pointer-coarse:min-h-11 text-sm font-semibold text-[#06121c]";
    let muted = "text-[#9a9ba4]";
    let row = |label: &str, value: &str| {
        html! {
            div class="flex items-baseline justify-between gap-2" {
                dt class="min-w-0 text-[#9a9ba4]" { (label) }
                dd class="shrink-0 font-medium tabular-nums" { bdi { (value) } }
            }
        }
    };
    html! {
        div class="fixed inset-0 z-50 flex items-center justify-center bg-black/70" data-key="conflict" {
            div class="flex w-[calc(100dvw-1.5rem)] max-w-2xl max-h-[calc(100dvh-1.5rem)] flex-col overflow-hidden rounded-2xl border border-[#3a3b42] bg-[#27282c] text-[#e8e8ec] shadow-2xl" role="dialog" aria-modal="true" aria-labelledby="haw-two" {
                div class="shrink-0 p-4 pb-3 sm:p-6 sm:pb-4" {
                    h2 id="haw-two" class="text-base font-semibold sm:text-xl" { (t.s("save-conflict-title", "You have two saves")) }
                    p class="mt-2 text-xs leading-relaxed sm:text-sm text-[#9a9ba4]" {
                        (t.with("save-conflict-text-named", "This device and your account each hold a different {{game}} save, and neither one contains the other — you played in both places. Pick the one to keep. The other is replaced and cannot be recovered.", &[("game", &game)]))
                    }
                }
                div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4 sm:px-6 sm:pb-6" {
                    @if haw.wide {
                        div class="grid grid-cols-2 gap-3" {
                            @for (account, summary, icon, title, note) in &sides {
                                div class="flex flex-col gap-2 rounded-xl border border-[#3a3b42] bg-[#202124] p-3 sm:gap-3 sm:p-4" {
                                    div class="flex items-center gap-2" {
                                        span class="text-[#6ea8d9]" { (art(icon)) }
                                        span class="text-sm font-semibold" { (title) }
                                    }
                                    p class="text-xl font-semibold tabular-nums break-words sm:text-2xl" { bdi { (summary.headline) } }
                                    dl class="flex flex-col gap-1 text-xs sm:text-sm" {
                                        @for (label, value) in &summary.lines { (row(label, value)) }
                                        (row(saved, &summary.saved))
                                    }
                                    p class="text-xs text-[#9a9ba4]" { (note) }
                                    button type="button" data-do=(act(&Msg::Keep(*account))) class={ "mt-auto " (keep) } { (t.s("save-conflict-keep", "Keep this one")) }
                                }
                            }
                        }
                    } @else {
                        div class="rounded-xl border border-[#3a3b42] bg-[#202124] p-3" {
                            table class="w-full border-collapse" {
                                thead {
                                    tr {
                                        td {}
                                        @for (_, _, _, title, _) in &sides { th scope="col" class="pb-2 text-end text-xs font-semibold align-bottom" { (title) } }
                                    }
                                }
                                tbody {
                                    tr {
                                        th scope="row" class={ "py-0.5 text-start text-xs font-normal " (muted) } { (t.s("save-conflict-progress", "Progress")) }
                                        @for (_, summary, ..) in &sides { td class="py-0.5 text-end text-xs font-semibold tabular-nums" { bdi { (summary.headline) } } }
                                    }
                                    @for i in 0..sides[0].1.lines.len().max(sides[1].1.lines.len()) {
                                        @let label = sides[0].1.lines.get(i).or_else(|| sides[1].1.lines.get(i)).map_or("", |line| line.0);
                                        tr {
                                            th scope="row" class={ "py-0.5 text-start text-xs font-normal " (muted) } { (label) }
                                            @for (_, summary, ..) in &sides {
                                                td class="py-0.5 text-end text-xs font-medium tabular-nums" { bdi { (summary.lines.get(i).map_or("—", |line| &line.1)) } }
                                            }
                                        }
                                    }
                                    tr {
                                        th scope="row" class={ "py-0.5 text-start text-xs font-normal " (muted) } { (saved) }
                                        @for (_, summary, ..) in &sides { td class="py-0.5 text-end text-xs font-medium tabular-nums" { (summary.saved) } }
                                    }
                                }
                            }
                            div class="mt-2.5 grid grid-cols-2 gap-2" {
                                @for (account, _, _, title, _) in &sides {
                                    button type="button" data-do=(act(&Msg::Keep(*account))) class=(keep)
                                        aria-label=(t.with("save-conflict-keep-named", "Keep the save {{which}}", &[("which", title)])) { (title) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
