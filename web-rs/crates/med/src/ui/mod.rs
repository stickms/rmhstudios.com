//! The pieces the med pages share (`features/medschools/ui/`), with React's classes, so `medschools.css` draws both.

pub mod controls;
mod crest;
pub mod feed;
pub mod filters;
pub mod labels;
pub mod listbox;
pub mod practice;
pub mod rows;
pub mod save;
pub mod status;
pub mod when;

use leptos::prelude::*;
use site_ui::i18n::use_t;

pub use crest::SchoolCrest;

use crate::app::use_med;

/// A page's own heading (`shell/PageHead.tsx`): one `<h1>`, a line under it, and on a school page its crest and actions.
#[component]
pub fn PageHead(
    #[prop(into)] title: TextProp,
    #[prop(optional, into)] sub: Option<AnyView>,
    #[prop(optional, into)] crest: Option<AnyView>,
    #[prop(optional, into)] actions: Option<AnyView>,
) -> impl IntoView {
    let text = view! {
        <h1>{move || title.get()}</h1>
        {sub.map(|sub| view! { <p class="medapp-sub">{sub}</p> })}
    };
    match (crest, actions) {
        (None, None) => view! { <header class="medapp-pagehead">{text}</header> }.into_any(),
        (None, Some(actions)) => view! {
            <header class="medapp-pagehead medapp-pagehead--action">
                <div class="medapp-pagehead__text">{text}</div>
                <div class="medapp-pagehead__actions">{actions}</div>
            </header>
        }
        .into_any(),
        (crest, actions) => view! {
            <header class="medapp-pagehead medapp-pagehead--school">
                {crest}
                <div class="medapp-pagehead__text">{text}</div>
                {actions.map(|actions| view! { <div class="medapp-pagehead__actions">{actions}</div> })}
            </header>
        }
        .into_any(),
    }
}

/// An empty or failed state (`MedEmpty.tsx`).
#[component]
pub fn MedEmpty(
    #[prop(into)] title: String,
    #[prop(optional, into)] description: Option<String>,
    #[prop(optional, into)] action: Option<AnyView>,
    #[prop(optional, into)] on_retry: Option<Callback<()>>,
) -> impl IntoView {
    let t = use_t("medschools");
    let actions = (action.is_some() || on_retry.is_some()).then(|| {
        view! {
            <div class="medapp-actions">
                {action}
                {on_retry
                    .map(|retry| {
                        view! {
                            <button type="button" class="medapp-btn" on:click=move |_| retry.run(())>
                                {t.s("retry", "Try again")}
                            </button>
                        }
                    })}
            </div>
        }
    });
    view! {
        <div class="medapp-panel medapp-empty-state">
            <p class="medapp-empty">{title}</p>
            {description.map(|d| view! { <p class="medapp-meta">{d}</p> })}
            {actions}
        </div>
    }
}

/// "Sign in to see this" (`MedSignedOut.tsx`); signing in returns here.
#[component]
pub fn MedSignedOut(#[prop(into)] title: String, #[prop(optional, into)] description: Option<String>) -> impl IntoView {
    let med = use_med();
    view! {
        <div class="medapp-panel medapp-empty-state" data-slot="med-signed-out">
            <h2 class="medapp-h2">{title}</h2>
            {description.map(|d| view! { <p class="medapp-meta">{d}</p> })}
            <div class="medapp-actions">
                <a href=move || med.login() class="medapp-btn medapp-btn--primary" data-variant="primary">
                    {use_t("medschools").s("signed-out-action", "Sign in")}
                </a>
            </div>
        </div>
    }
}
