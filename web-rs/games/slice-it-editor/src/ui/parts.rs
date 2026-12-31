//! What the panels share: the icons' frame, the site's controls in the game's tokens, and the times as written.

use kit::{Html, html, use_t};

/// An icon of `lucide-react`.
pub fn icon(body: &'static str, class: &str) -> Html {
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            class=(class) aria-hidden="true" { (Html::from_already_escaped_const(body)) }
    }
}

/// `Button` (`button.tsx`): what every variant and size has.
const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site \
    border text-sm font-medium disabled:pointer-events-none disabled:opacity-45 ";

pub const DEFAULT: &str = "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle";
pub const PRIMARY: &str = "border-transparent bg-site-accent text-site-accent-fg hover:opacity-88";
pub const DANGER: &str = "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle";

pub const XS: &str = "h-7 gap-1 px-3 text-xs pointer-coarse:h-11";
pub const SM: &str = "h-9 gap-1.5 px-4 pointer-coarse:h-11";
pub const MD: &str = "h-9 px-4 pointer-coarse:h-11";

pub fn button_class(variant: &str, size: &str) -> String {
    [BUTTON, variant, " ", size].concat()
}

/// The box of a `Select` and an `Input`.
pub const FIELD: &str = "rounded-site border border-site-border bg-site-surface text-site-text";

/// `Select` with `controlSize="sm"`, as the browser's own list.
pub fn select(id: &str, msg: &str, options: &[(String, String)], value: &str) -> Html {
    html! {
        span class="relative block" data-slot="select-control" {
            select id=(id) data-slot="select" data-change=(msg)
                class={ "h-9 w-full cursor-pointer appearance-none py-1 ps-3 pe-9 text-base sm:text-sm " (FIELD) } {
                @for (option, label) in options {
                    option value=(option) selected[option == value] { (label) }
                }
            }
            (icon(super::icons::CHEVRON_DOWN,
                "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted"))
        }
    }
}

/// `Switch`.
pub fn switch(label: &str, on: bool, msg: &str) -> Html {
    let track = "relative block h-5 w-11 shrink-0 rounded-full cursor-pointer after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] ";
    let thumb = "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm ";
    html! {
        span class="inline-flex shrink-0" {
            button type="button" role="switch" aria-checked=(if on { "true" } else { "false" }) data-slot="switch"
                aria-label=(label) data-do=(msg) class={ (track) (if on { "bg-site-accent" } else { "bg-site-border" }) } {
                span aria-hidden="true" class={ (thumb) (if on { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" }) } {}
            }
        }
    }
}

/// `Dialog`: the scrim closes it, and so does its button and Escape. The keyboard stays inside (`kit`).
pub fn dialog(key: &str, width: &str, title: &str, described: Option<&str>, close: &str, body: Html) -> Html {
    let close_word = use_t("c-ui").s("close", "Close");
    let panel = "slice-tokens surface-overlay fixed left-1/2 top-1/2 z-50 flex max-h-[calc(100dvh-2rem)] \
        w-[calc(100dvw-2rem)] -translate-x-1/2 -translate-y-1/2 flex-col gap-5 overflow-y-auto p-5 sm:gap-6 sm:p-6 ";
    html! {
        div data-key=(key) {
            div class="slice-tokens glass-scrim fixed inset-0 z-50" data-slot="dialog-overlay" data-do=(close) {}
            div class={ (panel) (width) } role="dialog" aria-modal="true" aria-label=(title) data-slot="dialog-content" {
                div class="flex flex-col gap-2 pe-11 text-start" {
                    h2 class="t-heading" { (title) }
                    @if let Some(text) = described { p class="text-sm text-site-text-muted" { (text) } }
                }
                (body)
                button type="button" data-do=(close)
                    class="absolute end-3 top-2.5 sm:top-3 inline-flex size-11 items-center justify-center text-site-text-muted hover:bg-site-bg-subtle hover:text-site-text" {
                    (icon(super::icons::X, "h-4 w-4"))
                    span class="sr-only" { (close_word) }
                }
            }
        }
    }
}

/// The hour and minute of a moment, as a version's row writes it.
#[cfg(target_arch = "wasm32")]
pub fn clock(at: &kit::browser::wasm_bindgen::JsValue) -> String {
    let options = js_sys::Object::new();
    for (name, value) in [("hour", "numeric"), ("minute", "2-digit")] {
        let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
    }
    js_sys::Date::new(at).to_locale_time_string_with_options(kit::words::language(), &options).into()
}

/// The time of day of a moment (milliseconds since 1970), as `useLocaleFormat().time` writes it.
pub fn clock_of_ms(ms: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Date::new(&ms.into()).to_locale_time_string(kit::words::language()).into();
    // In a test: UTC.
    #[cfg(not(target_arch = "wasm32"))]
    {
        let minutes = (ms / 60_000.0) as u64 % 1440;
        format!("{:02}:{:02}", minutes / 60, minutes % 60)
    }
}

pub fn clock_of(iso: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    return clock(&iso.into());
    #[cfg(not(target_arch = "wasm32"))]
    iso.get(11..16).unwrap_or(iso).to_owned()
}

/// `YYYY-MM-DD` of an ISO time in the member's own zone.
pub fn day_of(iso: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let when = js_sys::Date::new(&iso.into());
        if when.get_time().is_finite() {
            return format!("{:04}-{:02}-{:02}", when.get_full_year(), when.get_month() + 1, when.get_date());
        }
    }
    iso.get(..10).unwrap_or(iso).to_owned()
}

/// A day of [`day_of`] written out (`dateStyle: 'full'`).
pub fn full_day(day: &str) -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"dateStyle".into(), &"full".into());
        let noon = js_sys::Date::new(&[day, "T12:00:00"].concat().into());
        noon.to_locale_date_string(kit::words::language(), &options).into()
    }
    #[cfg(not(target_arch = "wasm32"))]
    day.to_owned()
}

/// `formatTime` of the timeline: `m:ss.cc`.
pub fn format_time(seconds: f64) -> String {
    let safe = seconds.max(0.0);
    let minutes = (safe / 60.0).floor();
    let rest = safe - minutes * 60.0;
    format!("{minutes}:{rest:05.2}")
}
