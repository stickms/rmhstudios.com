//! `GeneratingState.tsx`: the wait for the writer. The status lines change by the sheet alone (`.vc-step`), one every
//! 1.6 s, and the last stays; so no screen has to count for it.

use kit::{Html, html};

/// `fill` for a whole screen, else what stands over one.
pub fn generating(title: &str, steps: &[&str], note: &str, fill: bool) -> Html {
    let size = if fill { "min-h-[100dvh]" } else { "h-full w-full" };
    html! {
        div class={ "vc-generating flex flex-col items-center justify-center gap-5 px-8 text-center " (size) }
            data-key=(title) role="status" {
            div class="vc-quill text-3xl" style="color:#c4a35a" aria-hidden="true" { "✦" }
            h2 class="text-2xl tracking-wide" style="font-family:var(--font-cinzel, serif);color:#e8e0d0" { (title) }
            div class="h-6 relative w-full max-w-sm" {
                @for (i, step) in steps.iter().enumerate() {
                    p class={ "absolute inset-x-0 text-sm italic " (if i + 1 == steps.len() { "vc-step vc-step--last" } else { "vc-step" }) }
                        style={ "color:#a89888;animation-delay:" (kit::js::short(i as f64 * 1.6)) "s" } { (step) }
                }
            }
            div class="w-full max-w-xs h-1.5 rounded-full overflow-hidden" style="background-color:rgba(196,163,90,0.12)" aria-hidden="true" {
                div class="vc-bar h-full w-1/3 rounded-full" style="background:linear-gradient(90deg, transparent, #c4a35a, transparent)" {}
            }
            @if !note.is_empty() {
                p class="text-xs max-w-xs" style="color:#6f6657" { (note) }
            }
        }
    }
}
