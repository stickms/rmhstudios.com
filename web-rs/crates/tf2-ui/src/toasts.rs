//! Notes that come and go (`components/shared/AppToaster.tsx`).

use kit::{Cx, Html, act, html, use_t};
use serde::Serialize;

use crate::{Icon, icon, icons};

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Success,
    Error,
    Warning,
    Info,
}

impl Tone {
    fn look(self) -> (Icon, &'static str, &'static str) {
        match self {
            Self::Success => (icons::CHECK_CIRCLE_2, "text-app-success", "var(--app-success)"),
            Self::Error => (icons::ALERT_CIRCLE, "text-app-danger", "var(--app-danger)"),
            Self::Warning => (icons::ALERT_TRIANGLE, "text-app-warning", "var(--app-warning)"),
            Self::Info => (icons::INFO, "text-app-info", "var(--app-info)"),
        }
    }
}

/// As many as a phone can show; an older one gives way.
const MOST: usize = 4;

#[derive(Default)]
pub struct Toasts {
    all: Vec<(u32, Tone, String)>,
    last: u32,
}

impl Toasts {
    /// Shows a note. `gone` makes the message that ends it.
    pub fn say<M: 'static>(&mut self, cx: &mut Cx<M>, tone: Tone, text: impl Into<String>, gone: impl Fn(u32) -> M) {
        self.last += 1;
        self.all.push((self.last, tone, text.into()));
        if self.all.len() > MOST {
            self.all.remove(0);
        }
        let ms = if matches!(tone, Tone::Error | Tone::Warning) { 6_000.0 } else { 4_000.0 };
        cx.later(ms, gone(self.last));
    }

    pub fn end(&mut self, id: u32) {
        self.all.retain(|(had, ..)| *had != id);
    }

    /// Always there, so that a screen reader hears the first one.
    pub fn view<M: Serialize>(&self, gone: impl Fn(u32) -> M) -> Html {
        let t = use_t("shared");
        html! {
            div class="pointer-events-none fixed inset-x-0 top-0 z-100 flex flex-col items-center gap-2 px-3 pt-[calc(var(--app-safe-top)+1rem)]"
                role="region" aria-label=(t.s("notifications", "Notifications")) {
                @for (id, tone, text) in &self.all {
                    @let (shape, ink, stripe) = tone.look();
                    @let urgent = matches!(tone, Tone::Error | Tone::Warning);
                    div data-key=(id) role=(if urgent { "alert" } else { "status" })
                        class={ "arrive pointer-events-auto relative flex w-full max-w-[420px] items-center gap-3 rounded-app-sm border border-app-border-bright px-4 py-3 " (ink) }
                        style={ "background-color:var(--app-toast-bg);border-inline-start:4px solid " (stripe) } {
                        (icon(shape, "h-4 w-4 shrink-0"))
                        span class="min-w-0 flex-1 text-sm font-medium break-words text-app-text" { (text) }
                        button type="button" aria-label=(t.s("dismiss", "Dismiss")) data-do=(act(&gone(*id)))
                            class="inline-flex size-9 shrink-0 items-center justify-center rounded-full text-app-text-muted hover:bg-app-surface-hover pointer-coarse:size-11" {
                            (icon(icons::X, "size-4"))
                        }
                    }
                }
            }
        }
    }
}
