//! What opens over the page, and tabs. Which one is open is the page's to know, by its id; where it stands, how the
//! keyboard moves in it and that a press elsewhere closes it is [`page`](crate::page)'s.

use kit::{Html, html};

use crate::{FIELD, Icon, IconBtn, icon, icons, t};

/// A panel beside the element with the id `beside`: below it, or above where there is no room. `close` is sent for a
/// press outside and for Escape.
pub struct Float<'a> {
    pub beside: &'a str,
    pub label: &'a str,
    /// In pixels. The panel is never narrower than the element.
    pub width: u32,
    pub close: &'a str,
    pub class: &'a str,
}

impl Float<'_> {
    pub fn html(self, inside: Html) -> Html {
        html! {
            div role="group" aria-label=(self.label) data-float=(self.beside) data-width=(self.width) data-away=(self.close)
                data-key={ "float-" (self.beside) }
                class={ "fixed z-60 rounded-app border border-app-border-bright bg-app-bg-subtle text-app-text shadow-app " (self.class) } {
                (inside)
            }
        }
    }
}

/// One line of a [`Menu`]. `press` is what it does, and closing the menu is part of it.
pub struct Item<'a> {
    pub label: &'a str,
    pub icon: Icon,
    pub press: String,
    pub danger: bool,
}

/// What can be done with one thing: a right click on it opens it where the pointer was, and a button opens it beside
/// itself for the keyboard and for a finger. Both send one message with a text in it: `"$at"` from `data-context`, which
/// comes back as the place, and nothing from the button.
pub struct Menu<'a> {
    pub label: &'a str,
    /// The id of the button.
    pub beside: &'a str,
    /// The pointer's place, or nothing.
    pub at: &'a str,
    pub close: &'a str,
}

impl Menu<'_> {
    pub fn html(self, items: &[Item]) -> Html {
        html! {
            div role="menu" aria-label=(self.label) data-menu data-float=(self.beside) data-at=[(!self.at.is_empty()).then_some(self.at)] data-away=(self.close)
                data-key={ "menu-" (self.beside) }
                class="fixed z-60 max-h-[calc(100dvh-1rem)] min-w-44 overflow-y-auto rounded-app-sm border border-app-border-bright bg-app-bg-subtle p-1 shadow-app" {
                @for item in items {
                    button type="button" role="menuitem" tabindex="-1" data-do=(item.press)
                        class={ "flex w-full items-center gap-2 rounded-app-sm px-2 py-1.5 text-start text-xs hover:bg-app-surface-hover focus-visible:bg-app-surface-hover pointer-coarse:min-h-11 pointer-coarse:text-sm " (if item.danger { "text-app-danger" } else { "text-app-text" }) } {
                        (icon(item.icon, "size-3.5 shrink-0"))
                        (item.label)
                    }
                }
            }
        }
    }
}

/// One line of a list to choose from. `pick` is what choosing it does, and closing the list is part of it.
pub struct Choice<'a> {
    pub label: &'a str,
    pub pick: String,
    pub on: bool,
    pub group: &'a str,
}

/// A select in the look of the game's menus.
pub struct Select<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub open: bool,
    /// Opens it, and closes it when it is open.
    pub toggle: String,
    pub close: String,
    pub choices: Vec<Choice<'a>>,
    /// Height and width (`h-10 w-40`).
    pub class: &'a str,
    pub off: bool,
}

impl Select<'_> {
    pub fn html(self) -> Html {
        let shown = self.choices.iter().find(|choice| choice.on).map_or("", |choice| choice.label);
        html! {
            button type="button" id=(self.id) aria-haspopup="listbox" aria-expanded=(if self.open { "true" } else { "false" })
                aria-label={ (self.label) ": " (shown) } disabled[self.off] data-do=(self.toggle) data-menu-button
                class={ (FIELD) "flex items-center justify-between gap-1 text-start " (self.class) } {
                span class="min-w-0 flex-1 truncate" { (shown) }
                (icon(icons::CHEVRON_DOWN, "size-3.5 shrink-0 text-app-text-dim"))
            }
            @if self.open {
                (Float { beside: self.id, label: self.label, width: 140, close: &self.close, class: "p-1" }
                    .html(choices(self.label, &self.choices)))
            }
        }
    }
}

/// The lines themselves: the arrow keys and first letters go from one to the next (`data-menu`).
pub fn choices(label: &str, all: &[Choice]) -> Html {
    html! {
        div role="listbox" aria-label=(label) data-menu class="max-h-64 overflow-y-auto overscroll-contain" {
            @for (at, choice) in all.iter().enumerate() {
                @if !choice.group.is_empty() && (at == 0 || all[at - 1].group != choice.group) {
                    p class="px-2 pt-1.5 pb-0.5 text-[11px] font-semibold text-app-text-dim" { (choice.group) }
                }
                button type="button" role="option" aria-selected=(if choice.on { "true" } else { "false" }) data-do=(choice.pick)
                    tabindex="-1"
                    class="flex w-full items-center gap-2 rounded-app-sm px-2 py-1.5 text-start text-xs hover:bg-app-surface-hover focus-visible:bg-app-surface-hover pointer-coarse:min-h-11 pointer-coarse:text-sm" {
                    span class="min-w-0 flex-1 truncate" { (choice.label) }
                    @if choice.on { (icon(icons::CHECK, "size-3.5 shrink-0 text-app-accent-text")) }
                }
            }
        }
    }
}

pub struct Tab<'a> {
    pub label: &'a str,
    pub icon: Option<Icon>,
    pub count: Option<usize>,
    pub press: String,
    pub on: bool,
}

/// Tabs, which become a select of the same tabs where they do not fit (`data-fit`).
pub struct Tabs<'a> {
    pub id: &'a str,
    pub label: &'a str,
    pub small: bool,
    pub tabs: Vec<Tab<'a>>,
    /// The select is open.
    pub open: bool,
    pub toggle: String,
    pub close: String,
}

impl Tabs<'_> {
    pub fn html(self) -> Html {
        self.html_but(|_| false)
    }

    /// Without those that `off` says, by their place, cannot be chosen now.
    pub fn html_but(self, off: impl Fn(usize) -> bool) -> Html {
        let current = self.tabs.iter().find(|tab| tab.on).or(self.tabs.first());
        let size = if self.small { "h-8 px-2.5 text-[11px] " } else { "h-10 px-4 text-xs " };
        html! {
            div class="group/fit relative min-w-0 data-narrow:overflow-x-clip" data-fit {
                button type="button" id=(self.id) aria-haspopup="listbox" aria-expanded=(if self.open { "true" } else { "false" })
                    data-do=(self.toggle) data-menu-button
                    class={ (size) "tf2hud-tab hidden w-full min-w-40 items-center justify-between gap-2 border-b border-app-border bg-(--tf2-panel) font-semibold tracking-wide text-app-text uppercase group-data-narrow/fit:flex pointer-coarse:h-11 pointer-coarse:text-xs" } {
                    span class="flex min-w-0 items-center gap-1.5" {
                        @if let Some(shape) = current.and_then(|tab| tab.icon) { (icon(shape, "size-3.5 shrink-0")) }
                        span class="truncate" { (current.map_or("", |tab| tab.label)) }
                    }
                    (icon(icons::CHEVRON_DOWN, "size-3.5 shrink-0 text-app-text-dim"))
                }
                div role="tablist" aria-label=(self.label) data-strip
                    class="tf2hud-tabs relative flex min-w-0 overflow-x-auto border-b border-app-border bg-app-bg-subtle group-data-narrow/fit:invisible group-data-narrow/fit:absolute group-data-narrow/fit:start-0 group-data-narrow/fit:top-0 group-data-narrow/fit:w-max group-data-narrow/fit:max-w-none" {
                    @for (at, tab) in self.tabs.iter().enumerate() {
                        @let look = if tab.on { "bg-(--tf2-panel) text-app-text" } else { "text-app-text-muted hover:bg-app-surface-hover hover:text-app-text" };
                        button type="button" role="tab" aria-selected=(if tab.on { "true" } else { "false" })
                            tabindex=(if tab.on { "0" } else { "-1" }) data-do=(tab.press) disabled[off(at)]
                            class={ "tf2hud-tab " (size) "inline-flex shrink-0 items-center gap-1.5 font-semibold tracking-wide whitespace-nowrap uppercase disabled:opacity-45 pointer-coarse:h-11 pointer-coarse:text-xs pointer-coarse:min-w-11 justify-center " (look) } {
                            @if let Some(shape) = tab.icon { (icon(shape, "size-3.5")) }
                            (tab.label)
                            @if let Some(count) = tab.count { span class="font-mono text-app-text-dim" { (count) } }
                        }
                    }
                }
                @if self.open {
                    (Float { beside: self.id, label: self.label, width: 220, close: &self.close, class: "p-1" }.html(choices(
                        self.label,
                        &self.tabs.iter().enumerate().filter(|(at, _)| !off(*at)).map(|(_, tab)| Choice { label: tab.label, pick: tab.press.clone(), on: tab.on, group: "" }).collect::<Vec<_>>(),
                    )))
                }
            }
        }
    }
}

/// A dialog in the middle of the page, or a sheet from its foot.
#[derive(Default)]
pub struct Modal<'a> {
    /// For a dialog that may be over another: what the ids of its parts begin with.
    pub id: &'a str,
    pub title: &'a str,
    pub about: &'a str,
    pub close: &'a str,
    pub wide: bool,
    pub sheet: bool,
    /// The way back to the view before, in a dialog that has several.
    pub back: Option<String>,
}

impl Modal<'_> {
    pub fn html(self, inside: Html, foot: Option<Html>) -> Html {
        let place = match (self.sheet, self.wide) {
            (true, _) => {
                "app-sheet inset-x-0 bottom-0 h-[calc(100dvh-2.5rem)] rounded-t-app pr-(--safe-right) pb-(--safe-bottom) pl-(--safe-left)"
            }
            (_, true) => "app-modal tf2hud-dialog max-w-3xl -translate-x-1/2 -translate-y-1/2 rounded-app",
            _ => "app-modal tf2hud-dialog max-w-md -translate-x-1/2 -translate-y-1/2 rounded-app",
        };
        let id = if self.id.is_empty() { "dialog" } else { self.id };
        let [title, about] = ["-title", "-about"].map(|end| [id, end].concat());
        html! {
            div class="app-overlay fixed inset-0 z-50 bg-app-scrim" data-do=(self.close) {}
            div role="dialog" aria-modal="true" aria-labelledby=(title) aria-describedby=[(!self.about.is_empty()).then_some(&about)]
                data-escape=(self.close)
                class={ "fixed z-50 flex flex-col border border-app-border-bright bg-app-bg-subtle text-app-text shadow-app " (place) } {
                div class="flex items-start justify-between gap-3 border-b border-app-border px-4 py-3" {
                    @if let Some(back) = self.back {
                        (IconBtn { icon: Some(icons::ARROW_LEFT), label: t().s("back", "Back"), press: back, class: "-ms-1.5 rtl-flip", ..IconBtn::default() }.html())
                    }
                    div class="min-w-0 flex-1" {
                        h2 id=(title) class="tf2hud-title truncate text-xl" { (self.title) }
                        @if !self.about.is_empty() { p id=(about) class="mt-0.5 text-xs text-app-text-muted" { (self.about) } }
                    }
                    (IconBtn { icon: Some(icons::X), label: t().s("close", "Close"), press: self.close.to_owned(), ..IconBtn::default() }.html())
                }
                div class="min-h-0 flex-1 overflow-y-auto px-4 py-3" { (inside) }
                @if let Some(foot) = foot {
                    div class="flex flex-wrap items-center justify-end gap-2 border-t border-app-border px-4 py-3" { (foot) }
                }
            }
        }
    }
}

/// Asks before something that cannot be taken back.
pub fn confirm(title: &str, about: &str, yes: &str, danger: bool, close: &str, act: String) -> Html {
    use crate::{Btn, Kind};
    let foot = html! {
        (Btn { kind: Kind::Ghost, text: t().s("cancel", "Cancel"), press: close.to_owned(), ..Btn::default() }.html())
        (Btn { kind: if danger { Kind::Danger } else { Kind::Primary }, text: yes, press: act, ..Btn::default() }.html())
    };
    Modal { title, close, ..Modal::default() }
        .html(html! { p class="text-sm text-app-text-muted" { (about) } }, Some(foot))
}
