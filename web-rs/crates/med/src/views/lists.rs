//! `/med/lists` (`ui/lists/ListsPage.tsx`): the member's saved lists and, under them, their preferences. Signed out it
//! asks for nothing. Nothing is optimistic except a reorder of the lists.

mod data;
mod import;
mod row;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;
use site_ui::address::Address;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use self::data::{Held, LISTS_PATH, List, Lists, PREFS_PATH, Prefs};
use self::row::{ListSection, PrefsSection, moved};
use crate::app::use_med;
#[cfg(feature = "ssr")]
use crate::query::Cache;
use crate::query::use_query;
use crate::ui::{MedEmpty, MedSignedOut, PageHead};
use crate::views::tracker::net;
use crate::views::tracker::rules;
use crate::views::tracker::widgets::{self, Changed, Loading};
use crate::web;

pub const READY: bool = true;

pub fn asks(_: &Address) -> Vec<String> {
    Vec::new()
}

pub fn member_asks(_: &Address) -> Vec<String> {
    vec![LISTS_PATH.to_owned(), PREFS_PATH.to_owned()]
}

#[cfg(feature = "ssr")]
pub fn head(_: &Address, _: &Cache) -> Option<site_ui::pages::Head> {
    Some(site_ui::pages::Head {
        title: "My lists | RMH Med Schools".to_owned(),
        description: "Your private saved medical school lists and preferences.".to_owned(),
        path: "/med/lists".to_owned(),
        hidden: true,
        ..Default::default()
    })
}

/// The one-field dialog for a list's name, which may not be left empty.
async fn ask_name(title: &'static str, initial: String, confirm: &'static str) -> Option<String> {
    let t = use_t("medschools");
    let label = t.s("lists-new-label", "List name");
    #[cfg(feature = "hydrate")]
    {
        use site_ui::islands::dialogs::{Prompt, prompt};
        let empty = t.s("lists-name-empty", "Give the list a name.");
        return prompt(Prompt {
            title: title.to_owned(),
            label: Some(label.to_owned()),
            initial_value: initial,
            confirm_label: Some(confirm.to_owned()),
            validate: Some(Box::new(move |v| v.trim().is_empty().then(|| empty.to_owned()))),
            ..Prompt::default()
        })
        .await;
    }
    #[cfg(not(feature = "hydrate"))]
    {
        let _ = (title, initial, confirm, label);
        None
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    SignedOut,
    Page,
    Import,
}

#[component]
pub fn ListsPage() -> impl IntoView {
    let med = use_med();
    let t = use_t("medschools");
    let signed_in = med.signed_in();
    let lists = use_query::<Lists>(move || signed_in.then(|| LISTS_PATH.to_owned()));
    let prefs = use_query::<Prefs>(move || signed_in.then(|| PREFS_PATH.to_owned()));
    let changed = Changed(RwSignal::new(0));
    let held = Held { lists, prefs, changed, stale: RwSignal::new(false) };
    provide_context(changed);
    provide_context(held);
    // The lists in the order just chosen, until the server has answered.
    let order = RwSignal::new(None::<Vec<String>>);
    let tracker_note = RwSignal::new(None::<String>);
    // The list import while open: into one list, or a new one (`Some(None)`).
    let importing = RwSignal::new(None::<Option<String>>);

    let all = Memo::new(move |_| {
        let lists = lists.data.get().map(|d| d.lists.clone()).unwrap_or_default();
        match order.get() {
            Some(ids) => ids.iter().filter_map(|id| lists.iter().find(|l| l.id == *id).cloned()).collect(),
            None => lists,
        }
    });
    let ids = Memo::new(move |_| all.with(|a: &Vec<List>| a.iter().map(|l| l.id.clone()).collect::<Vec<_>>()));
    let loaded = Memo::new(move |_| lists.data.with(Option::is_some));
    let can_add = Memo::new(move |_| loaded.get() && ids.with(Vec::len) < rules::LISTS);

    let state = Memo::new(move |_| {
        if !signed_in || lists.error.with(|e| e.as_ref().is_some_and(|e| e.status == 401)) {
            State::SignedOut
        } else if importing.with(Option::is_some) {
            State::Import
        } else {
            State::Page
        }
    });

    let new_list = move || {
        web::spawn(async move {
            let name =
                ask_name(t.s("lists-new-title", "New list"), String::new(), t.s("lists-new-confirm", "Create list"))
                    .await;
            if let Some(name) = name.filter(|n| !n.is_empty()) {
                held.run("POST", LISTS_PATH, Some(json!({ "name": name.trim() }))).await;
            }
        });
    };
    let move_list = move |id: String, by: isize| {
        let current = ids.get_untracked();
        let Some(from) = current.iter().position(|i| *i == id) else { return };
        let Some(next) = moved(current, from, by) else { return };
        order.set(Some(next.clone()));
        web::spawn(async move {
            let sent = net::write("PUT", "/api/medschools/me/list-order", Some(json!({ "ids": next }))).await;
            if let Err(refused) = sent {
                held.stale_order(&refused);
            }
            held.refresh().await;
            let _ = order.try_set(None);
        });
    };

    let actions = move || {
        view! {
            <a href="/med/lists/build" class="medapp-btn">
                {icon(Icon::Sparkles, "size-4")}
                {t.s("lists-build", "Build with AI")}
            </a>
            <button
                type="button"
                class="medapp-btn"
                disabled=move || !can_add.get()
                on:click=move |_| importing.set(Some(None))
            >
                {icon(Icon::FileUp, "size-4")}
                {t.s("lists-import-new", "Import a new list")}
            </button>
            <button
                type="button"
                class="medapp-btn medapp-btn--primary"
                data-variant="primary"
                disabled=move || !can_add.get()
                on:click=move |_| new_list()
            >
                {icon(Icon::Plus, "size-4")}
                {t.s("lists-new", "New list")}
            </button>
        }
        .into_any()
    };
    let title = t.s("lists-title", "My lists");

    let section = move |id: String| {
        let id = StoredValue::new(id);
        let find = move |all: &Vec<List>| all.iter().find(|l| id.with_value(|id| l.id == *id)).cloned();
        let first = all.with_untracked(find)?;
        let list = Memo::new(move |before: Option<&List>| {
            all.with(find).or_else(|| before.cloned()).unwrap_or_else(|| first.clone())
        });
        let at = Memo::new(move |_| ids.with(|ids| id.with_value(|id| ids.iter().position(|i| i == id))));
        Some(view! {
            <ListSection
                list=list
                can_up=Signal::derive(move || at.get().is_some_and(|at| at > 0))
                can_down=Signal::derive(move || at.get().is_some_and(|at| at + 1 < ids.with(Vec::len)))
                on_move=Callback::new(move |by| move_list(id.get_value(), by))
                on_import=Callback::new(move |()| importing.set(Some(Some(id.get_value()))))
                on_tracker_note=Callback::new(move |words| tracker_note.set(Some(words)))
            />
        })
    };

    let page = move || {
        let none = Memo::new(move |_| ids.with(Vec::is_empty));
        view! {
            <PageHead title=title actions=actions() />
            <OnboardingNote />
            {move || {
                if !loaded.get() {
                    return view! { <Loading rows=3 /> }.into_any();
                }
                view! {
                    <div class="medapp-swap">
                        {move || {
                            held.stale
                                .get()
                                .then(|| {
                                    view! {
                                        <p class="medapp-meta mb-4" role="status">
                                            {t
                                                .s(
                                                    "lists-stale",
                                                    "Your lists changed in another tab. Showing the current order.",
                                                )}
                                        </p>
                                    }
                                })
                        }}
                        {move || {
                            tracker_note
                                .get()
                                .map(|words| view! { <p class="medapp-meta mb-4" role="status">{words}</p> })
                        }}
                        {move || {
                            if none.get() {
                                view! {
                                    <MedEmpty
                                        title=t.s("lists-none-title", "No lists yet")
                                        description=t
                                            .s(
                                                "lists-none-body",
                                                "Use the bookmark on a school to save it, or create a list first.",
                                            )
                                    />
                                }
                                    .into_any()
                            } else {
                                view! {
                                    <div class="medapp-sections">
                                        <For each=move || ids.get() key=|id| id.clone() let:id>
                                            {section(id)}
                                        </For>
                                    </div>
                                }
                                    .into_any()
                            }
                        }}
                    </div>
                }
                    .into_any()
            }}
            <PrefsSection />
        }
    };

    move || match state.get() {
        State::SignedOut => view! {
            <PageHead title=title />
            <MedSignedOut
                title=t.s("lists-signed-out-title", "Sign in to keep lists")
                description=t.s("lists-signed-out-body", "Your lists and preferences are private to your account.")
            />
        }
        .into_any(),
        State::Import => {
            let target = importing.get_untracked().flatten().and_then(|id| {
                let find = move |all: &Vec<List>| all.iter().find(|l| l.id == id).cloned();
                let first = all.with_untracked(&find)?;
                Some(Memo::new(move |before: Option<&List>| {
                    all.with(&find).or_else(|| before.cloned()).unwrap_or_else(|| first.clone())
                }))
            });
            view! {
                <PageHead title=title />
                <import::ListImport list=target on_close=Callback::new(move |()| importing.set(None)) />
            }
            .into_any()
        }
        State::Page => page().into_any(),
    }
}

/// "Your stats, if you like": while the member has neither saved stats nor skipped.
#[component]
fn OnboardingNote() -> impl IntoView {
    #[derive(Deserialize)]
    struct Stats {
        onboarding: String,
    }
    let t = use_t("medschools");
    let stats = use_query::<Stats>(|| Some("/api/medschools/me/stats".to_owned()));
    let busy = RwSignal::new(false);
    let pending = Memo::new(move |_| stats.data.get().is_some_and(|s| s.onboarding == "pending"));
    let skip = move || {
        busy.set(true);
        web::spawn(async move {
            let body = json!({ "state": "skipped" });
            match net::call::<Stats>("PUT", "/api/medschools/me/stats/onboarding", Some(body), net::WAIT).await {
                Ok(next) => {
                    let _ = stats.data.try_set(Some(std::sync::Arc::new(next)));
                }
                Err(refused) => widgets::refused(&refused),
            }
            let _ = busy.try_set(false);
        });
    };
    move || {
        pending.get().then(|| {
            view! {
                <aside
                    class="medapp-panel medapp-panel--padded medapp-onboard"
                    aria-labelledby="medschools-onboard-heading"
                >
                    <h2 id="medschools-onboard-heading" class="medapp-h3">
                        {t.s("stats-onboard-heading", "Your stats, if you like")}
                    </h2>
                    <p class="medapp-text">
                        {t.s("stats-intro", "Add what you’re comfortable sharing. It’s private to you.")}
                    </p>
                    <p class="medapp-meta">
                        {t
                            .s(
                                "stats-onboard-why",
                                "With them, the list builder can compare your MCAT and GPA with each school’s published class figures.",
                            )}
                    </p>
                    <div class="medapp-actions">
                        <a href="/med/stats?welcome=1" class="medapp-btn">
                            {t.s("stats-onboard-add", "Add my stats")}
                        </a>
                        <button
                            type="button"
                            class="medapp-btn medapp-btn--tertiary"
                            aria-busy=move || busy.get().then_some("true")
                            disabled=move || busy.get()
                            on:click=move |_| skip()
                        >
                            {t.s("stats-skip", "Skip for now")}
                        </button>
                    </div>
                </aside>
            }
        })
    }
}
