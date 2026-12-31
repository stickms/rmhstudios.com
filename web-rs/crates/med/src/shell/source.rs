//! The reader's CycleTrack / Admit.org choice (`useSourcePref.ts`, `SourceToggle.tsx`): the address, else this device,
//! else CycleTrack. It never sums sources; only `source=admit` is asked of the API.

use leptos::prelude::*;
use site_ui::i18n::use_t;

use crate::app::{Med, Route};
use crate::web;

const KEY: &str = "rmh-medschool-source";

#[derive(Clone, Copy)]
pub struct Source {
    /// What this device holds, read once the page is on: whether it is `admit`.
    device: RwSignal<Option<bool>>,
    med: Med,
}

impl Source {
    pub(crate) fn provide(med: Med) {
        let device = RwSignal::new(None);
        Effect::new(move || device.set((web::stored(KEY).as_deref() == Some("admit")).then_some(true)));
        provide_context(Self { device, med });
    }

    fn url(&self) -> Option<bool> {
        match self.med.param("source")?.to_ascii_lowercase().as_str() {
            "admit" => Some(true),
            "cycletrack" => Some(false),
            _ => None,
        }
    }

    pub fn admit(&self) -> bool {
        self.url().or_else(|| self.device.get()).unwrap_or(false)
    }

    /// `Some("admit")` when the API is to be asked for it.
    pub fn param(&self) -> Option<&'static str> {
        self.admit().then_some("admit")
    }

    /// `ADMIT` or `CYCLETRACK`: the source that is primary where it has data.
    pub fn primary(&self) -> &'static str {
        if self.admit() { "ADMIT" } else { "CYCLETRACK" }
    }

    pub fn choose(&self, admit: bool) {
        let same = admit == self.admit();
        web::store(KEY, admit.then_some("admit"));
        self.device.set(admit.then_some(true));
        // The index and a school page follow it in their address; a school's `source` is upper case.
        let value = match self.med.route {
            Route::Index => admit.then_some("admit"),
            Route::School => admit.then_some("ADMIT"),
            _ => return,
        };
        if !same {
            self.med.set_query(&[("source", value)], false);
        }
    }
}

pub fn use_source() -> Source {
    expect_context::<Source>()
}

/// The two sources' own marks (`SourceGlyph.tsx`, which says where they are from), in `currentColor`.
const MARKS: [&str; 2] = [
    "M5.25 0H18.75A5.25 5.25 0 0 1 24 5.25V18.75A5.25 5.25 0 0 1 18.75 24H5.25A5.25 5.25 0 0 1 0 18.75V5.25A5.25 5.25 0 0 1 5.25 0ZM11.57 6.99A6.38 6.38 0 1 0 11.57 17.01A1.13 1.13 0 0 0 10.18 15.24A4.13 4.13 0 1 1 10.18 8.76A1.13 1.13 0 0 0 11.57 6.99ZM13.5 5.63H20.63A1.13 1.13 0 0 1 20.63 7.88H18.19V17.63A1.13 1.13 0 0 1 15.94 17.63V7.88H13.5A1.13 1.13 0 0 1 13.5 5.63Z",
    "M12 22.6L5.1 18.6L5 13L0 10.1L0 8.2L12.1 1.4L24 8.3L24 10.1L12 17L8.5 14.9L8.5 13.1L12 15L22.1 9.1L11.9 3.3L1.9 9.1L6.6 11.9L6.7 17.6L11.9 20.6L17.3 17.6L17.3 16.1L19 15.1L19 18.6ZM12.6 12.6L5.9 8.8L7.8 7.9L13.5 11.1L14.2 11.6ZM16.5 10.3L9.8 6.5L11.6 5.5L16.3 8.2L18.1 9.2Z",
];

pub fn glyph(admit: bool, size: u32) -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" width=size height=size aria-hidden="true" focusable="false">
            <path fill="currentColor" fill-rule="evenodd" d=MARKS[usize::from(admit)]></path>
        </svg>
    }
}

pub fn name(admit: bool) -> &'static str {
    if admit { "Admit.org" } else { "CycleTrack" }
}

/// The segmented radio group in the bar, from 600px.
#[component]
pub fn SourceToggle() -> impl IntoView {
    let source = use_source();
    let t = use_t("medschools");
    let label = t.s("source-toggle-label", "Figures from");
    let refs = [NodeRef::<leptos::html::Button>::new(), NodeRef::<leptos::html::Button>::new()];
    let option = move |admit: bool| {
        let checked = move || source.admit() == admit;
        let name = name(admit);
        let keys = move |e: leptos::ev::KeyboardEvent| {
            // Two options: any arrow goes to the other one, Home and End to the ends.
            let next = match e.key().as_str() {
                "ArrowDown" | "ArrowUp" | "ArrowLeft" | "ArrowRight" => !admit,
                "Home" => false,
                "End" => true,
                _ => return,
            };
            e.prevent_default();
            source.choose(next);
            if let Some(button) = refs[usize::from(next)].get_untracked() {
                let _ = button.focus();
            }
        };
        view! {
            <button
                node_ref=refs[usize::from(admit)]
                type="button"
                role="radio"
                aria-checked=move || checked().to_string()
                aria-label=name
                title=t.s("source-toggle-option", "Figures from {{source}}").replace("{{source}}", name)
                tabindex=move || if checked() { "0" } else { "-1" }
                class="medapp-chip medapp-srctoggle__opt"
                on:click=move |_| source.choose(admit)
                on:keydown=keys
            >
                {glyph(admit, 18)}
            </button>
        }
    };
    view! {
        <div role="radiogroup" aria-label=label class="medapp-chips medapp-srctoggle">
            {option(false)}
            {option(true)}
        </div>
    }
}

/// The same choice as rows, in the phone's drawer.
pub(super) fn drawer_rows() -> impl IntoView {
    let source = use_source();
    let label = use_t("medschools").s("source-toggle-label", "Figures from");
    let row = move |admit: bool| {
        view! {
            <button
                type="button"
                role="radio"
                aria-checked=move || (source.admit() == admit).to_string()
                class="medapp-drawer__item"
                on:click=move |_| source.choose(admit)
            >
                {glyph(admit, 18)}
                <span>{name(admit)}</span>
            </button>
        }
    };
    view! { <div role="radiogroup" aria-label=label>{row(false)} {row(true)}</div> }
}
