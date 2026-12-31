//! Buttons, fields and the bar on top.

use kit::{Html, html, use_t};

use crate::{Icon, icon, icons, t};

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Kind {
    Primary,
    #[default]
    Secondary,
    Ghost,
    Danger,
}

/// On a touch screen every size is 44 pixels high.
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Size {
    Xs,
    #[default]
    Sm,
    Md,
}

const BUTTON: &str = "inline-flex shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-app-sm border font-semibold transition-[color,background-color,border-color,opacity] duration-(--app-duration-fast) disabled:pointer-events-none disabled:opacity-45 [&_svg]:size-4 [&_svg]:shrink-0 ";

impl Kind {
    fn class(self) -> &'static str {
        match self {
            Self::Primary => "border-transparent bg-app-accent text-app-accent-fg hover:bg-app-accent-hover ",
            Self::Secondary => "border-app-border-bright bg-(--tf2-panel) text-app-text hover:bg-app-surface-hover ",
            Self::Ghost => "border-transparent text-app-text-muted hover:bg-app-surface-hover hover:text-app-text ",
            Self::Danger => {
                "border-transparent bg-app-danger-dim text-app-danger hover:bg-app-danger hover:text-app-bg "
            }
        }
    }
}

impl Size {
    fn class(self) -> &'static str {
        match self {
            Self::Xs => "h-7 px-2 text-xs pointer-coarse:h-11 pointer-coarse:min-w-11 ",
            Self::Sm => "h-8 px-3 text-xs pointer-coarse:h-11 pointer-coarse:min-w-11 ",
            Self::Md => "h-10 px-4 text-sm pointer-coarse:h-11 ",
        }
    }
}

/// A button with words. `press` is what `kit::act` made.
#[derive(Default)]
pub struct Btn<'a> {
    pub kind: Kind,
    pub size: Size,
    pub icon: Option<Icon>,
    pub text: &'a str,
    pub press: String,
    /// More classes.
    pub class: &'a str,
    pub off: bool,
    /// For one that is on or off.
    pub pressed: Option<bool>,
    /// Its name, where the words alone do not say it.
    pub label: Option<&'a str>,
    /// Opens the menu of this id.
    pub opens: Option<(&'a str, bool)>,
    /// The file field this presses.
    pub picks: Option<&'a str>,
    pub id: Option<&'a str>,
}

impl Btn<'_> {
    pub fn html(self) -> Html {
        let press = (!self.press.is_empty()).then_some(self.press);
        html! {
            button type="button" id=[self.id] class={ (BUTTON) (self.kind.class()) (self.size.class()) (self.class) }
                data-do=[press] data-pick=[self.picks] disabled[self.off] aria-label=[self.label] title=[self.label]
                aria-pressed=[self.pressed.map(|on| if on { "true" } else { "false" })]
                aria-haspopup=[self.opens.map(|_| "true")]
                aria-expanded=[self.opens.map(|(_, open)| if open { "true" } else { "false" })] {
                @if let Some(shape) = self.icon { (icon(shape, "")) }
                (self.text)
            }
        }
    }
}

/// A button that is an icon alone, with a name.
#[derive(Default)]
pub struct IconBtn<'a> {
    pub icon: Option<Icon>,
    pub label: &'a str,
    pub press: String,
    pub on: Option<bool>,
    pub small: bool,
    pub off: bool,
    pub class: &'a str,
    pub id: Option<&'a str>,
    pub opens: Option<bool>,
    /// The file field this presses.
    pub picks: Option<&'a str>,
}

impl IconBtn<'_> {
    pub fn html(self) -> Html {
        let size = if self.small { "size-7 " } else { "size-8 " };
        let on = if self.on == Some(true) { "bg-app-accent-dim text-app-accent-text " } else { "text-app-text-muted " };
        html! {
            button type="button" id=[self.id] aria-label=(self.label) title=(self.label) data-do=(self.press) data-pick=[self.picks] disabled[self.off]
                aria-pressed=[self.on.map(|on| if on { "true" } else { "false" })]
                aria-haspopup=[self.opens.map(|_| "true")]
                aria-expanded=[self.opens.map(|open| if open { "true" } else { "false" })]
                class={ "inline-flex shrink-0 items-center justify-center rounded-app-sm border border-transparent transition-[color,background-color] duration-(--app-duration-fast) hover:bg-app-surface-hover hover:text-app-text disabled:pointer-events-none disabled:opacity-40 [&_svg]:size-4 pointer-coarse:size-11 " (size) (on) (self.class) } {
                @if let Some(shape) = self.icon { (icon(shape, "")) }
            }
        }
    }
}

/// A field's look but for its height and width: 44 pixels on a touch screen, and 16 pixel text, or iOS zooms in.
pub const FIELD: &str = "min-w-0 rounded-app-sm border border-app-border-bright bg-app-bg px-2 text-xs text-app-text placeholder:text-app-text-dim focus-visible:border-app-accent disabled:opacity-50 pointer-coarse:h-11 pointer-coarse:text-base ";

/// The words above a field.
pub const LABEL: &str = "text-[11px] font-semibold uppercase tracking-wider text-app-text-dim pointer-coarse:text-xs";

/// A search field with its glass. `input` holds `"$value"`.
pub fn search(value: &str, words: &str, input: &str) -> Html {
    html! {
        (icon(icons::SEARCH, "pointer-events-none absolute start-2.5 top-1/2 size-4 -translate-y-1/2 text-app-text-dim"))
        input type="search" value=(value) placeholder=(words) aria-label=(words) data-input=(input)
            class="h-10 w-full rounded-app-sm border border-app-border-bright bg-app-bg ps-9 pe-3 text-sm text-app-text placeholder:text-app-text-dim pointer-coarse:h-11 pointer-coarse:text-base";
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Hue {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
    Info,
}

pub fn pill(hue: Hue, text: &str) -> Html {
    let tone = match hue {
        Hue::Neutral => "bg-app-surface-hover text-app-text-muted",
        Hue::Accent => "bg-app-accent-dim text-app-accent-text",
        Hue::Success => "bg-app-success-dim text-app-success",
        Hue::Warning => "bg-app-warning-dim text-app-warning",
        Hue::Danger => "bg-app-danger-dim text-app-danger",
        Hue::Info => "bg-app-info-dim text-app-info",
    };
    html! {
        span class={ "inline-flex items-center gap-1 rounded-app-sm px-1.5 py-0.5 text-[11px] font-semibold pointer-coarse:text-xs " (tone) } { (text) }
    }
}

/// The head of one of an editor's panels.
pub fn panel_head(title: &str, actions: Html) -> Html {
    html! {
        div class="flex h-9 shrink-0 items-center justify-between gap-2 border-b border-app-border px-3 pointer-coarse:h-auto pointer-coarse:min-h-11" {
            h2 class="tf2hud-panel-head truncate" { (title) }
            div class="flex items-center gap-1" { (actions) }
        }
    }
}

/// A setting: its name, and what sets it.
pub fn row(label: &str, control: Html) -> Html {
    html! {
        div class="flex min-h-8 items-center justify-between gap-3" {
            span class="min-w-0 truncate text-xs text-app-text-muted" { (label) }
            div class="flex min-w-0 shrink-0 items-center gap-2" { (control) }
        }
    }
}

/// A field for a number. `input` holds `"$value"`: what is typed, which [`typed`] reads.
#[derive(Clone, Copy)]
pub struct Number<'a> {
    pub label: &'a str,
    pub value: f64,
    pub least: f64,
    pub most: f64,
    pub step: f64,
    pub input: &'a str,
    /// Its width.
    pub class: &'a str,
}

impl Number<'_> {
    pub fn html(self) -> Html {
        let [value, least, most, step] = [self.value, self.least, self.most, self.step].map(kit::js::short);
        html! {
            input type="number" aria-label=(self.label) value=(value) min=(least) max=(most) step=(step) data-input=(self.input)
                class={ (FIELD) "h-8 tabular-nums " (self.class) };
        }
    }

    pub fn slider(self) -> Html {
        let [value, least, most, step] = [self.value, self.least, self.most, self.step].map(kit::js::short);
        html! {
            input type="range" aria-label=(self.label) min=(least) max=(most) step=(step) value=(value) data-input=(self.input)
                class={ "h-5 min-w-0 cursor-pointer accent-app-accent pointer-coarse:h-11 " (self.class) };
        }
    }
}

/// What was typed as a number, no less and no more than it may be. None while it is none.
pub fn typed(text: &str, least: f64, most: f64) -> Option<f64> {
    tf2_hud::js::parse_float(text).filter(|number| number.is_finite()).map(|number| number.clamp(least, most))
}

/// The menu's tick-box. `press` is sent for it.
pub fn tick(label: &str, on: bool, press: &str) -> Html {
    html! { input type="checkbox" class="tf2hud-check" checked[on] aria-label=(label) data-change=(press); }
}

/// What a list says when it has nothing.
pub fn empty_note(text: &str) -> Html {
    html! { p class="arrive px-3 py-6 text-center text-xs text-app-text-dim" { (text) } }
}

/// The page around everything (`AppShell`).
pub fn shell(inside: Html) -> Html {
    html! { div class="app-theme tf2hud-theme" data-app-theme="dark" data-tier="app" { (inside) } }
}

/// The bar on top: the way back, the title, and what the page can do.
pub struct Header<'a> {
    pub title: &'a str,
    pub back: (&'a str, &'a str),
    pub actions: Html,
    /// False on a page whose own heading is lower down.
    pub heading: bool,
}

pub fn header(of: Header) -> Html {
    const TITLE: &str = "tf2hud-title min-w-0 truncate text-xl text-app-text sm:px-2 sm:text-2xl";
    let (to, name) = of.back;
    html! {
        header class="tf2hud-header grid shrink-0 grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-1 border-b border-app-border bg-app-bg-subtle sm:grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] sm:gap-2" {
            div class="flex min-w-0 items-center" {
                a href=(to) class="flex min-h-11 min-w-11 items-center justify-center gap-1.5 rounded-app-sm px-2 text-sm font-medium text-app-text-muted hover:text-app-text sm:pointer-fine:min-h-8 sm:pointer-fine:min-w-0 sm:justify-start" {
                    (icon(icons::ARROW_LEFT, "size-4 shrink-0 rtl-flip"))
                    span class="truncate max-xs:sr-only" { (name) }
                }
            }
            @if of.heading { h1 class=(TITLE) { (of.title) } } @else { p class=(TITLE) { (of.title) } }
            div class="flex min-w-0 items-center justify-end gap-2" { (of.actions) }
        }
    }
}

/// The game's logo, as high as `class` says.
pub fn logo(class: &str) -> Html {
    html! {
        img src="/tf2-hud/tf2-logo.webp" width="500" height="109" alt=(t().s("game-name", "Team Fortress 2")) decoding="async"
            fetchpriority="high" class={ "mx-auto w-auto max-w-full object-contain " (class) };
    }
}

pub fn legal() -> Html {
    html! {
        p class="mt-10 text-center text-xs text-app-text-dim" {
            (t().s("legal", "Team Fortress 2 is a trademark of Valve Corporation. This is an unofficial fan tool."))
        }
    }
}

/// `components/shared/SignInRequiredDialog.tsx`: what needs an account, and the way to one that comes back `to` here.
pub fn sign_in(feature: &str, to: &str, close: &str) -> Html {
    let t = use_t("shared");
    html! {
        div class="app-overlay fixed inset-0 z-50 bg-app-scrim" data-do=(close) {}
        div role="dialog" aria-modal="true" aria-labelledby="sign-in-title"
            class="app-modal fixed top-1/2 left-1/2 z-50 w-[calc(100dvw-2rem)] max-w-sm -translate-x-1/2 -translate-y-1/2 rounded-app-lg border border-app-border-bright bg-app-bg-subtle p-5 text-app-text shadow-app" {
            div class="flex items-center gap-2" {
                (icon(icons::LOG_IN, "size-4 shrink-0 text-app-accent-text"))
                h2 id="sign-in-title" class="font-(family-name:--app-font-display) text-base font-semibold" {
                    (t.s("sign-in-required-title", "This part needs an account"))
                }
            }
            p class="mt-2 text-sm leading-relaxed text-app-text-muted" {
                (t.with("sign-in-required-feature", "{{feature}} needs an account. Everything else here works signed out, and your progress on this device is kept either way.", &[("feature", &feature)]))
            }
            div class="mt-4 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end" {
                button type="button" data-do=(close) class="min-h-9 rounded-app-sm bg-app-surface-hover px-3 py-2 text-sm font-medium pointer-coarse:min-h-11" {
                    (t.s("sign-in-required-later", "Keep playing"))
                }
                a href={ "/login?callbackURL=" (crate::encode(to)) }
                    class="flex min-h-9 items-center justify-center rounded-app-sm bg-app-accent px-3 py-2 text-sm font-semibold text-app-accent-fg pointer-coarse:min-h-11" {
                    (t.s("sign-in-required-go", "Sign in"))
                }
            }
        }
    }
}
