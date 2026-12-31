//! The run on the screen (`ui/GameStage.tsx`, `Overlays.tsx`, `MobileControls.tsx`, the phone controller): the canvas,
//! and over it what is said in words.

use kit::{Html, act, html, use_t};

use super::menus::portrait;
use super::{Msg, Rift};
use crate::engine::data;

/// The dark square cells of a QR code, as an SVG with its quiet zone.
fn qr(text: &str) -> Option<Html> {
    let code = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).ok()?;
    let size = code.size() + 4;
    let mut path = String::new();
    for y in 0..code.size() {
        for x in 0..code.size() {
            if code.get_module(x, y) {
                path.push_str(&["M", &(x + 2).to_string(), " ", &(y + 2).to_string(), "h1v1h-1z"].concat());
            }
        }
    }
    let size = size.to_string();
    Some(Html::from_already_escaped(
        [
            "<svg viewBox=\"0 0 ",
            &size,
            " ",
            &size,
            "\" width=\"140\" height=\"140\" shape-rendering=\"crispEdges\" role=\"img\" aria-label=\"QR\"><path d=\"",
            &path,
            "\" fill=\"#000\"></path></svg>",
        ]
        .concat(),
    ))
}

impl Rift {
    pub fn stage(&self) -> Html {
        let t = use_t("c-dream-rift");
        let playing = self.playing.as_ref();
        let run = playing.and_then(|p| p.run.as_ref());
        let solo = playing.is_some_and(|p| p.info.solo);
        let coop = playing.is_some_and(|p| p.info.roster.len() > 1);
        html! {
            div class="dr-stage relative h-full w-full overflow-hidden bg-black" {
                canvas data-canvas class="dr-canvas absolute inset-0 h-full w-full" data-jelly-zone="playfield" {}
                @if let Some(run) = run {
                    // The canvas in words.
                    @if let Some(p) = run.world.players.get(run.local_slot) {
                        p class="sr-only" {
                            (t.with("stage-number", "Stage {{stage}}", &[("stage", &(run.stage_index + 1))]))
                            ". " (t.s("lives", "Lives")) " " (kit::number(p.lives))
                            ". " (t.s("menu-help-bomb-term", "Bomb")) " " (kit::number(p.bombs))
                        }
                    }
                } @else {
                    p role="status" class="dr-serif absolute inset-0 flex items-center justify-center text-sm tracking-[0.3em] text-[color:var(--dr-gold-soft)]" {
                        (t.s("entering-rift", "ENTERING THE RIFT…"))
                    }
                }
                @if let Some((title, subtitle)) = run.and_then(|r| r.banner) {
                    div class="pointer-events-none absolute inset-0 z-20 flex items-center justify-center" {
                        div class="dr-banner text-center" role="status" {
                            div class="dr-serif text-3xl font-semibold tracking-[0.18em] text-[color:var(--dr-cream)] [text-shadow:0_2px_14px_rgba(0,0,0,0.95),0_0_22px_rgba(212,64,90,0.35)] md:text-5xl" { (title) }
                            div class="mx-auto mt-2 h-px w-48 dr-rule" {}
                            div class="dr-serif-body mt-2 text-lg italic tracking-[0.28em] text-[color:var(--dr-gold-soft)] md:text-2xl" { (subtitle) }
                        }
                    }
                }
                @if let Some(line) = run.and_then(|r| r.dialogue.as_ref()) {
                    (dialogue(line))
                }
                @if run.is_some_and(|r| r.assist.active) && !coop {
                    p role="status" aria-live="polite" class="pointer-events-none absolute inset-x-0 bottom-2 z-20 px-4 text-center text-[11px] text-[color:var(--dr-cream-dim)]" {
                        (use_t("more-game-assists").s("dream-rift-run-line", "Assists on: this run will not be ranked."))
                    }
                }
                @if coop {
                    p role="status" aria-live="polite" class="pointer-events-none absolute inset-x-0 bottom-2 z-20 px-4 text-center text-[11px] text-[color:var(--dr-cream-dim)]" {
                        (use_t("more-game-assists").s("coop-line", "In co-op only Calm visuals and Colour-safe apply."))
                    }
                }
                @if playing.is_some_and(|p| p.lost.is_some()) {
                    div role="status" class="pointer-events-none absolute inset-x-0 top-3 z-20 mx-auto w-fit rounded-sm border border-[rgba(231,205,140,0.4)] bg-black/70 px-4 py-2 text-sm text-[color:var(--dr-cream)]" {
                        "Connection lost. Reconnecting to your squad…"
                    }
                }
                @if playing.is_some_and(|p| p.paused) { (self.pause()) }
                (self.touch_controls(solo))
                (self.phone())
            }
        }
    }

    fn pause(&self) -> Html {
        let t = use_t("c-dream-rift");
        let p = &self.prefs;
        let slider = |label: &str, value: f64, msg: Msg| {
            html! {
                input aria-label=(label) type="range" min="0" max="1" step="0.05" value=(kit::js::short(value))
                    data-input=(act(&msg)) class="h-6 w-full accent-[color:var(--dr-crimson)]";
            }
        };
        let tick = |label: &str, on: bool, msg: Msg| {
            html! {
                label class="flex min-h-11 items-center justify-between text-[color:var(--dr-cream)]" {
                    (label)
                    input type="checkbox" checked[on] data-change=(act(&msg))
                        class="h-5 w-5 accent-[color:var(--dr-crimson)]";
                }
            }
        };
        html! {
            div class="app-safe-pad absolute inset-0 z-40 flex items-center-safe justify-center-safe overflow-y-auto bg-black/70 backdrop-blur-sm" {
                div class="dr-frame w-72 rounded-sm p-6" role="dialog" aria-modal="true" aria-label=(t.s("paused", "PAUSED")) {
                    h2 class="dr-serif mb-1 text-center text-xl font-semibold tracking-[0.22em] text-[color:var(--dr-gold)]" { (t.s("paused", "PAUSED")) }
                    div class="dr-rule mb-4 mt-2" {}
                    div class="space-y-3 text-sm" {
                        (tick("Music", p.music_on, Msg::MusicOn("$value".into())))
                        (slider(t.s("field-music-volume", "Music volume"), p.music_vol, Msg::MusicVolume("$value".into())))
                        (tick("SFX", p.sfx_on, Msg::SfxOn("$value".into())))
                        (slider(t.s("field-sfx-volume", "Sound effects volume"), p.sfx_vol, Msg::SfxVolume("$value".into())))
                        (tick("Always show hitbox", p.show_hitbox, Msg::Hitbox("$value".into())))
                    }
                    div class="mt-5 flex flex-col gap-2" {
                        button type="button" data-do=(act(&Msg::Resume)) class="dr-plaque dr-plaque-primary rounded-sm py-3 text-sm font-semibold" { (t.s("resume", "Resume")) }
                        button type="button" data-do=(act(&Msg::QuitRun)) class="dr-plaque rounded-sm py-3 text-sm font-semibold" { "Quit to Menu" }
                    }
                }
            }
        }
    }

    /// A stick on the left and three buttons on the right, for a phone. `web` reads the fingers on them.
    fn touch_controls(&self, solo: bool) -> Html {
        let t = use_t("c-dream-rift");
        let (x, y) = self.fx.knob();
        let knob =
            ["transform: translate(calc(-50% + ", &kit::js::short(x), "px), calc(-50% + ", &kit::js::short(y), "px))"]
                .concat();
        let pad = |key: &str, label: &str, class: &str| {
            html! {
                button type="button" data-touch=(key)
                    class={ "dr-serif select-none touch-none rounded-full font-semibold tracking-wider text-[color:var(--dr-cream)] backdrop-blur active:scale-95 transition-transform " (class) } {
                    (label)
                }
            }
        };
        html! {
            div class="app-hud pointer-events-none z-20 select-none md:hidden" {
                @if solo {
                    button type="button" aria-label=(t.s("pause", "Pause")) data-down=(act(&Msg::PauseButton))
                        class="pointer-events-auto absolute right-3 top-14 flex h-11 w-11 touch-none items-center justify-center rounded-full border border-[rgba(231,205,140,0.45)] bg-[rgba(11,7,18,0.55)] text-[color:var(--dr-cream)] active:scale-95" {
                        svg class="h-5 w-5" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" {
                            rect x="14" y="4" width="4" height="16" rx="1" {}
                            rect x="6" y="4" width="4" height="16" rx="1" {}
                        }
                    }
                }
                div data-touch="stick" aria-hidden="true" class="dr-stick pointer-events-auto absolute bottom-22 left-6 h-32 w-32 touch-none rounded-full border border-[rgba(231,205,140,0.3)] bg-[rgba(11,7,18,0.4)]" {
                    div class="absolute left-1/2 top-1/2 h-14 w-14 rounded-full bg-[rgba(231,205,140,0.28)] shadow-lg" style=(knob) {}
                }
                div class="pointer-events-auto absolute bottom-22 right-6 flex flex-col items-end gap-3" {
                    div class="flex items-end gap-3" {
                        (pad("focus", "FOCUS", "h-14 w-14 text-[10px] bg-[rgba(231,205,140,0.22)] border border-[rgba(231,205,140,0.45)]"))
                        (pad("bomb", "BOMB", "h-16 w-16 text-xs bg-[rgba(155,107,255,0.22)] border border-[rgba(184,160,255,0.4)]"))
                    }
                    (pad("shot", "SHOT", "h-20 w-20 text-sm bg-[rgba(212,64,90,0.34)] border border-[rgba(231,205,140,0.5)]"))
                }
            }
        }
    }

    /// The big screen's side of a phone used as a pad (`components/party/PhoneControllerHost.tsx`).
    fn phone(&self) -> Html {
        let t = use_t("f-party");
        let net = &self.net;
        let pads = net.pads.len().to_string();
        html! {
            div class="dr-phone absolute bottom-3 left-3 z-30 max-sm:hidden pointer-coarse:hidden" {
                @if net.pad_open {
                    div class="dr-frame w-56 space-y-2 rounded-sm p-4 text-center text-[color:var(--dr-cream)]" {
                        button type="button" class="ml-auto block h-11 w-11" aria-label=(t.s("host-close", "Close phone controller"))
                            data-do=(act(&Msg::Pad(false))) { "✕" }
                        @if net.pad_failed {
                            p class="text-xs" { (t.s("host-failed", "Could not start a controller session.")) }
                        } @else if let Some(code) = &net.pad_code {
                            @if let Some(picture) = qr(&super::web::absolute(&["/controller/", code].concat())) {
                                div class="mx-auto w-fit rounded-sm bg-white p-2" { (picture) }
                            }
                            p class="font-mono text-lg tracking-widest" { (code) }
                            p class="text-xs text-[color:var(--dr-cream-dim)]" {
                                @if net.pads.is_empty() {
                                    (t.s("host-scan", "Scan with your phone, or open /controller and enter the code."))
                                } @else {
                                    (t.with("host-pads", "{{n}} phone connected", &[("n", &pads)]))
                                }
                            }
                        } @else {
                            p class="text-xs" role="status" { (t.s("host-connecting", "Connecting...")) }
                        }
                    }
                } @else {
                    button type="button" data-do=(act(&Msg::Pad(true))) aria-label=(t.s("host-open", "Phone controller"))
                        class="flex min-h-11 items-center gap-2 rounded-sm border border-[rgba(231,205,140,0.45)] bg-[rgba(11,7,18,0.55)] px-3 text-xs text-[color:var(--dr-cream)]" {
                        svg class="h-5 w-5" aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" {
                            rect width="14" height="20" x="5" y="2" rx="2" ry="2" {}
                            path d="M12 18h.01" {}
                        }
                        (t.s("host-open", "Phone controller"))
                    }
                }
            }
        }
    }
}

fn dialogue(line: &crate::engine::director::Dialogue) -> Html {
    let (url, accent) = match line.char_id {
        Some(id) => (data::character(id).sheet.0.to_owned(), data::character(id).accent.0),
        None => (["/dream-rift/sprites/bosses/", line.boss_sprite, ".png"].concat(), "#d7a0ff"),
    };
    let shadow = "drop-shadow-[0_0_18px_rgba(0,0,0,0.7)]";
    html! {
        button type="button" data-do=(act(&Msg::Advance))
            class="absolute inset-0 z-30 flex w-full cursor-pointer flex-col justify-end text-start" {
            div class="pointer-events-none flex items-end justify-between px-2 md:px-8" {
                @if line.left { (portrait(&url, 170, shadow)) }
                div class="flex-1" {}
                @if !line.left { (portrait(&url, 170, &["-scale-x-100 ", shadow].concat())) }
            }
            div class="dr-frame m-2 mb-6 rounded-sm p-4 backdrop-blur md:mx-16" {
                div class="dr-serif mb-1 text-sm font-semibold tracking-[0.1em]" style={ "color: " (accent) } { (line.speaker) }
                p class="dr-serif-body min-h-[3rem] text-sm leading-relaxed text-[color:var(--dr-cream)] md:text-base" { (line.text) }
                div class="mt-2 flex items-center justify-between text-[11px] text-[color:var(--dr-cream-faint)]" {
                    span class="font-mono" { (line.index + 1) " / " (line.total) }
                    span class="animate-pulse text-[color:var(--dr-gold-soft)]" { "❖ tap / Z to continue" }
                }
            }
        }
    }
}
