//! The site's shared controls written out (`components/ui`: button, icon button, tabs, select, switch, menu, dialog),
//! with the classes they have there, and small things the screens share.

use kit::Html;
use kit::{act, html, use_t};

use super::Msg;
use super::icons::{self, icon};

/// `<Button>`.
pub const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:shrink-0";
pub const DEFAULT: &str = "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle";
pub const PRIMARY: &str = "border-transparent bg-site-accent text-site-accent-fg hover:opacity-88";
pub const DANGER: &str = "border-site-danger bg-site-surface text-site-danger hover:bg-site-bg-subtle";
pub const GHOST: &str = "border-transparent text-site-text hover:bg-site-bg-subtle";
pub const SM: &str = "h-9 gap-1.5 px-4 pointer-coarse:h-11";
pub const XS: &str = "h-7 gap-1 px-3 text-xs pointer-coarse:h-11";
/// The accent button of the studio's own dialogs.
pub const ACCENT: &str = "min-h-9 rounded-app-sm bg-app-accent px-3 text-sm font-medium text-app-accent-fg hover:bg-app-accent-hover disabled:opacity-50 pointer-coarse:min-h-11";

pub fn class(parts: &[&str]) -> String {
    parts.iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(" ")
}

/// `<Button variant size>` with a message.
pub fn button(variant: &str, size: &str, msg: &Msg, disabled: bool, body: Html) -> Html {
    html! { button type="button" class=(class(&[BUTTON, variant, size])) data-do=(act(msg)) disabled[disabled] { (body) } }
}

/// `<IconButton>`: the label is its name and its tooltip.
pub fn icon_button(data: &'static str, label: &str, msg: &Msg, disabled: bool, more: &str) -> Html {
    html! {
        button type="button" class=(class(&[BUTTON, GHOST, "size-9 pointer-coarse:size-11", more])) aria-label=(label)
            title=(label) data-do=(act(msg)) disabled[disabled] { (icon(data, "size-4")) }
    }
}

/// An `#rrggbb` colour from project data, or the studio's accent: what a style attribute may hold.
pub fn colour(value: &str) -> &str {
    let plain = value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit());
    if plain { value } else { "#06b6d4" }
}

/// `{{name}}` filled in a text that is already in the reader's language.
pub fn fill(text: &str, vars: &[(&str, &str)]) -> String {
    vars.iter().fold(text.to_owned(), |out, (name, value)| out.replace(&["{{", name, "}}"].concat(), value))
}

/// `<Tabs size="sm">`.
pub fn tabs(label: &str, items: &[(&str, &str, Msg)], value: &str, more: &str) -> Html {
    html! {
        div role="tablist" aria-label=(label) class=(class(&["flex gap-5 border-b border-app-border", more])) {
            @for (id, text, msg) in items {
                button type="button" role="tab" aria-selected=(if *id == value { "true" } else { "false" })
                    class=(class(&["relative flex min-h-9 items-center py-2 text-xs font-medium whitespace-nowrap pointer-coarse:min-h-11",
                        if *id == value { "text-app-text after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-app-text" }
                        else { "text-app-text-muted hover:text-app-text" }]))
                    data-do=(act(msg)) { (text) }
            }
        }
    }
}

/// The app tier's `<Select>`, as the browser's own: every key it has works.
pub fn select(label: &str, value: &str, options: &[(String, String)], msg: &Msg, more: &str, key: &str) -> Html {
    html! {
        span class="relative inline-block" {
            select aria-label=(label) data-key=(key) data-change=(act(msg))
                class=(class(&["h-9 cursor-pointer appearance-none rounded-app-sm border border-app-border bg-app-surface py-1 ps-3 pe-9 text-sm text-app-text hover:border-app-border-bright focus-visible:border-app-accent focus-visible:ring-2 focus-visible:ring-app-accent pointer-coarse:h-11", more])) {
                @for (id, text) in options {
                    option value=(id) selected[id == value] { (text) }
                }
            }
            (icon(icons::CHEVRON_DOWN, "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2 text-app-text-dim"))
        }
    }
}

/// `<Switch>`.
pub fn switch(labelled: &str, on: bool, msg: &Msg) -> Html {
    html! {
        button type="button" role="switch" aria-checked=(if on { "true" } else { "false" }) aria-labelledby=(labelled)
            data-do=(act(msg))
            class=(class(&["relative block h-5 w-11 shrink-0 cursor-pointer rounded-full after:absolute after:inset-x-0 after:-inset-y-3 after:content-['']",
                if on { "bg-app-accent" } else { "bg-app-border-bright" }])) {
            span aria-hidden="true" class=(class(&["absolute top-0.5 start-0.5 block size-4 rounded-full bg-app-bg transition-[translate] motion-reduce:transition-none",
                if on { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" }])) {}
        }
    }
}

const ROW: &str = "relative flex w-full min-h-9 pointer-coarse:min-h-11 cursor-pointer select-none items-center gap-2.5 px-3 py-2 text-start text-sm outline-none hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-50";

/// `<MenuItem>`.
pub fn menu_item(data: &'static str, text: &str, hint: &str, msg: &Msg, danger: bool, disabled: bool) -> Html {
    let (tone, ink) =
        if danger { ("text-site-danger", "text-site-danger") } else { ("text-site-text", "text-site-text-muted") };
    html! {
        button type="button" role="menuitem" class=(class(&[ROW, tone])) data-do=(act(msg)) disabled[disabled] {
            (icon(data, &class(&["h-4 w-4 shrink-0", ink])))
            span class="min-w-0 flex-1 truncate [unicode-bidi:plaintext] rtl:text-right" { (text) }
            @if !hint.is_empty() { span class="shrink-0 text-xs tabular-nums text-site-text-muted" { (hint) } }
        }
    }
}

pub fn menu_link(data: &'static str, text: &str, href: &str) -> Html {
    html! {
        a role="menuitem" class=(class(&[ROW, "text-site-text"])) href=(href) {
            (icon(data, "h-4 w-4 shrink-0 text-site-text-muted"))
            span class="min-w-0 flex-1" { (text) }
        }
    }
}

pub fn menu_separator() -> Html {
    html! { div role="separator" aria-orientation="horizontal" class="my-1 h-px bg-site-border" {} }
}

/// `<AnchoredMenu>`, under its trigger: a press outside or Escape shuts it.
pub fn popover(role: &str, label: &str, side: &str, body: Html) -> Html {
    html! {
        div class="fixed inset-0 z-40" data-do=(act(&Msg::CloseMenu)) aria-hidden="true" {}
        div role=(role) aria-label=(label) data-menu
            class=(class(&["absolute top-full z-50 mt-1 max-h-[70dvh] w-max min-w-56 overflow-y-auto surface-overlay rounded-app border border-app-border bg-app-surface py-1.5 text-start", side])) {
            (body)
        }
    }
}

/// The studio's modal (`app-modal`), with its title and close button. `close` of None: it cannot be shut now.
pub fn dialog(title: Html, close: Option<&Msg>, width: &str, body: Html) -> Html {
    let name = use_t("c-ui").s("close", "Close");
    html! {
        div class="app-overlay fixed inset-0 z-50" style="background:var(--app-scrim)" data-do=[close.map(act)] aria-hidden="true" {}
        div role="dialog" aria-modal="true" aria-labelledby="studio-dialog-title"
            class=(class(&["app-modal fixed left-1/2 top-1/2 z-50 flex max-h-[calc(100dvh-1.5rem)] w-[calc(100dvw-1.5rem)] -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden border border-app-border bg-app-surface text-app-text outline-none", width]))
            style="border-radius:var(--app-radius-lg)" {
            div class="flex shrink-0 items-center justify-between gap-2 px-4 pb-3 pt-4" {
                h2 id="studio-dialog-title" class="flex items-center gap-2 text-base font-semibold" { (title) }
                button type="button" aria-label=(name) data-do=[close.map(act)] disabled[close.is_none()]
                    class="flex size-9 items-center justify-center rounded-app-sm text-app-text-muted hover:bg-app-surface-hover hover:text-app-text disabled:opacity-50 pointer-coarse:size-11" {
                    (icon(icons::X, "size-4"))
                }
            }
            div class="min-h-0 flex-1 overflow-y-auto" { (body) }
        }
    }
}

pub fn title(text: &str) -> Html {
    html! {  (text) }
}

/// A question with its answers (`ConfirmDialogView`, `ProjectConflictDialog`).
pub fn question(heading: &str, description: &str, escape: &Msg, buttons: Html) -> Html {
    html! {
        div class="app-overlay fixed inset-0 z-[60]" style="background:var(--app-scrim)" data-do=(act(escape)) aria-hidden="true" {}
        div role="dialog" aria-modal="true" aria-labelledby="studio-ask-title" aria-describedby="studio-ask-text"
            class="app-modal fixed left-1/2 top-1/2 z-[60] w-[calc(100dvw-1.5rem)] max-w-md -translate-x-1/2 -translate-y-1/2 border border-app-border bg-app-surface p-5 text-app-text outline-none"
            style="border-radius:var(--app-radius-lg)" {
            h2 id="studio-ask-title" class="text-base font-semibold" { (heading) }
            p id="studio-ask-text" class="mt-2 text-sm text-app-text-muted" { (description) }
            div class="mt-4 flex flex-wrap justify-end gap-2" { (buttons) }
        }
    }
}
