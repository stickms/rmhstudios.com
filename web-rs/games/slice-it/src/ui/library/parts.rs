//! The shared controls as React's `components/ui` draws them, and lucide's icons.

use kit::{Html, act, html};

use super::Msg;
use crate::ui::Msg as Root;

/// A press that does `msg` of the library.
pub fn on(msg: Msg) -> String {
    act(&Root::Library(msg))
}

/// Where a field's text goes in the message it sends.
pub const VALUE: &str = "$value";

macro_rules! icons {
    ($($name:ident = $body:expr;)*) => { $(pub const $name: &str = $body;)* };
}

icons! {
    CHEVRON_RIGHT = r#"<path d="m9 18 6-6-6-6"></path>"#;
    CHEVRON_DOWN = r#"<path d="m6 9 6 6 6-6"></path>"#;
    CHEVRON_UP = r#"<path d="m18 15-6-6-6 6"></path>"#;
    HEART = r#"<path d="M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5"></path>"#;
    IMAGE = r#"<rect width="18" height="18" x="3" y="3" rx="2" ry="2"></rect><circle cx="9" cy="9" r="2"></circle><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"></path>"#;
    LAYERS = r#"<path d="M12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83z"></path><path d="M2 12a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 12"></path><path d="M2 17a1 1 0 0 0 .58.91l8.6 3.91a2 2 0 0 0 1.65 0l8.58-3.9A1 1 0 0 0 22 17"></path>"#;
    LAYOUT_GRID = r#"<rect width="7" height="7" x="3" y="3" rx="1"></rect><rect width="7" height="7" x="14" y="3" rx="1"></rect><rect width="7" height="7" x="14" y="14" rx="1"></rect><rect width="7" height="7" x="3" y="14" rx="1"></rect>"#;
    LOADER = r#"<path d="M21 12a9 9 0 1 1-6.219-8.56"></path>"#;
    PAUSE = r#"<rect x="14" y="3" width="5" height="18" rx="1"></rect><rect x="5" y="3" width="5" height="18" rx="1"></rect>"#;
    PLAY = r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"></path>"#;
    PLUS = r#"<path d="M5 12h14"></path><path d="M12 5v14"></path>"#;
    SEARCH = r#"<path d="m21 21-4.34-4.34"></path><circle cx="11" cy="11" r="8"></circle>"#;
    SHUFFLE = r#"<path d="m18 14 4 4-4 4"></path><path d="m18 2 4 4-4 4"></path><path d="M2 18h1.973a4 4 0 0 0 3.3-1.7l5.454-8.6a4 4 0 0 1 3.3-1.7H22"></path><path d="M2 6h1.972a4 4 0 0 1 3.6 2.2"></path><path d="M22 18h-6.041a4 4 0 0 1-3.3-1.8l-.359-.45"></path>"#;
    SLIDERS = r#"<path d="M10 5H3"></path><path d="M12 19H3"></path><path d="M14 3v4"></path><path d="M16 17v4"></path><path d="M21 12h-9"></path><path d="M21 19h-5"></path><path d="M21 5h-7"></path><path d="M8 10v4"></path><path d="M8 12H3"></path>"#;
    TABLE = r#"<path d="M3 9h18"></path><path d="M9 3v18"></path><rect x="3" y="3" width="18" height="18" rx="2"></rect>"#;
    UPLOAD = r#"<path d="M12 3v12"></path><path d="m17 8-5-5-5 5"></path><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"></path>"#;
    X = r#"<path d="M18 6 6 18"></path><path d="m6 6 12 12"></path>"#;
    SETTINGS = r#"<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"></path><circle cx="12" cy="12" r="3"></circle>"#;
    CHECK = r#"<path d="M20 6 9 17l-5-5"></path>"#;
    IMAGE_PLUS = r#"<path d="M16 5h6"></path><path d="M19 2v6"></path><path d="M21 11.5V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h7.5"></path><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"></path><circle cx="9" cy="9" r="2"></circle>"#;
    FLAG = r#"<path d="M4 22V4a1 1 0 0 1 .4-.8A6 6 0 0 1 8 2c3 0 5 2 7.333 2q2 0 3.067-.8A1 1 0 0 1 20 4v10a1 1 0 0 1-.4.8A6 6 0 0 1 16 16c-3 0-5-2-8-2a6 6 0 0 0-4 1.528"></path>"#;
    STAR = r#"<path d="M11.525 2.295a.53.53 0 0 1 .95 0l2.31 4.679a2.12 2.12 0 0 0 1.595 1.16l5.166.756a.53.53 0 0 1 .294.904l-3.736 3.638a2.12 2.12 0 0 0-.611 1.878l.882 5.14a.53.53 0 0 1-.771.56l-4.618-2.428a2.12 2.12 0 0 0-1.973 0L6.396 21.01a.53.53 0 0 1-.77-.56l.881-5.139a2.12 2.12 0 0 0-.611-1.879L2.16 9.795a.53.53 0 0 1 .294-.906l5.165-.755a2.12 2.12 0 0 0 1.597-1.16z"></path>"#;
    USER = r#"<path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"></path><circle cx="12" cy="7" r="4"></circle>"#;
    MESSAGE = r#"<path d="M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z"></path>"#;
    ARROW_UP = r#"<path d="m5 12 7-7 7 7"></path><path d="M12 19V5"></path>"#;
    ARROW_DOWN = r#"<path d="M12 5v14"></path><path d="m19 12-7 7-7-7"></path>"#;
    ARROW_UP_DOWN = r#"<path d="m21 16-4 4-4-4"></path><path d="M17 20V4"></path><path d="m3 8 4-4 4 4"></path><path d="M7 4v16"></path>"#;
    TRASH = r#"<path d="M10 11v6"></path><path d="M14 11v6"></path><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"></path><path d="M3 6h18"></path><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"></path>"#;
    ALERT = r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"></path><path d="M12 9v4"></path><path d="M12 17h.01"></path>"#;
}

/// A lucide icon, hidden from who cannot see it.
pub fn icon(body: &'static str, class: &str) -> Html {
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            class=(class) aria-hidden="true" { (Html::from_already_escaped_const(body)) }
    }
}

/// What every `Button` has (`button.tsx`), without its radius, border colour, variant and size.
pub const BTN: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger";

/// A `Button`'s classes: the common ones and its own, merged by hand as `cn` would.
pub fn btn(own: &str) -> String {
    [BTN, " ", own].concat()
}

/// `Input`.
pub const INPUT: &str = "flex w-full px-3 text-base sm:text-sm transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

pub fn input_class(own: &str) -> String {
    [INPUT, " ", own].concat()
}

/// `Switch`, as a button that does `msg`.
pub fn switch(checked: bool, msg: Msg, labelled_by: Option<&str>, label: Option<&str>, disabled: bool) -> Html {
    let class = [
        "relative block h-5 w-11 shrink-0 rounded-full transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-['']",
        if checked { " bg-site-accent in-[.site-shell]:bg-site-text" } else { " bg-site-border" },
        if disabled { " cursor-not-allowed opacity-50" } else { " cursor-pointer" },
    ]
    .concat();
    let thumb = [
        "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] in-[.site-shell]:shadow-none motion-reduce:transition-none ",
        if checked { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" },
    ]
    .concat();
    html! {
        span class="inline-flex shrink-0" {
            button type="button" role="switch" aria-checked=(if checked { "true" } else { "false" })
                disabled[disabled] data-slot="switch" data-do=(on(msg)) class=(class)
                aria-labelledby=[labelled_by] aria-label=[label] {
                span aria-hidden="true" class=(thumb) {}
            }
        }
    }
}

/// A dialog with its scrim and its close button (`dialog.tsx`), in the game's tokens. `msg` closes it.
pub fn dialog(key: &str, width: &str, title: &str, close: Msg, close_word: &str, body: Html) -> Html {
    let class = [
        "slice-tokens bg-slice-bg text-slice-text rounded-2xl surface-overlay fixed left-1/2 top-1/2 z-101 -translate-x-1/2 -translate-y-1/2 w-[calc(100%-2rem)] max-h-[85dvh] overflow-y-auto p-6 space-y-4 ",
        width,
    ]
    .concat();
    let close = on(close);
    html! {
        div data-key=(key) {
            div class="glass-scrim fixed inset-0 z-100" data-slot="dialog-overlay" data-do=(close) {}
            div class=(class) role="dialog" aria-modal="true" aria-label=(title) data-slot="dialog-content" {
                div class="flex flex-col gap-2 pe-11 text-start" {
                    h2 class="t-heading text-slice-text font-black" { (title) }
                }
                (body)
                button type="button" class="absolute end-3 top-3 grid size-11 place-items-center rounded-lg text-slice-text-muted hover:text-slice-text"
                    data-do=(close) aria-label=(close_word) {
                    (icon(X, "h-4 w-4"))
                }
            }
        }
    }
}

/// A loading spinner.
pub fn spinner(class: &str) -> Html {
    icon(LOADER, &[class, " animate-spin"].concat())
}
