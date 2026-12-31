//! What several of these screens share: the seed to copy, the dialogs and the icons.

use kit::{Html, act, html, use_t};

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
