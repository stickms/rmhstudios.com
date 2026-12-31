//! What several of these screens share: the dusk, the wait, the seed to copy, the dialogs and the icons.

use kit::{Html, T, act, html, use_t};

use super::{Local, Msg, press};

/// `components/ui/button`, variant `default`, size `sm`.
pub const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-site border border-site-border bg-site-surface px-4 h-9 pointer-coarse:h-11 text-sm font-medium text-site-text hover:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-45";
/// Variant `ghost`, size `xs`.
pub const GHOST: &str = "relative inline-flex shrink-0 items-center justify-center gap-1 whitespace-nowrap rounded-site border border-transparent px-2 h-7 pointer-coarse:h-11 text-xs font-medium text-site-text hover:bg-site-bg-subtle";
/// `components/ui/input`.
pub const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text placeholder:text-site-text-muted";

pub const BOOK_OPEN: &str = "M12 7v14M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z";
pub const SHARE: &str = "M21 5a3 3 0 1 1-6 0 3 3 0 0 1 6 0M9 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0M21 19a3 3 0 1 1-6 0 3 3 0 0 1 6 0M8.59 13.51l6.83 3.98M15.41 6.51l-6.82 3.98";
pub const FLAG: &str = "M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1zM4 22v-7";
pub const TRASH: &str =
    "M3 6h18M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2M10 11v6M14 11v6";
const CROSS: &str = "M18 6 6 18M6 6l12 12";

pub fn icon(path: &str, class: &str) -> Html {
    html! {
        svg class=(class) viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false" {
            path d=(path) {}
        }
    }
}

/// Hand-placed petals: left %, width px, seconds, delay, drift px, rest vh, hue.
const PETALS: [[i16; 7]; 10] = [
    [6, 14, 26, -4, 60, 18, 0],
    [17, 10, 31, -19, -40, 62, 1],
    [29, 16, 28, -11, 80, 36, 0],
    [41, 9, 34, -26, -55, 78, 2],
    [53, 13, 27, -8, 50, 24, 1],
    [64, 11, 33, -22, -70, 55, 0],
    [74, 15, 29, -15, 45, 70, 2],
    [83, 10, 35, -30, -35, 12, 1],
    [92, 13, 30, -2, -60, 44, 0],
    [47, 12, 32, -17, 70, 88, 2],
];

/// `DuskBackdrop.tsx`. Decoration only.
pub fn backdrop(verses: bool, t: &T) -> Html {
    html! {
        div class="vc-backdrop" aria-hidden="true" {
            div class="vc-backdrop__stars" {}
            div class="vc-moon" {}
            div class="vc-petals" {
                @for [x, size, dur, delay, drift, rest, hue] in PETALS {
                    span class={ "vc-petal vc-petal--" (hue) }
                        style={ "left:" (x) "%;width:" (size) "px;height:" (kit::js::short(f64::from(size) * 1.25))
                            "px;--dur:" (dur) "s;--delay:" (delay) "s;--drift:" (drift) "px;--rest:" (rest) "vh" } {}
                }
            }
            @if verses {
                p class="vc-verse vc-verse--a" { (t.s("verse-poem-for-you", "a poem for you")) }
                p class="vc-verse vc-verse--b" { (t.s("verse-once-upon-a-spring", "once upon a spring")) }
                p class="vc-verse vc-verse--c" { (t.s("verse-the-page-remembers", "the page remembers")) }
            }
            svg class="vc-hill" viewBox="0 0 400 120" preserveAspectRatio="xMaxYMax slice" focusable="false" {
                path d="M0 120V84C40 74 78 70 118 76C150 81 168 72 200 66C236 60 268 70 306 78C342 86 372 78 400 70V120Z" {}
                g class="vc-figures" {
                    g transform="translate(290 17)" {
                        circle cx="0" cy="0" r="5.4" {}
                        path d="M-9 9.5Q0 5.500 9 9.500L10.500 38H-10.500Z" {}
                        path d="M-8.500 38H-0.800V62H-7ZM0.800 38H8.500L7 62H0.800Z" {}
                        path d="M9 12L17 29" class="vc-arm" {}
                    }
                    g transform="translate(309 24)" {
                        circle cx="0" cy="0" r="4.900" {}
                        path d="M-5.500 -1Q-8.500 12 -5.500 21H5.500Q8.500 12 5.500 -1Z" {}
                        path d="M-6 8.500Q0 5 6 8.500L13 46H-13Z" {}
                        path d="M-4 46H-1.500V56H-4ZM1.500 46H4V56H1.500Z" {}
                        path d="M-6 12L-14 28" class="vc-arm" {}
                    }
                }
            }
            div class="vc-grain" {}
            div class="vc-backdrop__vignette" {}
        }
    }
}

/// `GeneratingState.tsx`: the lines are gone through once, and the last stays.
pub fn generating(title: &str, note: &str, steps: &[&str], step: usize) -> Html {
    let at = step.min(steps.len().saturating_sub(1));
    html! {
        div class="flex flex-col items-center justify-center gap-5 px-8 text-center min-h-[100dvh]" data-key="generating"
            role="status" {
            div class="text-3xl animate-pulse motion-reduce:animate-none" style="color:#c4a35a" aria-hidden="true" { "✦" }
            h2 class="text-2xl tracking-wide" style="font-family:var(--font-cinzel, serif);color:#e8e0d0" { (title) }
            div class="h-6 relative w-full max-w-sm" {
                p class="absolute inset-x-0 text-sm italic" style="color:#a89888" data-key={ "step-" (at) } {
                    (steps.get(at).copied().unwrap_or_default())
                }
            }
            div class="w-full max-w-xs h-1.5 rounded-full overflow-hidden" style="background-color:rgba(196,163,90,0.12)" {
                div class="h-full w-full rounded-full animate-pulse motion-reduce:animate-none"
                    style="background:linear-gradient(90deg, transparent, #c4a35a, transparent)" {}
            }
            p class="text-xs max-w-xs" style="color:#6f6657" { (note) }
        }
    }
}

/// `ShareSeed.tsx`.
pub fn share_seed(local: &Local, seed: &str, compact: bool) -> Html {
    let size = if compact {
        "padding:4px 8px;font-size:11px;min-height:32px"
    } else {
        "padding:8px 14px;font-size:14px;min-height:44px"
    };
    html! {
        button type="button" data-do=(press(Msg::Copy(seed.to_owned())))
            class="relative inline-flex items-center gap-1.5 rounded transition-transform active:scale-95"
            style={ "background-color:rgba(196,163,90,0.12);border:1px solid rgba(196,163,90,0.3);color:#e8e0d0;" (size) }
            title="Copy seed to share this version" {
            span aria-hidden="true" style="color:#c4a35a" { "⧉" }
            span class="font-mono tracking-tight" { (seed) }
            span role="status" {
                @if local.copied {
                    span class="absolute left-1/2 -translate-x-1/2 -top-7 px-2 py-1 rounded text-xs whitespace-nowrap"
                        style="background-color:#2a2233;border:1px solid rgba(196,163,90,0.4);color:#e8e0d0" { "copied ✓" }
                }
            }
        }
    }
}

/// A dialog as `components/ui/dialog` draws it: the scrim closes it, and so does Escape ([`super::key`]).
pub fn dialog(key: &str, title: &str, help: &str, close: Msg, body: Html) -> Html {
    let close = act(&crate::ui::Msg::Menu(close));
    let ui = use_t("c-ui");
    let id = ["vc-dialog-", key].concat();
    html! {
        div data-key=(key) {
            div class="glass-scrim fixed inset-0 z-50" data-do=(close) {}
            div role="dialog" aria-modal="true" aria-labelledby=(id)
                class="surface-overlay fixed left-1/2 top-1/2 z-50 grid max-h-[calc(100dvh-2rem)] w-[calc(100dvw-2rem)] max-w-lg -translate-x-1/2 -translate-y-1/2 gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:gap-6 sm:p-6" {
                div class="flex flex-col gap-1.5 pe-10" {
                    h2 class="text-lg font-semibold" id=(id) { (title) }
                    @if !help.is_empty() { p class="text-sm text-site-text-muted" { (help) } }
                }
                (body)
                button type="button" data-do=(close) aria-label=(ui.s("close", "Close"))
                    class="absolute end-3 top-2.5 inline-flex size-11 items-center justify-center rounded-site text-site-text-muted hover:bg-site-bg-subtle hover:text-site-text sm:top-3" {
                    (icon(CROSS, "h-4 w-4"))
                }
            }
        }
    }
}

/// The one message on show, as the site's toasts.
pub fn toast(local: &Local) -> Html {
    html! {
        div class="fixed inset-x-4 bottom-4 z-[60] flex justify-center pointer-events-none" role="status" data-key="toast" {
            @if let Some(toast) = &local.toast {
                p class={ "surface-overlay rounded-site px-4 py-3 text-sm "
                    (if toast.bad { "text-site-danger" } else { "text-site-text" }) } { (toast.text) }
            }
        }
    }
}
