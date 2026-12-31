//! The steps that were made, each of which can be gone back to (`HistoryPanel.tsx`).

use kit::{Html, act, html};
use tf2_ui::icons;
use tf2_ui::{IconBtn, empty_note, panel_head, t};

use crate::Msg;
use crate::core::Core;

pub fn view(core: &Core) -> Html {
    let t = t();
    let (past, future) = (&core.project.past, &core.project.future);
    // The newest on top: what was undone, the present, and what was before it.
    let row = |steps: isize, label: &str, at: f64| {
        let look = if steps > 0 { "text-app-text-dim" } else { "text-app-text-muted" };
        html! {
            li data-key=(steps) {
                button type="button" data-do=(act(&Msg::Travel(steps))) class={ "flex w-full items-center justify-between gap-3 px-3 py-1.5 text-start text-xs hover:bg-app-surface-hover pointer-coarse:min-h-11 " (look) } {
                    span class="truncate" { (label) }
                    span class="shrink-0 text-[11px] text-app-text-dim" { (tf2_ui::dates::hour(at)) }
                }
            }
        }
    };
    html! {
        section class="flex h-full min-h-0 flex-col" aria-label=(t.s("history", "History")) {
            (panel_head(t.s("history", "History"), html! {
                (IconBtn { icon: Some(icons::UNDO_2), label: t.s("undo", "Undo"), off: past.is_empty(), press: act(&Msg::Undo), ..IconBtn::default() }.html())
                (IconBtn { icon: Some(icons::REDO_2), label: t.s("redo", "Redo"), off: future.is_empty(), press: act(&Msg::Redo), ..IconBtn::default() }.html())
            }))
            p class="border-b border-app-border px-3 py-1.5 text-[11px] text-app-text-dim" {
                (t.s("history-hint", "Ctrl+Z undo · Ctrl+Shift+Z redo · click a step to jump to it"))
            }
            div class="min-h-0 flex-1 overflow-y-auto" {
                @if past.is_empty() && future.is_empty() {
                    (empty_note(t.s("history-empty", "Your edits will appear here.")))
                } @else {
                    ol {
                        @for (at, step) in future.iter().enumerate().rev() { (row(at as isize + 1, &step.label, step.at)) }
                        li data-key="now" aria-current="step" class="bg-app-accent-dim px-3 py-1.5 text-xs font-semibold text-app-text" { (t.s("current-state", "Current state")) }
                        @for (at, step) in past.iter().rev().enumerate() { (row(-(at as isize) - 1, &step.label, step.at)) }
                    }
                }
            }
        }
    }
}
