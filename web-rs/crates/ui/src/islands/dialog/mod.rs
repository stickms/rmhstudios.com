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
/// `sm:max-w-sm`: full width to the `lg` measure on a phone held sideways, narrow from `sm` up.
pub const SM_WIDE: &str =
    content!("gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-lg sm:max-w-sm");
/// The reminder's: a column that lets its long label be cut off.
pub const SM_REMIND: &str = content!(
    "grid-cols-[minmax(0,1fr)] gap-6 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-lg sm:max-w-sm"
);
/// `mobileFullscreen` with `sm:max-w-lg`: the whole screen on a phone.
pub const SHEET_LG: &str = concat!(
    "surface-overlay fixed z-50 grid w-dvw inset-0 left-0 top-0 h-dvh max-h-none max-w-none translate-x-0 translate-y-0 ",
    "content-start gap-5 overflow-y-auto rounded-none p-5 px-4 pb-[max(1rem,env(safe-area-inset-bottom))] ",
    "pt-[max(1rem,env(safe-area-inset-top))] text-site-text rounded-site sm:inset-auto sm:left-1/2 sm:top-1/2 sm:h-auto ",
    "sm:max-h-[85dvh] sm:w-full sm:max-w-lg sm:-translate-x-1/2 sm:-translate-y-1/2 sm:content-normal sm:gap-6 ",
    "sm:rounded-site sm:p-6"
);
/// A headed list that scrolls under its heading (insights, "Liked by").
pub const LIST_MD: &str = concat!(
    "surface-overlay fixed left-1/2 top-1/2 z-50 w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] ",
    "-translate-x-1/2 -translate-y-1/2 overflow-hidden rounded-site text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-md ",
    "p-0 gap-0 flex flex-col max-h-[80dvh]"
);
pub const SM_LG: &str =
    content!("gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-lg sm:max-w-lg");
/// One picture at full size.
pub const PICTURE: &str =
    content!("gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-4xl");
/// The share sheet: no padding of its own, and it scrolls when the code is open on a short phone.
pub const SHARE: &str =
    content!("overflow-y-auto rounded-site text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-sm p-0 gap-0");
pub const MD: &str =
    content!("overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-md gap-0");
pub const SM_MD: &str =
    content!("gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 sm:max-w-md");
pub const SM_CENTER: &str =
    content!("overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-sm gap-0 text-center");
pub const XL_FLUSH: &str =
    content!("overflow-y-auto rounded-site text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-xl gap-0 p-0");

pub const XL: &str =
    content!("gap-5 overflow-y-auto rounded-site p-5 text-site-text sm:w-full sm:gap-6 sm:p-6 max-w-xl");

pub const SM_FLUSH: &str =
    content!("overflow-y-auto rounded-site text-site-text sm:w-full w-full max-w-sm gap-0 p-0 text-center sm:p-0");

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
