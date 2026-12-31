//! The top bar and what it holds (`MedTopBar.tsx`, `HeaderActions.tsx`, `NavDrawer.tsx`).

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use super::source::{SourceToggle, drawer_rows};
use super::theme::ThemeToggle;
use crate::app::{Med, Route, use_med};

/// The member's places: address, icon, key and English, and the page it is current on.
fn places() -> [(&'static str, Icon, &'static str, Option<Route>); 5] {
    let t = use_t("medschools");
    [
        ("/med/tracker", Icon::CalendarCheck, t.s("shell-mine-cycle", "My cycle"), Some(Route::Tracker)),
        ("/med/lists", Icon::ListChecks, t.s("shell-mine-lists", "My school lists"), Some(Route::Lists)),
        ("/med/stats", Icon::BarChart3, t.s("shell-mine-stats", "My stats"), Some(Route::Stats)),
        ("/med/lists#preferences", Icon::SlidersHorizontal, t.s("shell-mine-prefs", "Preferences"), None),
        ("/med/ask", Icon::MessageCircleQuestion, t.s("shell-mine-ask", "Ask about schools"), Some(Route::Ask)),
    ]
}

fn mine(route: Route) -> bool {
    matches!(route, Route::Tracker | Route::Lists | Route::Build | Route::Stats | Route::Ask)
}

#[component]
pub(super) fn TopBar() -> impl IntoView {
    let med = use_med();
    let t = use_t("medschools");
    let name = t.s("shell-app-name", "RMH Med Schools");
    let index = med.route == Route::Index;
    let lead = if index {
        view! {
            <a href="/" class="medapp-round medapp-bar__lead" aria-label=t.s("shell-home", "RMH home")>
                {icon(Icon::House, "size-5")}
            </a>
        }
        .into_any()
    } else {
        view! {
            <a href="/med" class="medapp-round medapp-bar__lead" aria-label=t.s("shell-back-schools", "Back to all schools")>
                {icon(Icon::ArrowLeft, "size-5 rtl:-scale-x-100")}
            </a>
        }
        .into_any()
    };
    view! {
        <header class="medapp-bar">
            <Drawer />
            {lead}
            {if index {
                view! { <h1 class="medapp-title">{name}</h1> }.into_any()
            } else {
                view! { <span class="medapp-title">{name}</span> }.into_any()
            }}
            <Actions />
        </header>
    }
}

#[component]
fn Actions() -> impl IntoView {
    let med = use_med();
    let t = use_t("medschools");
    let round = |to: &'static str, what: Icon, label: &'static str| {
        view! {
            <a href=to class="medapp-round" aria-label=label title=label>
                {icon(what, "size-4.5")}
            </a>
        }
    };
    view! {
        <div class="medapp-bar__actions" role="group" aria-label=t.s("shell-actions-label", "Go to")>
            <SourceToggle />
            {(med.route != Route::Practice)
                .then(|| round("/med/practice", Icon::Mic, t.s("shell-practice", "Interview practice")))}
            {(med.route != Route::Live).then(|| round("/med/live", Icon::Activity, t.s("shell-live", "Live activity")))}
            <Profile med=med />
            <ThemeToggle />
        </div>
    }
}

/// The member's places in a menu; signed out, a link to sign in that returns here.
#[component]
fn Profile(med: Med) -> impl IntoView {
    let t = use_t("medschools");
    let label = t.s("shell-mine-label", "My cycle and lists");
    let Some(user) = med.user.get_value() else {
        return view! {
            <a
                href=move || med.login()
                class="medapp-round"
                aria-label=t.s("shell-mine-signin", "Sign in to see your cycle and lists")
                title=label
            >
                {icon(Icon::UserRound, "size-4.5")}
            </a>
        }
        .into_any();
    };
    let open = RwSignal::new(false);
    let button = NodeRef::<leptos::html::Button>::new();
    let shut = move || {
        open.set(false);
        if let Some(button) = button.get_untracked() {
            let _ = button.focus();
        }
    };
    let mut class = String::from("medapp-round");
    if mine(med.route) {
        class.push_str(" medapp-round--current");
    }
    if user.image.is_some() {
        class.push_str(" medapp-round--avatar");
    }
    let face = match user.image {
        Some(image) => view! { <img src=image alt="" width="44" height="44" /> }.into_any(),
        None => icon(Icon::UserRound, "size-4.5").into_any(),
    };
    view! {
        <span class="relative inline-flex">
            <button
                node_ref=button
                type="button"
                class=class
                aria-label=label
                title=label
                aria-haspopup="menu"
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.update(|o| *o = !*o)
            >
                {face}
            </button>
            <Show when=move || open.get()>
                <div class="fixed inset-0 z-40" on:click=move |_| open.set(false)></div>
                <div
                    role="menu"
                    aria-label=label
                    class="medapp-menu absolute end-0 top-full z-50 mt-2 w-60"
                    on:keydown=move |e: leptos::ev::KeyboardEvent| {
                        if e.key() == "Escape" {
                            shut();
                        }
                    }
                >
                    {places()
                        .into_iter()
                        .map(|(to, what, name, route)| {
                            let current = route == Some(med.route);
                            view! {
                                <a
                                    role="menuitem"
                                    href=to
                                    class=if current {
                                        "flex min-h-10 items-center gap-2 rounded-[10px] px-3 font-semibold"
                                    } else {
                                        "flex min-h-10 items-center gap-2 rounded-[10px] px-3"
                                    }
                                    aria-current=current.then_some("page")
                                    on:click=move |_| open.set(false)
                                >
                                    {icon(what, "size-4")}
                                    <span>{name}</span>
                                </a>
                            }
                        })
                        .collect_view()}
                </div>
            </Show>
        </span>
    }
    .into_any()
}

/// Under 600px the bar's actions are one button and this drawer from the start edge.
#[component]
fn Drawer() -> impl IntoView {
    let med = use_med();
    let t = use_t("medschools");
    let menu = t.s("shell-menu", "Menu");
    let dialog = NodeRef::<leptos::html::Div>::new();
    let button = NodeRef::<leptos::html::Button>::new();
    let open = RwSignal::new(false);
    let shut = move || {
        open.set(false);
        if let Some(button) = button.get_untracked() {
            let _ = button.focus();
        }
    };
    // As a modal dialog does: the focus starts on the close button and stays inside, and the page holds still.
    let close = NodeRef::<leptos::html::Button>::new();
    Effect::new(move || {
        if let Some(close) = close.get() {
            let _ = close.focus();
        }
    });
    #[cfg(feature = "hydrate")]
    {
        let hold = |on: bool| {
            if let Some(body) = leptos::prelude::document().body() {
                let style = web_sys::HtmlElement::style(&body);
                let _ = if on {
                    style.set_property("overflow", "hidden")
                } else {
                    style.remove_property("overflow").map(|_| ())
                };
            }
        };
        Effect::new(move |held: Option<bool>| {
            let on = open.get();
            if on || held == Some(true) {
                hold(on);
            }
            on
        });
    }
    let keys = move |e: leptos::ev::KeyboardEvent| {
        if e.key() == "Escape" {
            shut();
        }
        #[cfg(feature = "hydrate")]
        if e.key() == "Tab"
            && let Some(dialog) = dialog.get_untracked()
            && let Ok(all) = dialog.query_selector_all("a[href], button:not([tabindex=\"-1\"])")
        {
            use wasm_bindgen::JsCast;
            let at = |i: u32| all.item(i).and_then(|n| n.dyn_into::<web_sys::HtmlElement>().ok());
            let (Some(first), Some(last)) = (at(0), at(all.length().saturating_sub(1))) else { return };
            let active = leptos::prelude::document().active_element();
            let is = |end: &web_sys::HtmlElement| active.as_ref() == Some(AsRef::<web_sys::Element>::as_ref(end));
            let to = if e.shift_key() { is(&first).then_some(last) } else { is(&last).then_some(first) };
            if let Some(to) = to {
                e.prevent_default();
                let _ = to.focus();
            }
        }
    };
    let link = move |to: String, what: Icon, label: &'static str, current: bool| {
        view! {
            <a
                href=to
                class=if current { "medapp-drawer__item medapp-drawer__item--current" } else { "medapp-drawer__item" }
                aria-current=current.then_some("page")
                on:click=move |_| open.set(false)
            >
                {icon(what, "size-4.5")}
                <span>{label}</span>
            </a>
        }
    };
    view! {
        <button
            node_ref=button
            type="button"
            class="medapp-round medapp-menu-btn"
            aria-label=menu
            title=menu
            aria-haspopup="dialog"
            aria-expanded=move || open.get().to_string()
            on:click=move |_| open.set(true)
        >
            {icon(Icon::Menu, "size-5")}
        </button>
        <Show when=move || open.get()>
            <div class="medapp-drawer__scrim" on:click=move |_| shut()></div>
            <div
                node_ref=dialog
                class="medapp-drawer"
                role="dialog"
                aria-modal="true"
                aria-label=t.s("shell-app-name", "RMH Med Schools")
                tabindex="-1"
                on:keydown=keys
            >
                <div class="medapp-drawer__head">
                    <p class="medapp-drawer__title">{t.s("shell-app-name", "RMH Med Schools")}</p>
                    <button
                        node_ref=close
                        type="button"
                        class="medapp-round"
                        aria-label=t.s("shell-menu-close", "Close menu")
                        on:click=move |_| shut()
                    >
                        {icon(Icon::X, "size-5")}
                    </button>
                </div>
                <nav class="medapp-drawer__body" aria-label=menu>
                    <div class="medapp-drawer__group">
                        {if med.route == Route::Index {
                            link("/".into(), Icon::House, t.s("shell-home", "RMH home"), false)
                        } else {
                            link("/med".into(), Icon::ArrowLeft, t.s("shell-back-schools", "Back to all schools"), false)
                        }}
                    </div>
                    <div class="medapp-drawer__group">
                        {if med.signed_in() {
                            view! {
                                <p class="medapp-drawer__label">{t.s("shell-mine-label", "My cycle and lists")}</p>
                                {places()
                                    .into_iter()
                                    .map(|(to, what, name, route)| link(to.into(), what, name, route == Some(med.route)))
                                    .collect_view()}
                            }
                                .into_any()
                        } else {
                            link(med.login(), Icon::LogIn, t.s("source-menu-signin", "Sign in"), false).into_any()
                        }}
                    </div>
                    <div class="medapp-drawer__group">
                        <p class="medapp-drawer__label">{t.s("shell-drawer-explore", "Explore")}</p>
                        {(med.route != Route::Practice)
                            .then(|| {
                                link("/med/practice".into(), Icon::Mic, t.s("shell-practice", "Interview practice"), false)
                            })}
                        {(med.route != Route::Live)
                            .then(|| link("/med/live".into(), Icon::Activity, t.s("shell-live", "Live activity"), false))}
                    </div>
                    <div class="medapp-drawer__group">
                        <p class="medapp-drawer__label">{t.s("source-toggle-label", "Figures from")}</p>
                        {drawer_rows()}
                    </div>
                </nav>
                <div class="medapp-drawer__foot">
                    <span>{t.s("shell-theme-label", "Dark mode")}</span>
                    <ThemeToggle />
                </div>
            </div>
        </Show>
    }
}
