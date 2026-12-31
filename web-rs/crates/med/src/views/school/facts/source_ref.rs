//! Where a figure comes from, as one quiet icon (`SourceRef.tsx`). Hover or keyboard focus shows the source, a press
//! pins it open and moves focus to "Open source". The attribution line is in the HTML whether or not it is open.

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use crate::web;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct State {
    open: bool,
    pinned: bool,
}

#[derive(Clone, Copy)]
enum Act {
    Peek,
    Press,
    Close,
}

/// `nextSourceRef`: a peek never unpins, a second press on a pinned one closes it.
fn next(state: State, act: Act) -> State {
    match act {
        Act::Peek if state.open => state,
        Act::Peek => State { open: true, pinned: false },
        Act::Press if state.open && state.pinned => State::default(),
        Act::Press => State { open: true, pinned: true },
        Act::Close => State::default(),
    }
}

/// An id for this drawing: the same on the server and in the browser is not needed, only that no two are equal.
fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    format!("medapp-src-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

#[component]
pub fn SourceRef(
    #[prop(into)] name: String,
    #[prop(optional_no_strip)] detail: Option<String>,
    #[prop(optional_no_strip)] note: Option<String>,
    #[prop(optional_no_strip)] quote: Option<String>,
    #[prop(into)] href: String,
    #[prop(into)] attribution: String,
) -> impl IntoView {
    let t = use_t("medschools");
    let id = new_id();
    let state = RwSignal::new(State::default());
    // A close that is waiting is dropped by anything that happens after it.
    let waiting = StoredValue::new(0_u32);
    let cancel = move || waiting.update_value(|n| *n += 1);
    let closed_at = StoredValue::new(0.0_f64);
    let trigger = NodeRef::<leptos::html::Button>::new();
    let link = NodeRef::<leptos::html::A>::new();
    let wrap = NodeRef::<leptos::html::Span>::new();
    let close = move || {
        closed_at.set_value(web::now());
        cancel();
        let _ = state.try_update(|s| *s = next(*s, Act::Close));
    };
    let close_soon = move || {
        if state.get_untracked().pinned {
            return;
        }
        cancel();
        let this = waiting.get_value();
        web::later(160, move || {
            if waiting.try_get_value() == Some(this) {
                close();
            }
        });
    };
    let peek = move || state.update(|s| *s = next(*s, Act::Peek));
    Effect::new(move || {
        let s = state.get();
        if s.open && s.pinned {
            web::later(0, move || {
                if let Some(link) = link.try_get_untracked().flatten() {
                    let _ = link.focus();
                }
            });
        }
    });
    // A press outside and Escape shut it.
    #[cfg(feature = "hydrate")]
    {
        use wasm_bindgen::JsCast;
        let document = leptos::prelude::document();
        let down = site_ui::browser::dom::on(&document, "pointerdown", move |e| {
            let at = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
            let outside = wrap.try_get_untracked().flatten().is_some_and(|w| !w.contains(at.as_ref()));
            if outside && state.try_get_untracked().is_some_and(|s| s.open) {
                close();
            }
        });
        let key = site_ui::browser::dom::on(&document, "keydown", move |e| {
            let escape = e.dyn_ref::<web_sys::KeyboardEvent>().is_some_and(|k| k.key() == "Escape");
            if escape && state.try_get_untracked().is_some_and(|s| s.open) {
                close();
                if let Some(trigger) = trigger.get_untracked() {
                    let _ = trigger.focus();
                }
            }
        });
        let held = StoredValue::new_local(Some((down, key)));
        on_cleanup(move || held.dispose());
    }
    let label = t.s("source-ref-label", "Source: {{name}}").replace("{{name}}", &name);
    let open_label = t.s("source-ref-open-label", "Source: {{name}}, opens in a new tab").replace("{{name}}", &name);
    let attr_id = format!("{id}-attr");
    let panel_label = label.clone();
    view! {
        <span node_ref=wrap class="medapp-srcref-wrap" style="position:relative">
            <button
                node_ref=trigger
                type="button"
                class="medapp-srcref"
                aria-label=label
                aria-describedby=attr_id.clone()
                aria-haspopup="dialog"
                aria-expanded=move || state.get().open.to_string()
                data-slot="med-source-ref"
                data-href=href.clone()
                on:pointerenter=move |e| {
                    if e.pointer_type() == "mouse" {
                        cancel();
                        peek();
                    }
                }
                on:pointerleave=move |e| {
                    if e.pointer_type() == "mouse" {
                        close_soon();
                    }
                }
                on:focus=move |_| {
                    // The focus handed back by closing is not the reader asking again.
                    let again = web::now() - closed_at.get_value() < 400.0;
                    #[cfg(feature = "hydrate")]
                    if !again && trigger.get_untracked().is_some_and(|b| b.matches(":focus-visible").unwrap_or(false)) {
                        peek();
                    }
                    #[cfg(not(feature = "hydrate"))]
                    let _ = (again, peek);
                }
                on:blur=move |_| {
                    if !state.get_untracked().pinned {
                        close_soon();
                    }
                }
                on:click=move |_| {
                    cancel();
                    state.update(|s| *s = next(*s, Act::Press));
                }
            >
                {icon(Icon::BookOpen, "size-4")}
            </button>
            <span id=attr_id class="sr-only">
                {attribution}
            </span>
            <div
                role="dialog"
                aria-label=panel_label
                class="medapp-menu medapp-menu--pop w-72"
                style="position:absolute;inset-block-start:100%;inset-inline-end:0;z-index:50"
                hidden=move || !state.get().open
            >
                <div
                    class="medapp-srcpop"
                    data-med-source-pop=""
                    on:pointerenter=move |_| cancel()
                    on:pointerleave=move |e| {
                        if e.pointer_type() == "mouse" {
                            close_soon();
                        }
                    }
                >
                    <p class="medapp-srcpop__name">{name}</p>
                    {detail.map(|d| view! { <p class="medapp-srcpop__meta">{d}</p> })}
                    {quote.map(|q| view! { <blockquote class="medapp-srcpop__quote">{q}</blockquote> })}
                    {note.map(|n| view! { <p class="medapp-srcpop__meta">{n}</p> })}
                    <a
                        node_ref=link
                        href=href
                        target="_blank"
                        rel="noopener noreferrer"
                        class="medapp-srcpop__link"
                        aria-label=open_label
                    >
                        {t.s("source-ref-open", "Open source")}
                        {icon(Icon::ExternalLink, "size-3.5")}
                    </a>
                </div>
            </div>
        </span>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_pins_and_a_second_closes() {
        let pinned = next(next(State::default(), Act::Peek), Act::Press);
        assert_eq!(pinned, State { open: true, pinned: true });
        assert_eq!(next(pinned, Act::Peek), pinned);
        assert_eq!(next(pinned, Act::Press), State::default());
    }
}
