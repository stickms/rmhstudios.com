//! A list with a field to search it (`SearchSelect` of `ui.tsx`): paints, effects, war paints, animations.

use kit::{Html, act, html};
use tf2_ui::{FIELD, Float, icon, icons};

use crate::{Msg, Shared};

/// Drawn at once. More come as the end of the list does.
const PART: usize = 60;

pub struct Finder {
    text: String,
    shown: usize,
}

impl Default for Finder {
    fn default() -> Self {
        Self { text: String::new(), shown: PART }
    }
}

impl Finder {
    pub fn typed(&mut self, text: String) {
        *self = Self { text, ..Self::default() };
    }
    pub fn more(&mut self) {
        self.shown += PART;
    }
}

pub struct Line<'a> {
    pub id: i32,
    pub label: &'a str,
    /// A paint's colour.
    pub color: Option<&'a str>,
}

impl<'a> Line<'a> {
    pub fn new(id: i32, label: &'a str) -> Self {
        Self { id, label, color: None }
    }
}

pub struct Search<'a> {
    pub id: &'a str,
    /// The control's name.
    pub label: &'a str,
    /// The line that chooses nothing.
    pub none: &'a str,
    pub hint: &'a str,
    pub chosen: Option<Line<'a>>,
}

fn dot(color: Option<&str>) -> Html {
    html! {
        @if let Some(color) = color {
            span aria-hidden="true" class="size-3 shrink-0 rounded-full border border-app-border-bright" style={ "background:" (color) } {}
        }
    }
}

impl<'a> Search<'a> {
    /// `lines` is asked only while the list is open. `pick` is what choosing one does, and closing the list is part of it.
    pub fn html(
        self,
        shared: &Shared,
        lines: impl FnOnce() -> Vec<Line<'a>>,
        pick: impl Fn(Option<i32>) -> String,
    ) -> Html {
        self.with(shared, shared.is_open(self.id).then(lines), &pick)
    }

    /// Once for all lists: a copy for each is 2 KB.
    fn with(&self, shared: &Shared, lines: Option<Vec<Line>>, pick: &dyn Fn(Option<i32>) -> String) -> Html {
        let open = lines.is_some();
        let label = self.chosen.as_ref().map_or(self.none, |line| line.label);
        html! {
            button type="button" id=(self.id) aria-haspopup="listbox" aria-expanded=(if open { "true" } else { "false" })
                aria-label={ (self.label) ": " (label) } data-do=(act(&Msg::Menu(self.id.into()))) data-menu-button
                class={ (FIELD) "flex h-8 w-full items-center justify-between gap-2 text-start" } {
                span class="flex min-w-0 items-center gap-2" {
                    (dot(self.chosen.as_ref().and_then(|line| line.color)))
                    span class=(if self.chosen.is_some() { "truncate" } else { "truncate text-app-text-dim" }) { (label) }
                }
                (icon(icons::CHEVRON_DOWN, "size-3.5 shrink-0 text-app-text-dim"))
            }
            @if let Some(lines) = lines { (self.list(&shared.finder, lines, pick)) }
        }
    }

    fn list(&self, finder: &Finder, lines: Vec<Line>, pick: &dyn Fn(Option<i32>) -> String) -> Html {
        let text = finder.text.trim().to_lowercase();
        let found: Vec<_> = lines.into_iter().filter(|line| line.label.to_lowercase().contains(&text)).collect();
        // Enter takes the first of what a search left.
        let first = found.first().filter(|_| !text.is_empty()).map(|line| pick(Some(line.id)));
        let chosen = self.chosen.as_ref().map(|line| line.id);
        let line = |id: Option<i32>, label: &str, color: Option<&str>| {
            let on = id == chosen;
            html! {
                button type="button" role="option" tabindex="-1" aria-selected=(if on { "true" } else { "false" }) data-do=(pick(id))
                    data-key={ "line-" (id.map_or_else(String::new, |id| id.to_string())) }
                    class={ "flex w-full items-center gap-2 rounded-app-sm px-2 py-1.5 text-start text-xs hover:bg-app-surface-hover focus-visible:bg-app-surface-hover pointer-coarse:min-h-11 pointer-coarse:text-sm " (if id.is_none() { "text-app-text-dim" } else { "text-app-text" }) } {
                    (dot(color))
                    span class="min-w-0 flex-1 truncate" { (label) }
                    @if on { (icon(icons::CHECK, "size-3.5 shrink-0 text-app-accent-text")) }
                }
            }
        };
        let close = act(&Msg::Close);
        Float { beside: self.id, label: self.label, width: 300, close: &close, class: "p-2" }.html(html! {
            div data-menu {
                div class="relative mb-2" {
                    (icon(icons::SEARCH, "pointer-events-none absolute start-2 top-1/2 size-3.5 -translate-y-1/2 text-app-text-dim"))
                    input type="search" value=(finder.text) placeholder=(self.hint) aria-label=(self.hint) autocomplete="off"
                        data-input=(r#"{"Find":"$value"}"#) data-enter=[first] class={ (FIELD) "h-8 w-full ps-7" };
                }
                div role="listbox" aria-label=(self.label) class="max-h-64 overflow-y-auto overscroll-contain" {
                    @if text.is_empty() { (line(None, self.none, None)) }
                    @for one in found.iter().take(finder.shown) { (line(Some(one.id), one.label, one.color)) }
                    @if found.len() > finder.shown {
                        div data-key={ "end-" (finder.shown) } data-seen=(act(&Msg::FindMore)) aria-hidden="true" class="h-px" {}
                    }
                    @if found.is_empty() { p class="px-2 py-3 text-center text-xs text-app-text-dim" { "—" } }
                }
            }
        })
    }
}
