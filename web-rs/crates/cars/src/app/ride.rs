//! The rider app (components/rmh-cars/RidePage.tsx).

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::ui::button::{DEFAULT, GHOST_ICON_SM, GHOST_SM};

use super::calc::{self, CLASSES};
use super::fmt;
use super::state::Rider;
use super::trip::{fare_breakdown, panel, report_button, trip_map};
use super::types::Ride;
use super::ui::{
    INPUT, LABEL, TEXTAREA, Trip, empty_state, ghost_danger, icon_button, location_search, ride_map, sign_in, spinner,
    switch,
};

const BADGE: &str = "inline-flex shrink-0 items-center gap-1 rounded-site-sm border px-1.5 py-px text-caption font-medium whitespace-nowrap [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-3";

/// `STATUS_META`, whose words React does not translate.
fn badge(status: &str) -> impl IntoView + use<> {
    let (label, variant, tone, glyph) = match status {
        "SCHEDULED" => ("Scheduled", "default", "border-site-border text-site-text-muted", None),
        "REQUESTED" => {
            ("Finding a driver", "warning", "border-site-warning text-site-warning", Some(Icon::AlertTriangle))
        }
        "ACCEPTED" => ("Driver on the way", "default", "border-site-border text-site-text-muted", None),
        "IN_PROGRESS" => ("On your trip", "default", "border-site-border text-site-text-muted", None),
        "COMPLETED" => ("Completed", "success", "border-site-success text-site-success", Some(Icon::Check)),
        _ => ("Cancelled", "default", "border-site-border text-site-text-muted", None),
    };
    view! {
        <span data-slot="badge" data-variant=variant class=format!("{BADGE} {tone}")>
            {glyph.map(|g| icon(g, ""))}
            {label}
        </span>
    }
}

/// `RideClassPicker`.
fn picker(s: Rider) -> impl IntoView {
    let t = use_t("c-rideshare");
    let cards = CLASSES
        .iter()
        .map(|c| {
            let on = move || s.class.with(|chosen| chosen == c.id);
            let seats = t.count("class-seat-count", "{{n}} seat", "{{n}} seats", c.seats).replace("{{n}}", &fmt::number(c.seats as f64));
            let fare = move || match s.route.get() {
                Some((meters, seconds)) => fmt::money(calc::fare(Some(meters), Some(seconds), c.id).total),
                None => t.s("class-fare-none", "—").to_owned(),
            };
            view! {
                <button type="button" data-act=format!("class|{}", c.id) aria-pressed=move || on().to_string() class="rd-class" data-on=move || if on() { "yes" } else { "no" }>
                    <span class="rd-class-tick" aria-hidden="true">{move || if on() { "✓" } else { "" }}</span>
                    <span class="rd-class-car" aria-hidden="true">
                        <img src=format!("/images/rmh-cars/ride-{}.webp", c.slug) alt="" width="360" height="216" loading="lazy" decoding="async" />
                    </span>
                    <span class="rd-class-name">{c.name}</span>
                    <span class="rd-class-seats">{seats}</span>
                    <span class="rd-class-fare">{fare}</span>
                </button>
            }
        })
        .collect_view();
    let chosen = move || s.class.with(|id| CLASSES.iter().find(|c| c.id == id).unwrap_or(&CLASSES[0]));
    view! {
        <div class="rd-classes">
            <div class="rd-class-row" role="group" aria-label=t.s("pick-your-ride", "Pick your ride")>{cards}</div>
            <p class="rd-class-desc" aria-live="polite">
                <strong>{move || format!("{}.", chosen().tagline)}</strong>
                " "
                {move || chosen().description}
            </p>
        </div>
    }
}

/// The estimate for the chosen class, in cents.
pub fn estimate(s: Rider) -> Option<f64> {
    s.route.get().map(|(meters, seconds)| s.class.with(|c| calc::fare(Some(meters), Some(seconds), c).total))
}

fn booking(s: Rider, title: &'static str) -> impl IntoView {
    let t = use_t("rideshare");
    let cents = Memo::new(move |_| estimate(s));
    let notes_words = t.s("notes-placeholder", "e.g. I'll be by the main entrance");
    let later = t.s("schedule-for-later", "Schedule for later");
    let both = move || s.pickup.value.with(Option::is_some) && s.dropoff.value.with(Option::is_some);
    let request = move || {
        let class = s.class.with(|c| calc::class_name(c).to_owned());
        if s.scheduling.get() {
            t.with("schedule-ride-button", "Schedule {{rideClass}}", &[("rideClass", &class)]).into_owned()
        } else {
            t.with("request-ride-button", "Request {{rideClass}}", &[("rideClass", &class)]).into_owned()
        }
    };
    view! {
        <div class="rd-sheet-body">
            <h1 class="rd-title">{title}</h1>
            <section class="rd-step" aria-labelledby="rd-where">
                <h2 id="rd-where">{t.s("where-to-heading", "Where to?")}</h2>
                {location_search(s.pickup, t.s("pickup-label", "Pickup"), t.s("pickup-placeholder", "Enter pickup location"), "bg-site-success", Some(s.places))}
                {location_search(s.dropoff, t.s("dropoff-label", "Drop-off"), t.s("dropoff-placeholder", "Enter destination"), "bg-site-accent", Some(s.places))}
                {move || {
                    (s.routing.get() && s.route.get().is_none())
                        .then(|| {
                            view! {
                                <p class="rd-calc" role="status">
                                    {icon(Icon::Loader2, "h-4 w-4 animate-spin")}
                                    " "
                                    {t.s("calculating-route", "Calculating route…")}
                                </p>
                            }
                        })
                }}
            </section>
            <section class="rd-step" aria-labelledby="rd-pick">
                <h2 id="rd-pick">{t.s("pick-your-ride-heading", "Pick your ride")}</h2>
                {picker(s)}
            </section>
            {move || {
                s.route.get().map(|(meters, seconds)| s.class.with(|class| fare_breakdown(Some(meters), Some(seconds), class, true)))
            }}
            <div class="rd-step">
                <label for="ride-notes" class="mb-0 block text-sm font-medium text-site-text">
                    {t.s("notes-label", "Notes for your driver (optional)")}
                </label>
                <textarea
                    data-slot="textarea"
                    dir="auto"
                    id="ride-notes"
                    class=TEXTAREA
                    prop:value=move || s.notes.get()
                    data-field="notes"
                    maxlength="500"
                    rows="2"
                    placeholder=notes_words
                ></textarea>
            </div>
            <div class="rd-step">
                <div class="flex items-center justify-between gap-3">
                    <span id="ride-schedule-label" class="flex items-center gap-2 text-sm font-medium text-site-text">
                        {icon(Icon::CalendarClock, "h-4 w-4 text-site-accent")}
                        " "
                        {later}
                    </span>
                    {switch(move || s.scheduling.get(), || false, "ride-schedule-label", "schedule")}
                </div>
                {move || {
                    s.scheduling
                        .get()
                        .then(|| {
                            view! {
                                <input
                                    data-slot="input"
                                    type="datetime-local"
                                    class=INPUT
                                    prop:value=move || s.scheduled_for.get()
                                    min=move || s.min_time.get()
                                    data-field="when"
                                    aria-label=later
                                />
                            }
                        })
                }}
            </div>
        </div>
        <div class="rd-request">
            <div class="rd-fare-bar">
                <p class="rd-fare-label">
                    <span class="rd-seg">{t.s("estimated-fare", "Estimated fare")}</span>
                    " "
                    <span class="rd-seg rd-seg-class">{move || s.class.with(|c| calc::class_name(c).to_owned())}</span>
                </p>
                <p class="rd-figure" data-size="xl" data-empty=move || if cents.get().is_none() { "yes" } else { "no" }>
                    <span aria-hidden="true">{move || cents.get().map_or_else(|| "$ — —".to_owned(), |_| fmt::money(s.shown.get()))}</span>
                    {move || cents.get().map(|c| view! { <span class="rd-sr">{fmt::money(c)}</span> })}
                </p>
                {move || {
                    cents
                        .get()
                        .is_none()
                        .then(|| view! { <p class="rd-fare-note">{t.s("fare-waiting", "Set a pickup and a drop-off and the fare appears here.")}</p> })
                }}
            </div>
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="default"
                class=format!("{DEFAULT} rd-go")
                data-act="submit"
                disabled=move || !both() || s.submitting.get()
                aria-busy=move || s.submitting.get().then_some("true")
            >
                {super::ui::busy_content(
                    move || s.submitting.get(),
                    view! {
                        {move || icon(if s.scheduling.get() { Icon::CalendarClock } else { Icon::Car }, "")}
                        {request}
                    }
                        .into_any(),
                )}
            </button>
        </div>
    }
}

fn upcoming(s: Rider) -> impl IntoView {
    let t = use_t("rideshare");
    let rides =
        Memo::new(move |_| s.rides.with(|r| r.iter().filter(|r| r.status == "SCHEDULED").cloned().collect::<Vec<_>>()));
    move || {
        let list = rides.get();
        (!list.is_empty()).then(|| {
            view! {
                <section class="rd-step" aria-labelledby="rd-upcoming">
                    <h2 id="rd-upcoming">{t.s("upcoming-rides-heading", "Upcoming rides")}</h2>
                    <ul class="rd-list">
                        {list
                            .into_iter()
                            .map(|ride| {
                                let legs = format!("{} → {}", ride.pickup_label, ride.dropoff_label);
                                view! {
                                    <li>
                                        <div class="rd-trip-head">
                                            <span>{calc::class_name(&ride.ride_class).to_owned()}</span>
                                            <button
                                                type="button"
                                                data-slot="button"
                                                data-variant="ghost"
                                                data-size="sm"
                                                class=ghost_danger()
                                                data-act=format!("unschedule|{}", ride.id)
                                            >
                                                {icon(Icon::XCircle, "")}
                                                " "
                                                {t.s("cancel-button", "Cancel")}
                                            </button>
                                        </div>
                                        {ride
                                            .scheduled_for
                                            .map(|at| {
                                                view! {
                                                    <p class="rd-trip-meta">
                                                        {icon(Icon::Clock, "h-3 w-3")}
                                                        " "
                                                        {fmt::weekday_date_time(&at)}
                                                    </p>
                                                }
                                            })}
                                        <p class="rd-trip-line" title=legs.clone()>
                                            <span>{legs.clone()}</span>
                                        </p>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </section>
            }
        })
    }
}

fn past_ride(ride: Ride) -> impl IntoView {
    let t = use_t("rideshare");
    let ended = ride.completed_at.as_deref().or(ride.cancelled_at.as_deref());
    let ended = ended.and_then(site_ui::dates::Moment::read).map(|at| at.ms());
    let reportable = ride.driver.is_some() && ride.accepted_at.is_some() && calc::reportable_at(ended, fmt::now_ms());
    view! {
        <li>
            <div class="rd-trip-head">
                <span>{calc::class_name(&ride.ride_class).to_owned()}</span>
                {badge(&ride.status)}
            </div>
            <p class="rd-trip-line">
                <span class="rd-dot rd-dot-from" aria-hidden="true"></span>
                <span title=ride.pickup_label.clone()>{ride.pickup_label.clone()}</span>
            </p>
            <p class="rd-trip-line">
                <span class="rd-dot rd-dot-to" aria-hidden="true"></span>
                <span title=ride.dropoff_label.clone()>{ride.dropoff_label.clone()}</span>
            </p>
            <p class="rd-trip-meta">
                {ride
                    .distance_meters
                    .map(|m| {
                        view! {
                            <span class="flex items-center gap-1">{icon(Icon::Route, "h-3 w-3")} " " {fmt::distance(Some(m))}</span>
                        }
                    })}
                {(ride.status == "COMPLETED")
                    .then(|| {
                        view! {
                            <span class="flex items-center gap-1">{icon(Icon::CircleCheck, "h-3 w-3")} " " {t.s("done-label", "Done")}</span>
                        }
                    })}
            </p>
            {reportable.then(|| report_button(&ride.id, "mt-2"))}
        </li>
    }
}

fn history(s: Rider) -> impl IntoView {
    let t = use_t("rideshare");
    let past = Memo::new(move |_| {
        let focus = s.live.focus.get();
        s.rides.with(|r| {
            r.iter().filter(|r| Some(&r.id) != focus.as_ref() && r.status != "SCHEDULED").cloned().collect::<Vec<_>>()
        })
    });
    let none = move || {
        let waiting = s.live.focus.with(Option::is_some) || s.rides.with(|r| r.iter().any(|r| r.status == "SCHEDULED"));
        if waiting {
            t.s("past-trips-placeholder", "Your past trips will appear here.")
        } else {
            t.s("no-rides-yet", "No rides yet.")
        }
    };
    view! {
        <section class="rd-step" aria-labelledby="rd-history">
            <div class="flex items-center justify-between gap-3">
                <h2 id="rd-history">{t.s("ride-history-heading", "Ride history")}</h2>
                {icon_button(Icon::RefreshCw, t.s("refresh-button", "Refresh"), "refresh")}
            </div>
            {move || {
                if s.loading_rides.get() {
                    view! { <div class="flex justify-center py-6">{spinner(20, "text-site-text-muted")}</div> }.into_any()
                } else if past.with(Vec::is_empty) {
                    empty_state(none).into_any()
                } else {
                    view! { <ul class="rd-list">{past.get().into_iter().map(past_ride).collect_view()}</ul> }.into_any()
                }
            }}
        </section>
    }
}

/// `SavedPlaces`.
fn saved_places(s: Rider) -> impl IntoView {
    let t = use_t("c-rideshare");
    let name_words = t.s("name-placeholder", "Home");
    let add_words = t.s("add", "Add");
    view! {
        <div class="py-5">
            <div class="mb-3 flex items-center justify-between">
                <h2 class="site-section-label flex items-center gap-2">
                    {icon(Icon::Star, "h-4 w-4 text-site-warning")}
                    " "
                    {t.s("saved-places", "Saved places")}
                </h2>
                {move || {
                    (!s.adding.get())
                        .then(|| {
                            view! {
                                <button type="button" data-slot="button" data-variant="ghost" data-size="sm" class=format!("{GHOST_SM} min-h-11") data-act="add">
                                    {icon(Icon::Plus, "")}
                                    " "
                                    {add_words}
                                </button>
                            }
                        })
                }}
            </div>
            {move || {
                (s.places.with(Vec::is_empty) && !s.adding.get())
                    .then(|| {
                        view! {
                            <p class="text-sm text-site-text-muted">
                                {t.s("saved-places-empty-hint", "Save Home, Work, or anywhere you go often for one-tap pickup and drop-off.")}
                            </p>
                        }
                    })
            }}
            {move || {
                let places = s.places.get();
                (!places.is_empty())
                    .then(|| {
                        view! {
                            <ul class="space-y-2">
                                {places
                                    .into_iter()
                                    .map(|p| {
                                        let remove = t.with("remove-place", "Remove {{name}}", &[("name", &p.saved)]).into_owned();
                                        view! {
                                            <li class="surface-field flex items-center gap-2 rounded-site-sm px-3 py-2">
                                                {icon(Icon::Star, "h-3.5 w-3.5 shrink-0 text-site-warning")}
                                                <div class="min-w-0 flex-1">
                                                    <div class="text-sm font-medium text-site-text">{p.saved.clone()}</div>
                                                    <div class="truncate text-xs text-site-text-muted" title=p.label.clone()>{p.label.clone()}</div>
                                                </div>
                                                <button
                                                    type="button"
                                                    data-slot="button"
                                                    data-variant="ghost"
                                                    data-size="icon-sm"
                                                    class=format!(
                                                        "{} shrink-0 hover:text-site-danger",
                                                        GHOST_ICON_SM.replace("text-site-text ", "text-site-text-muted "),
                                                    )
                                                    data-act=format!("remove|{}", p.id)
                                                    aria-label=remove
                                                >
                                                    {icon(Icon::Trash2, "")}
                                                </button>
                                            </li>
                                        }
                                    })
                                    .collect_view()}
                            </ul>
                        }
                    })
            }}
            {move || {
                s.adding
                    .get()
                    .then(|| {
                        view! {
                            <div class="surface-field mt-3 space-y-3 rounded-site-sm p-3">
                                <div class="flex items-center justify-between">
                                    <span class="text-sm font-medium text-site-text">{t.s("new-place", "New place")}</span>
                                    <button type="button" data-slot="button" data-variant="ghost" data-size="icon-sm" class=GHOST_ICON_SM data-act="add-cancel" aria-label=t.s("cancel", "Cancel")>
                                        {icon(Icon::X, "")}
                                    </button>
                                </div>
                                <div>
                                    <label for="saved-place-name" class=LABEL>{t.s("name-label", "Name")}</label>
                                    <input
                                        data-slot="input"
                                        id="saved-place-name"
                                        class=INPUT
                                        prop:value=move || s.place_name.get()
                                        data-field="place-name"
                                        maxlength="40"
                                        placeholder=name_words
                                    />
                                </div>
                                {location_search(s.place, t.s("location-label", "Location"), t.s("location-placeholder", "Search for the address"), "bg-site-accent", None)}
                                <button
                                    type="button"
                                    data-slot="button"
                                    data-variant="default"
                                    data-size="default"
                                    class=format!("{DEFAULT} w-full")
                                    data-act="save-place"
                                    disabled=move || s.saving.get()
                                    aria-busy=move || s.saving.get().then_some("true")
                                >
                                    {super::ui::busy_content(
                                        move || s.saving.get(),
                                        view! {
                                            {move || (!s.saving.get()).then(|| icon(Icon::Plus, ""))}
                                            {t.s("save-place", "Save place")}
                                        }
                                            .into_any(),
                                    )}
                                </button>
                            </div>
                        }
                    })
            }}
        </div>
    }
}

/// The page under the chrome.
pub fn view(s: Rider) -> impl IntoView {
    let t = use_t("rideshare");
    if s.user.with_value(Option::is_none) {
        return view! {
            <div class="rmhc-pg rmhc-site-tokens" data-pg="ride">
                {sign_in(
                    t.s("sign-in-heading", "Sign in to request a ride"),
                    t.s("sign-in-description", "You need an RMH account to use RMH Rideshare."),
                    Some(t.s("sign-in-button", "Sign in")),
                    "/rmh-cars/ride",
                )}
            </div>
        }
        .into_any();
    }
    let title = t.s("page-title", "Request a ride");
    let flying = Memo::new(move |_| s.live.focus.with(Option::is_some));
    let drawn = Memo::new(move |_| {
        if flying.get() {
            trip_map(s.live)
        } else {
            Trip { pickup: s.pickup.value.get(), dropoff: s.dropoff.value.get(), driver: None }
        }
    });
    view! {
        <div class="rmhc-pg rd-app rmhc-site-tokens" data-pg="ride">
            <div class="rd-sheet">
                {move || {
                    if flying.get() {
                        view! {
                            <div class="rd-live">
                                <h1 class="rd-title">{title}</h1>
                                {panel(s.live, s.user)}
                            </div>
                        }
                            .into_any()
                    } else {
                        booking(s, title).into_any()
                    }
                }}
                <div class="rd-more">{upcoming(s)} {history(s)} {move || (!flying.get()).then(|| saved_places(s))}</div>
            </div>
            <div class="rd-mapwrap">{ride_map(drawn)}</div>
        </div>
    }
    .into_any()
}
