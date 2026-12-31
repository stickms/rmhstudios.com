//! The shared controls of `components/ui` as the two apps use them, and the pieces both draw.

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::ui::button::{DEFAULT, DEFAULT_SM, GHOST_ICON_SM, GHOST_SM};

use super::state::Search;
use super::types::Place;

pub const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";
pub const TEXTAREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50 resize-none";
pub const LABEL: &str = "mb-2 block text-sm font-medium text-site-text";

pub fn ghost_danger() -> String {
    format!("{} min-h-11 shrink-0", GHOST_SM.replace("text-site-text ", "text-site-danger "))
}

pub fn pill() -> String {
    format!("{} min-h-11 rounded-full", DEFAULT_SM.replace("rounded-site ", ""))
}

pub fn danger_text() -> String {
    DEFAULT.replace("text-site-text ", "text-site-danger ")
}

/// `Spinner`: `color` replaces the accent.
pub fn spinner(size: u8, color: &'static str) -> impl IntoView {
    let label = use_t("c-ui").s("loading", "Loading…");
    view! {
        <span
            class=format!(
                "inline-block shrink-0 align-middle animate-spin motion-reduce:animate-none rounded-full border-2 border-current border-t-transparent opacity-80 {color}",
            )
            style=format!("width:{size}px;height:{size}px")
            role="status"
            aria-label=label
        ></span>
    }
}

/// The inside of a `Button` with a `loading` state: the words keep their room under the ring.
pub fn busy_content(loading: impl Fn() -> bool + Copy + Send + 'static, children: AnyView) -> impl IntoView {
    view! {
        <span data-slot="button-content" class="inline-grid min-w-0 items-center justify-items-center gap-[inherit]">
            <span
                class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]"
                class:opacity-0=loading
            >
                {children}
            </span>
            <span
                class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]"
                class:invisible=move || !loading()
                aria-hidden="true"
            >
                {move || icon(Icon::Loader2, if loading() { "animate-spin" } else { "" })}
            </span>
        </span>
    }
}

/// `IconButton`, `icon-sm` or smaller.
pub fn icon_button(glyph: Icon, label: &'static str, act: &'static str) -> impl IntoView {
    let class = GHOST_ICON_SM
        .replace("size-9 pointer-coarse:size-11", "size-7 pointer-coarse:size-11 [&_svg:not([class*='size-'])]:size-3");
    view! {
        <span role="presentation" class="inline-flex">
            <button type="button" data-slot="button" data-variant="ghost" data-size="icon-xs" class=class aria-label=label data-act=act>
                {icon(glyph, "")}
            </button>
        </span>
    }
}

pub fn switch(
    on: impl Fn() -> bool + Copy + Send + 'static,
    off: impl Fn() -> bool + Copy + Send + 'static,
    labelled: &'static str,
    act: &'static str,
) -> impl IntoView {
    view! {
        <span class="inline-flex shrink-0">
            <button
                type="button"
                role="switch"
                aria-checked=move || on().to_string()
                aria-labelledby=labelled
                data-slot="switch"
                data-act=act
                disabled=off
                class=move || {
                    format!(
                        "relative block h-5 w-11 shrink-0 rounded-full transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] {} {}",
                        if on() { "bg-site-accent in-[.site-shell]:bg-site-text" } else { "bg-site-border" },
                        if off() { "cursor-not-allowed opacity-50" } else { "cursor-pointer" },
                    )
                }
            >
                <span
                    aria-hidden="true"
                    class=move || {
                        format!(
                            "absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] in-[.site-shell]:shadow-none motion-reduce:transition-none {}",
                            if on() { "translate-x-6 rtl:-translate-x-6" } else { "translate-x-0" },
                        )
                    }
                ></span>
            </button>
        </span>
    }
}

pub fn empty_state(title: impl Fn() -> &'static str + Send + 'static) -> impl IntoView {
    view! {
        <div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8">
            <p class="t-heading text-site-text">{title}</p>
        </div>
    }
}

/// `CarsSignIn` (components/rmh-cars/StatusPage.tsx).
pub fn sign_in(
    title: &'static str,
    description: &'static str,
    action: Option<&'static str>,
    back: &'static str,
) -> impl IntoView {
    let action = action.unwrap_or_else(|| use_t("common").s("sign-in", "Sign in"));
    let href = format!("/login?callbackURL={}", back.replace('/', "%2F"));
    view! {
        <section class="rmhc-status">
            <div class="rmhc-wrap">
                <div class="rmhc-frame rmhc-status-panel">
                    <svg class="rmhc-status-door" viewBox="0 0 120 160" aria-hidden="true" focusable="false" fill="none" stroke="#d4af5a" stroke-width="1.5">
                        <path d="M12 156V52a48 48 0 0 1 96 0v104z"></path>
                        <path d="M20 156V54a40 40 0 0 1 80 0v102" stroke-opacity="0.5"></path>
                        <path d="M60 14v142"></path>
                        <rect x="28" y="44" width="26" height="40" rx="2" stroke-opacity="0.6"></rect>
                        <rect x="66" y="44" width="26" height="40" rx="2" stroke-opacity="0.6"></rect>
                        <rect x="28" y="96" width="26" height="42" rx="2" stroke-opacity="0.6"></rect>
                        <rect x="66" y="96" width="26" height="42" rx="2" stroke-opacity="0.6"></rect>
                        <circle cx="60" cy="90" r="4.5" fill="#d4af5a" stroke="none"></circle>
                        <path d="M58 93h4l1.5 9h-7z" fill="#d4af5a" stroke="none"></path>
                        <path d="M4 156h112"></path>
                    </svg>
                    <h1 class="rmhc-title">{title}</h1>
                    <p class="rmhc-lede">{description}</p>
                    <div class="rmhc-hero-actions">
                        <a class="rmhc-cta rmhc-cta-gilt" href=href>{action}</a>
                    </div>
                </div>
            </div>
        </section>
    }
}

/// What the map draws: the endpoints and the driver.
#[derive(Clone, Default, PartialEq)]
pub struct Trip {
    pub pickup: Option<Place>,
    pub dropoff: Option<Place>,
    pub driver: Option<(f64, f64)>,
}

/// `RideMap` with `fill`. The canvas is MapLibre's (`lib/rideshare/map-widget.ts`), which reads `data-map`.
pub fn ride_map(trip: Memo<Trip>) -> impl IntoView {
    let t = use_t("c-rideshare");
    let ready = Memo::new(move |_| trip.with(|m| m.pickup.is_some() && m.dropoff.is_some()));
    let data = move || {
        trip.with(|m| {
            let end = |p: &Option<Place>| p.as_ref().map(|p| serde_json::json!([p.lng, p.lat]));
            serde_json::json!({
                "pickup": end(&m.pickup),
                "dropoff": end(&m.dropoff),
                "driver": m.driver.map(|(lat, lng)| [lng, lat]),
            })
            .to_string()
        })
    };
    let words =
        [t.s("pickup-marker", "Pickup"), t.s("dropoff-marker", "Drop-off"), t.s("driver-marker", "Your driver")];
    let live = move || ready.get() && trip.with(|m| m.driver.is_some());
    let live_words = t.s("driver-location-live", "Driver location (live)");
    let prompts = [
        t.s("choose-dropoff-prompt", "Now choose where you're heading to see your route on the map."),
        t.s("set-pickup-dropoff-prompt", "Set a pickup and drop-off to preview your route on OpenStreetMap."),
    ];
    let chosen = Memo::new(move |_| trip.with(|m| m.pickup.is_some()));
    view! {
        <div class="relative overflow-hidden rounded-site flex h-full flex-col ">
            {move || {
                if ready.get() {
                    view! {
                        <div
                            class="min-h-0 w-full flex-1"
                            data-ride-map=""
                            data-map=data
                            data-pickup-words=words[0]
                            data-dropoff-words=words[1]
                            data-driver-words=words[2]
                        ></div>
                    }
                        .into_any()
                } else {
                    view! {
                        <div class="flex flex-col items-center justify-center gap-3 p-6 text-center min-h-0 flex-1">
                            <div class="rounded-site bg-site-surface-hover p-4">{icon(Icon::Navigation, "h-7 w-7 text-site-text-muted")}</div>
                            <p class="max-w-xs text-sm text-site-text-muted">{move || prompts[usize::from(!chosen.get())]}</p>
                        </div>
                    }
                        .into_any()
                }
            }}
            {move || {
                live()
                    .then(|| view! { <p class="rd-map-live">{icon(Icon::Car, "h-3.5 w-3.5")} " " {live_words}</p> })
            }}
        </div>
    }
}

/// `LocationSearch`. Its list of answers is the browser's, at the end of `<body>` as React's portal puts it.
pub fn location_search(
    search: Search,
    label: &'static str,
    placeholder: &'static str,
    dot: &'static str,
    saved: Option<RwSignal<Vec<Place>>>,
) -> impl IntoView {
    let t = use_t("c-rideshare");
    let name = search.name;
    let chosen = Memo::new(move |_| search.value.with(|v| v.as_ref().map(|p| p.label.clone())));
    let clear = t.with("clear-label", "Clear {{label}}", &[("label", &label)]).into_owned();
    let searching = t.s("searching", "Searching…");
    let current = t.s("current-location", "Current location");
    let short = Memo::new(move |_| search.query.with(|q| q.trim().encode_utf16().count() < 3));
    view! {
        <div class="relative" data-search=name>
            <span class=LABEL>{label}</span>
            {move || match chosen.get() {
                Some(value) => {
                    view! {
                        <div class="surface-field flex min-h-11 items-center gap-2 rounded-site-sm px-3 py-2">
                            <span class=format!("h-2.5 w-2.5 shrink-0 rounded-full {dot}")></span>
                            <span class="min-w-0 flex-1 truncate text-sm text-site-text" title=value.clone()>{value.clone()}</span>
                            <button
                                type="button"
                                data-slot="button"
                                data-variant="ghost"
                                data-size="icon-sm"
                                class=format!("{} shrink-0", GHOST_ICON_SM.replace("text-site-text ", "text-site-text-muted "))
                                aria-label=clear.clone()
                                data-act=format!("clear|{name}")
                            >
                                {icon(Icon::X, "")}
                            </button>
                        </div>
                    }
                        .into_any()
                }
                None => {
                    view! {
                        <div class="relative">
                            <span aria-hidden="true" class=format!("absolute start-3 top-1/2 h-2.5 w-2.5 -translate-y-1/2 rounded-full {dot}")></span>
                            <input
                                data-slot="input"
                                type="text"
                                class=format!("{INPUT} ps-8 pe-9")
                                prop:value=move || search.query.get()
                                value=search.query.get_untracked()
                                aria-label=label
                                placeholder=placeholder
                                autocomplete="off"
                                data-field=format!("search|{name}")
                            />
                            {move || {
                                search
                                    .loading
                                    .get()
                                    .then(|| icon(Icon::Loader2, "absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2 animate-spin text-site-text-muted"))
                            }}
                            <span role="status" class="sr-only">{move || search.loading.get().then_some(searching)}</span>
                        </div>
                        {move || {
                            let places = saved.map(|s| s.get()).unwrap_or_default();
                            short
                                .get()
                                .then(|| {
                                    view! {
                                        <div class="mt-2 flex flex-wrap gap-2">
                                            <button
                                                type="button"
                                                data-slot="button"
                                                data-variant="default"
                                                data-size="sm"
                                                class=pill()
                                                data-act=format!("current|{name}")
                                                disabled=move || search.locating.get()
                                            >
                                                {move || {
                                                    if search.locating.get() {
                                                        icon(Icon::Loader2, "animate-spin").into_any()
                                                    } else {
                                                        icon(Icon::LocateFixed, "").into_any()
                                                    }
                                                }}
                                                {current}
                                            </button>
                                            {places
                                                .into_iter()
                                                .map(|p| {
                                                    view! {
                                                        <button
                                                            type="button"
                                                            data-slot="button"
                                                            data-variant="default"
                                                            data-size="sm"
                                                            class=pill()
                                                            data-act=format!("saved|{name}|{}", p.id)
                                                        >
                                                            {icon(Icon::Star, "text-site-warning")}
                                                            " "
                                                            {p.saved}
                                                        </button>
                                                    }
                                                })
                                                .collect_view()}
                                        </div>
                                    }
                                })
                        }}
                    }
                        .into_any()
                }
            }}
            {move || search.error.get().map(|error| view! { <p class="mt-1 text-xs text-site-danger">{error}</p> })}
        </div>
    }
}
