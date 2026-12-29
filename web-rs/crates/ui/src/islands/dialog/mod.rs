//! The modal dialog (`components/ui/dialog.tsx`, with the layer rules of `overlay-layers.ts`), for islands and behaviours:
//! [`Dialog::open`] takes its body as html, [`Dialog::view`] mounts a Leptos view in it, and `<DialogView open=..>` does
//! that from a signal. It is a `div`, not `<dialog>.showModal()`: the site's CSS needs the elements React makes, and
//! the top layer would cover the toasts.

use leptos::prelude::*;

#[cfg(feature = "hydrate")]
mod open;
#[cfg(feature = "hydrate")]
pub use open::{Dialog, tabbables};

macro_rules! content {
    ($size:literal) => {
        concat!(
            "surface-overlay fixed left-1/2 top-1/2 z-50 grid ",
            "max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-var(--site-page-gutter)-var(--site-page-gutter))] ",
            "w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] -translate-x-1/2 -translate-y-1/2 ",
            $size
        )
    };
}

/// Content classes, merged as React's `cn()` merges them (`max-w-sm` and so on, the caller's `className`).
pub const LG: &str = concat!(
    "surface-overlay fixed left-1/2 top-1/2 z-50 grid ",
    "max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-var(--site-page-gutter)-var(--site-page-gutter))] ",
    "w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] max-w-lg -translate-x-1/2 -translate-y-1/2 ",
    "gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6"
);
pub const SM: &str =
    content!("gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-sm");
pub const MD: &str =
    content!("overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-md gap-0");
pub const SM_MD: &str =
    content!("gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 sm:max-w-md");
pub const SM_CENTER: &str =
    content!("overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-sm gap-0 text-center");
pub const XL_FLUSH: &str =
    content!("overflow-y-auto rounded-site text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-xl gap-0 p-0");

pub const HEADER: &str = "flex flex-col gap-2 pr-11 text-left";
pub const FOOTER: &str = "flex flex-col-reverse gap-3 sm:flex-row sm:items-center sm:justify-end sm:gap-4";

const SCRIM: &str = "glass-scrim fixed inset-0 z-50";

#[derive(Clone, Copy)]
pub struct Look {
    pub class: &'static str,
    pub scrim: &'static str,
    /// No `data-slot`, no close button and `data-motion` instead: a surface drawn on the primitive (the shortcuts sheet).
    pub bare: bool,
    pub close: Close,
    /// A full screen on a phone, with a grab handle that drags it away.
    pub fullscreen: bool,
    /// Has `aria-describedby`, naming the body's `data-dialog-description`, as Radix sets it.
    pub described: bool,
    /// Focus the dialog itself on opening, not its first control.
    pub focus_self: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Close {
    Button,
    Hidden,
}

impl Look {
    pub const fn new(class: &'static str) -> Self {
        Self {
            class,
            scrim: SCRIM,
            bare: false,
            close: Close::Button,
            fullscreen: false,
            described: true,
            focus_self: false,
        }
    }
}

/// A dialog an island opens and closes with a signal; `open` turns false when the reader closes it.
#[component]
pub fn DialogView(
    open: RwSignal<bool>,
    /// One of the constants above, or another merged class string.
    class: &'static str,
    children: ChildrenFn,
) -> impl IntoView {
    #[cfg(feature = "hydrate")]
    {
        let current = StoredValue::new_local(None::<Dialog>);
        Effect::new(move |_| {
            if !open.get() {
                if let Some(Some(dialog)) = current.try_update_value(Option::take) {
                    dialog.close();
                }
            } else if current.with_value(Option::is_none) {
                let children = children.clone();
                current.set_value(Dialog::view(Look::new(class), move || children(), move || open.set(false)));
            }
        });
    }
    #[cfg(not(feature = "hydrate"))]
    let _ = (open, class, children);
}
