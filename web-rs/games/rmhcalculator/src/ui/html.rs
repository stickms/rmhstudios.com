//! The site's controls as markup (`components/ui/`): the classes React's components give, so that the sheet and the
//! calculator's own rules dress them the same.

use kit::data::{List, Text};
use kit::{Html, act, html};

use super::Msg;
use crate::engine::tables::Icon;

static ICONS: List<Icon> = kit::table!("icons");

pub fn icon(name: &str) -> Html {
    let drawing = ICONS.0.iter().find(|icon| icon.0 == *name).map_or("", |icon| icon.1.0);
    // XSS-SAFETY: the drawings are the icon library's own markup (`tables.ts`).
    Html::from_already_escaped_const(drawing)
}

const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 [&_svg]:shrink-0 aria-invalid:border-site-danger";

#[derive(Clone, Copy, PartialEq)]
pub enum Variant {
    Default,
    Ghost,
    Primary,
    Danger,
}

impl Variant {
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Ghost => "ghost",
            Self::Primary => "primary",
            Self::Danger => "danger",
        }
    }

    fn class(self) -> &'static str {
        match self {
            Self::Default => "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle",
            Self::Ghost => "border-transparent text-site-text hover:bg-site-bg-subtle",
            Self::Primary => "border-transparent bg-site-accent text-site-accent-fg hover:opacity-88",
            Self::Danger => "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Size {
    Default,
    Sm,
    Icon,
}

impl Size {
    pub fn name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Sm => "sm",
            Self::Icon => "icon-sm",
        }
    }

    fn class(self) -> &'static str {
        match self {
            Self::Default => "gap-2 h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3",
            Self::Sm => "gap-1.5 h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3",
            Self::Icon => "gap-2 size-9 pointer-coarse:size-11",
        }
    }
}

pub fn button_class(variant: Variant, size: Size, extra: &str) -> String {
    [BUTTON, variant.class(), size.class(), extra].join(" ")
}

/// A `Button`. What else it says (`aria-*`, `data-*`) is written by hand where it is needed.
pub fn button(variant: Variant, size: Size, class: &str, msg: &Msg, disabled: bool, inside: Html) -> Html {
    html! {
        button type="button" data-slot="button" data-variant=(variant.name()) data-size=(size.name())
            class=(button_class(variant, size, class)) data-do=(act(msg)) disabled[disabled] {
            span data-slot="button-label" class="contents" { (inside) }
        }
    }
}

/// An `IconButton`, named for who cannot see its drawing.
pub fn icon_button(drawing: &str, label: &str, class: &str, msg: &Msg, disabled: bool) -> Html {
    html! {
        span role="presentation" class="inline-flex" {
            button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm"
                class=(button_class(Variant::Ghost, Size::Icon, class)) aria-label=(label) title=(label)
                data-do=(act(msg)) disabled[disabled] { (icon(drawing)) }
        }
    }
}

pub const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

pub const TEXTAREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

pub const CHECKBOX: &str = "size-4 shrink-0 cursor-pointer disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:size-5 rounded-site-sm";

pub const SELECT: &str = "flex w-full cursor-pointer items-center justify-between gap-2 transition-colors duration-(--m1) ease-[ease] h-10 px-3 py-2 disabled:cursor-not-allowed disabled:opacity-50 rounded-site border border-site-border bg-site-surface text-site-text text-base sm:text-sm";

pub const LIST_ROW: &str = "flex min-h-11 w-full items-center gap-3 py-2 text-start text-site-text transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-50";

/// `Caps`: capitals are paint, and a reader hears the word in its own case.
pub fn caps(inside: &Html) -> Html {
    html! {
        span aria-hidden="true" { (inside) }
        span class="rmhcalc-sr" { (inside) }
    }
}

/// The check beside the chosen option, which the group's sheet shows.
fn check() -> Html {
    // XSS-SAFETY: the icon library's markup.
    Html::from_already_escaped(icon("check").into_string().replacen("<svg", "<svg data-slot=\"choice-check\"", 1))
}

/// A `ChoiceGroup`: options on a track, the chosen one on a thumb. `options` are (value, painted, spoken).
pub fn choice(
    id: &str,
    label: &str,
    options: &[(&str, &str, &str)],
    value: &str,
    hint: Option<&str>,
    to: fn(String) -> Msg,
) -> Html {
    let index = options.iter().position(|option| option.0 == value).unwrap_or_default();
    let next = |by: usize| options[(index + by) % options.len()].0;
    html! {
        div data-slot="choice-field" {
            div data-slot="choice-group" role="radiogroup" aria-label=(label)
                aria-describedby=[hint.map(|_| id)]
                data-keys="ArrowLeft ArrowRight ArrowUp ArrowDown"
                data-onkey=(act(&Msg::ChoiceKey(to(next(1).to_owned()).into(), to(next(options.len() - 1).to_owned()).into(), "$value".into())))
                style={ "--choice-index:" (index) ";--choice-count:" (options.len()) } {
                span data-slot="choice-thumb" aria-hidden="true" {}
                @for (of, painted, spoken) in options {
                    button type="button" data-slot="button" data-variant="default" data-size="default"
                        class=(button_class(Variant::Default, Size::Default, "")) role="radio"
                        aria-checked=(if *of == value { "true" } else { "false" }) aria-label=(spoken)
                        tabindex=(if *of == value { "0" } else { "-1" }) data-affordance="none"
                        data-do=(act(&to((*of).to_owned()))) {
                        span data-slot="button-label" class="contents" {
                            (check())
                            span { (painted) }
                        }
                    }
                }
            }
            @if let Some(hint) = hint { p id=(id) data-slot="choice-description" dir="auto" class="sr-only" { (hint) } }
        }
    }
}
