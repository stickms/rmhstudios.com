//! What the React page takes from `components/ui` and `stats/chart-kit.tsx`, written out.

use kit::{Html, act, html};

use super::Msg;
pub(super) use super::icons;
use crate::engine::debt::{format_debt, n};

/// A lucide icon.
pub fn icon(inner: &'static str, class: &str) -> Html {
    html! {
        svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"
            class=(class) aria-hidden="true" { (Html::from_already_escaped_const(inner)) }
    }
}

const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border border-transparent text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger";
const DEFAULT: &str = " border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle";
const GHOST: &str = " text-site-text hover:bg-site-bg-subtle";
const SM: &str = " h-9 gap-1.5 px-4 pointer-coarse:h-11 has-[>svg]:px-3";
const XS: &str = " h-7 gap-1 px-3 text-xs pointer-coarse:h-11 has-[>svg]:px-2 [&_svg:not([class*='size-'])]:size-3";

#[derive(Clone, Copy)]
pub enum Look {
    Default,
    Ghost,
}

pub fn button_class(look: Look, xs: bool) -> String {
    let look = match look {
        Look::Default => DEFAULT,
        Look::Ghost => GHOST,
    };
    [BUTTON, look, if xs { XS } else { SM }].concat()
}

/// A form's `<Button type="submit" loading>`: the words keep their place under the turning ring.
pub fn submit(loading: bool, off: bool, label: Option<&str>, inner: Html) -> Html {
    html! {
        button type="submit" data-slot="button" data-variant="default" data-size="sm" data-loading[loading]
            class=(button_class(Look::Default, false)) disabled[off || loading] aria-busy=[loading.then_some("true")]
            aria-label=[label] {
            span data-slot="button-content" class="inline-grid min-w-0 items-center justify-items-center gap-[inherit]" {
                span class={ "col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]" (if loading { " opacity-0" } else { "" }) } { (inner) }
                span class={ "col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]" (if loading { "" } else { " invisible" }) } aria-hidden="true" {
                    (icon(icons::LOADER, if loading { "animate-spin" } else { "" }))
                }
            }
        }
    }
}

/// `<Tabs>` as the site draws it: words on a rule.
pub fn tabs(
    id: &str,
    label: &str,
    size_sm: bool,
    class: &str,
    at: usize,
    items: &[(&str, &str)],
    msg: impl Fn(u8) -> Msg,
) -> Html {
    html! {
        div data-key=(id) role="tablist" aria-label=(label) data-slot="liquid-tabs" data-tab-size=(if size_sm { "sm" } else { "default" })
            data-tab-fit="content" data-tab-appearance="rule" data-fade-start="false" data-fade-end="false"
            class={ "relative w-full min-w-0 " (class) } style={ "--tab-i:" (at) ";--tab-n:" (items.len()) } {
            @for (i, (key, name)) in items.iter().enumerate() {
                @let on = i == at;
                button type="button" role="tab" id={ (id) "-tab-" (key) } aria-controls={ (id) "-panel-" (key) }
                    aria-selected=(if on { "true" } else { "false" }) tabindex=(if on { "0" } else { "-1" })
                    data-tab-active=(if on { "true" } else { "false" }) data-do=(act(&msg(i as u8)))
                    class={ "flex min-h-9 items-center gap-1.5 py-2.5 text-sm font-medium whitespace-nowrap transition-colors duration-(--m8) ease-(--m4-curve) pointer-coarse:min-h-11 disabled:cursor-not-allowed disabled:opacity-40 relative shrink-0 after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-[''] "
                        (if on { "text-site-text after:opacity-100" } else { "text-site-text-muted hover:text-site-text after:opacity-0" }) } {
                    span class="liquid-tabs__label relative z-1" { (name) }
                }
            }
        }
    }
}

/// `<Slider>`: React's drawing, under a range input nobody sees, which the finger and the keys work.
pub fn slider(
    label: &str,
    id: Option<&str>,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    class: &str,
    msg: &Msg,
) -> Html {
    let percent = ((value.clamp(min, max) - min) / (max - min)) * 100.0;
    let offset = 8.0 - percent / 50.0 * 8.0;
    html! {
        span data-slot="slider" data-orientation="horizontal" class={ "relative flex h-11 w-full touch-none items-center select-none " (class) } {
            input class="kd-range" type="range" id=[id] min=(n(min)) max=(n(max)) step=(n(step)) value=(n(value))
                aria-label=(label) data-input=(act(msg));
            span data-slot="slider-track" class="bg-site-border relative grow overflow-hidden rounded-full h-1 w-full" {
                span data-slot="slider-range" class="bg-site-accent absolute" style={ "top:0;bottom:0;left:0%;right:" (n(100.0 - percent)) "%" } {}
            }
            span class="pointer-events-none" style={ "position:absolute;left:calc(" (n(percent)) "% + " (n(offset)) "px);transform:translateX(-50%)" } {
                span data-slot="slider-thumb" class="bg-site-accent block size-4 shrink-0 rounded-full border-2 border-site-bg shadow-sm" {}
            }
        }
    }
}

pub fn series(index: usize) -> &'static str {
    [
        "kd-series-0",
        "kd-series-1",
        "kd-series-2",
        "kd-series-3",
        "kd-series-4",
        "kd-series-5",
        "kd-series-6",
        "kd-series-7",
    ][index % 8]
}

pub fn swatch(index: usize) -> Html {
    html! { span aria-hidden="true" class={ "inline-block size-2.5 shrink-0 rounded-full bg-current " (series(index)) } {} }
}

/// The floating readout a hover makes. `x` and `y` from 0 to 1 across the box.
pub fn readout(x: f64, y: f64, inner: Html) -> Html {
    let shift = if x > 0.6 { "calc(-100% - 12px)" } else { "12px" };
    html! {
        div data-key="readout" class="kd-readout surface-overlay rounded-site-sm px-2.5 py-2 text-xs "
            style={ "left:" (n(x * 100.0)) "%;top:" (n(y * 100.0)) "%;transform:translate(" (shift) ", -50%)" }
            role="status" aria-live="off" { (inner) }
    }
}

pub fn row(index: Option<usize>, label: &str, value: &str) -> Html {
    html! {
        div class="flex items-center justify-between gap-3" {
            span class="flex min-w-0 items-center gap-1.5 text-site-text-muted" {
                @if let Some(index) = index { (swatch(index)) }
                span class="truncate" { (label) }
            }
            span class="shrink-0 font-medium text-site-text tabular-nums" { (value) }
        }
    }
}

pub fn money_row(label: &str, cents: f64) -> Html {
    row(None, label, &format_debt(cents))
}

/// `ChartCard`.
pub fn card(title: &str, hint: Option<&str>, controls: Option<Html>, body: Html, footer: Option<Html>) -> Html {
    html! {
        section data-key=(title) class="rule-section flex flex-col gap-3" {
            div class="flex flex-wrap items-start justify-between gap-2" {
                div class="flex min-w-0 flex-col gap-0.5" {
                    h3 class="font-display text-sm font-semibold text-site-text" { (title) }
                    @if let Some(hint) = hint { p class="text-xs text-pretty text-site-text-muted" { (hint) } }
                }
                @if let Some(controls) = controls { div class="flex shrink-0 flex-wrap items-center gap-2" { (controls) } }
            }
            div class="relative" { (body) }
            @if let Some(footer) = footer { (footer) }
        }
    }
}

/// `ChartToggle`: one button that is on or off.
pub fn toggle(pressed: bool, title: Option<&str>, msg: &Msg, inner: Html) -> Html {
    html! {
        button type="button" aria-pressed=(if pressed { "true" } else { "false" }) title=[title] data-do=(act(msg))
            class={ "surface-press flex min-h-8 items-center gap-1.5 rounded-site-sm px-2 py-1 text-xs transition-colors pointer-coarse:min-h-11 "
                (if pressed { "border-site-accent bg-site-accent text-site-accent-fg" } else { "text-site-text-muted hover:text-site-text" }) } {
            (inner)
        }
    }
}

/// A picture of a person, as `UserAvatar` asks for it.
pub fn avatar(src: Option<&str>, size: u32, class: &str) -> Html {
    const DEFAULT_AVATAR: &str = "/images/social/default_avatar.png";
    let src = match src.filter(|s| !s.is_empty()) {
        None => DEFAULT_AVATAR.to_owned(),
        Some(own) if own.starts_with('/') => own.to_owned(),
        Some(other) => ["/api/image-proxy?url=", &encoded(other), "&w=", &(size * 2).to_string(), "&q=75"].concat(),
    };
    html! {
        img src=(src) alt="" width=(size) height=(size) data-slot="avatar" data-fallback=(DEFAULT_AVATAR)
            class={ "rounded-full shrink-0 object-cover bg-site-bg-subtle " (class) } style={ "width:" (size) "px;height:" (size) "px" };
    }
}

/// `encodeURIComponent`.
pub fn encoded(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push('%');
            for half in [byte >> 4, byte & 15] {
                out.push(char::from(b"0123456789ABCDEF"[usize::from(half)]));
            }
        }
    }
    out
}
