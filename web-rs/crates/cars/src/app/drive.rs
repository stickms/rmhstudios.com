//! The driver's application and cockpit (components/rmh-cars/DrivePage.tsx, components/rideshare/DriverEarnings.tsx).

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::ui::button::{DEFAULT, DEFAULT_SM};

use super::calc::{self, CLASSES};
use super::fmt;
use super::state::Cockpit;
use super::trip::{panel, trip_map};
use super::types::{Earnings, Ride, Trip};
use super::ui::{INPUT, LABEL, icon_button, ride_map, sign_in, spinner, switch};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Dashboard,
    Pending,
    Form,
}

fn lamp(look: impl Fn() -> (&'static str, &'static str, String) + Copy + Send + 'static) -> impl IntoView {
    view! {
        <output class="dv-lamp" data-shape=move || look().0 data-tone=move || look().1>
            <span class="dv-lamp-glyph" aria-hidden="true"></span>
            <span>{move || look().2}</span>
        </output>
    }
}

/// `Odometer`: a wheel for each digit, the signs and separators between them.
fn odometer(cents: f64, shown: RwSignal<f64>) -> impl IntoView {
    let digits: Vec<String> = (0..10).map(|i| fmt::number(f64::from(i))).collect();
    let digits = StoredValue::new(digits);
    // Each place, counted from the end, and the digit it shows or the sign it is.
    let places = move || {
        let said: Vec<char> = fmt::money(shown.get()).chars().collect();
        let all = said.len();
        said.into_iter()
            .enumerate()
            .map(|(i, ch)| {
                let digit = digits.with_value(|d| d.iter().position(|d| d.chars().eq([ch])));
                (all - i, digit, ch)
            })
            .collect::<Vec<_>>()
    };
    let places = Memo::new(move |_| places());
    view! {
        <p class="dv-odo" data-size="xl">
            <span class="rd-sr">{fmt::money(cents)}</span>
            <span class="dv-odo-row" aria-hidden="true" dir="ltr">
                <For
                    each=move || places.get()
                    key=|(end, digit, ch)| (*end, digit.is_some(), if digit.is_some() { ' ' } else { *ch })
                    children=move |(end, digit, ch)| {
                        if digit.is_some() {
                            let turn = move || {
                                let at = places.with(|p| p.iter().find(|p| p.0 == end).and_then(|p| p.1));
                                format!("--d:{}", at.unwrap_or(0))
                            };
                            view! {
                                <span class="dv-wheel" style=turn>
                                    <span class="dv-strip">
                                        {digits.get_value().into_iter().map(|d| view! { <span>{d}</span> }).collect_view()}
                                    </span>
                                </span>
                            }
                                .into_any()
                        } else {
                            let point = ch.is_whitespace() || ",.\u{66b}\u{66c}'".contains(ch);
                            view! { <span class="dv-sep" data-kind=if point { "point" } else { "sign" }>{ch.to_string()}</span> }.into_any()
                        }
                    }
                />
            </span>
        </p>
    }
}

fn skeleton(width: &'static str, line: &'static str, class: &'static str) -> impl IntoView {
    view! {
        <div data-slot="skeleton-text" aria-hidden="true" class=class>
            <div class=line>
                <div data-slot="skeleton" class="rounded-site-sm bg-site-bg-subtle h-[0.72em] max-w-full" style=format!("inline-size:{width}")></div>
            </div>
        </div>
    }
}

/// `EarningsPending`: the block with its real words and a shape for each amount.
fn earnings_pending() -> impl IntoView {
    let t = use_t("c-rideshare");
    let rows = [
        (Icon::Wallet, t.s("trip-fares", "Trip fares")),
        (Icon::Building2, t.s("rmh-studios-fee", "RMH Studios fee")),
        (Icon::ShieldCheck, t.s("insurance-safety", "Insurance & safety")),
        (Icon::Gift, t.s("tips", "Tips")),
    ];
    let stats = [
        (Icon::Car, t.s("trips-completed", "Trips completed")),
        (Icon::TrendingUp, t.s("distance-driven", "Distance driven")),
        (Icon::Star, t.s("your-rating", "Your rating")),
        (Icon::Gift, t.s("tips-earned", "Tips earned")),
    ];
    view! {
        <section role="status" aria-label=t.s("earnings-loading", "Loading your earnings") class="space-y-4">
            <h2 class="site-section-label">{t.s("earnings", "Earnings")}</h2>
            <div class="flex items-center justify-between py-5">
                <div class="flex items-center gap-3">
                    <div class="flex h-11 w-11 items-center justify-center rounded-site bg-site-success/15 text-site-success">
                        {icon(Icon::Wallet, "h-5 w-5")}
                    </div>
                    <div>
                        {skeleton("6rem", "t-title flex h-[1lh] items-center text-2xl", "")}
                        <div class="text-xs text-site-text-muted">{t.s("total-take-home", "Total take-home")}</div>
                    </div>
                </div>
                <div class="text-end">
                    {skeleton("4rem", "t-heading flex h-[1lh] items-center justify-end text-lg", "")}
                    <div class="text-xs text-site-text-muted">{t.s("this-week", "this week")}</div>
                </div>
            </div>
            <div class="py-5">
                <h3 class="mb-3 text-sm font-semibold text-site-text">{t.s("how-your-pay-adds-up", "How your pay adds up")}</h3>
                <dl class="space-y-2">
                    {rows
                        .into_iter()
                        .map(|(glyph, label)| {
                            view! {
                                <div class="flex items-center justify-between text-sm">
                                    <dt class="flex items-center gap-2 text-site-text-muted">{icon(glyph, "h-3.5 w-3.5")} " " {label}</dt>
                                    <dd>{skeleton("3.5rem", "t-body flex h-[1lh] items-center justify-end text-sm", "")}</dd>
                                </div>
                            }
                        })
                        .collect_view()}
                </dl>
                <div class="mt-3 flex items-center justify-between border-t border-site-border pt-3">
                    <span class="text-base font-semibold text-site-text">{t.s("take-home", "Take-home")}</span>
                    {skeleton("4.5rem", "t-heading flex h-[1lh] items-center justify-end text-lg", "")}
                </div>
            </div>
            <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
                {stats
                    .into_iter()
                    .map(|(glyph, label)| {
                        view! {
                            <div class="py-5">
                                {icon(glyph, "h-4 w-4 text-site-accent")}
                                {skeleton("3rem", "t-heading flex h-[1lh] items-center text-lg", "mt-2")}
                                <div class="text-xs text-site-text-muted">{label}</div>
                                {skeleton("5rem", "t-meta flex h-[1lh] items-center text-xs", "")}
                            </div>
                        }
                    })
                    .collect_view()}
            </div>
        </section>
    }
}

fn recent_trip(trip: Trip) -> impl IntoView {
    let t = use_t("c-rideshare");
    let legs = format!("{} → {}", trip.pickup_label, trip.dropoff_label);
    let mut fare =
        t.with("fare-amount", "{{amount}} fare", &[("amount", &fmt::money(trip.estimated_fare_cents))]).into_owned();
    if trip.tip_cents > 0.0 {
        fare.push_str(" · ");
        fare.push_str(&t.with("tip-amount", "+{{amount}} tip", &[("amount", &fmt::money(trip.tip_cents))]));
    }
    view! {
        <li class="rule-row flex items-center justify-between gap-3 py-4">
            <div class="min-w-0">
                <div class="flex items-center gap-2 text-sm font-medium text-site-text">
                    {calc::class_name(&trip.ride_class).to_owned()}
                    {trip
                        .rating_by_rider
                        .map(|stars| {
                            view! {
                                <span class="flex items-center gap-0.5 text-xs text-site-warning">
                                    {icon(Icon::Star, "h-3 w-3 fill-site-warning")}
                                    " "
                                    {stars.to_string()}
                                </span>
                            }
                        })}
                </div>
                <div class="truncate text-xs text-site-text-muted" title=legs.clone()>{legs.clone()}</div>
            </div>
            <div class="shrink-0 text-end">
                <div class="text-sm font-semibold text-site-success">{fmt::money(trip.driver_earnings_cents)}</div>
                <div class="text-xs text-site-text-muted">{fare}</div>
            </div>
        </li>
    }
}

fn earnings_shown(data: Earnings) -> impl IntoView {
    let t = use_t("c-rideshare");
    let rating = data.rating_avg.map_or_else(|| "—".to_owned(), fmt::one_decimal);
    let count = t
        .count("rating-count", "{{n}} rating", "{{n}} ratings", data.rating_count as usize)
        .replace("{{n}}", &fmt::number(data.rating_count));
    let week = t.with("trips-this-week", "{{n}} this week", &[("n", &fmt::number(data.week_trips))]).into_owned();
    let stats = [
        (Icon::Car, t.s("trips-completed", "Trips completed"), fmt::number(data.total_trips), week),
        (
            Icon::TrendingUp,
            t.s("distance-driven", "Distance driven"),
            fmt::distance(Some(data.total_distance_meters)),
            t.s("all-time", "all time").to_owned(),
        ),
        (Icon::Star, t.s("your-rating", "Your rating"), rating, count),
        (
            Icon::Gift,
            t.s("tips-earned", "Tips earned"),
            fmt::money(data.tips_cents),
            t.s("paid-out-in-full", "paid out in full").to_owned(),
        ),
    ];
    let split = [
        (Icon::Wallet, t.s("trip-fares", "Trip fares"), data.gross_fares_cents, "text-site-text"),
        (Icon::Building2, t.s("rmh-studios-fee", "RMH Studios fee"), -data.service_fee_cents, "text-site-text-muted"),
        (
            Icon::ShieldCheck,
            t.s("insurance-safety", "Insurance & safety"),
            -data.insurance_cents,
            "text-site-text-muted",
        ),
        (Icon::Gift, t.s("tips", "Tips"), data.tips_cents, "text-site-success"),
    ];
    view! {
        <section class="space-y-4">
            <h2 class="site-section-label">{t.s("earnings", "Earnings")}</h2>
            <div class="flex items-center justify-between py-5">
                <div class="flex items-center gap-3">
                    <div class="flex h-11 w-11 items-center justify-center rounded-site bg-site-success/15 text-site-success">
                        {icon(Icon::Wallet, "h-5 w-5")}
                    </div>
                    <div>
                        <div class="text-2xl font-semibold text-site-text">{fmt::money(data.earnings_cents)}</div>
                        <div class="text-xs text-site-text-muted">{t.s("total-take-home", "Total take-home")}</div>
                    </div>
                </div>
                <div class="text-end">
                    <div class="text-lg font-semibold text-site-text">{fmt::money(data.week_earnings_cents)}</div>
                    <div class="text-xs text-site-text-muted">{t.s("this-week", "this week")}</div>
                </div>
            </div>
            <div class="py-5">
                <h3 class="mb-3 text-sm font-semibold text-site-text">{t.s("how-your-pay-adds-up", "How your pay adds up")}</h3>
                <dl class="space-y-2">
                    {split
                        .into_iter()
                        .map(|(glyph, label, value, tone)| {
                            let said = if value < 0.0 { format!("−{}", fmt::money(-value)) } else { fmt::money(value) };
                            view! {
                                <div class="flex items-center justify-between text-sm">
                                    <dt class="flex items-center gap-2 text-site-text-muted">{icon(glyph, "h-3.5 w-3.5")} " " {label}</dt>
                                    <dd class=tone>{said}</dd>
                                </div>
                            }
                        })
                        .collect_view()}
                </dl>
                <div class="mt-3 flex items-center justify-between border-t border-site-border pt-3">
                    <span class="text-base font-semibold text-site-text">{t.s("take-home", "Take-home")}</span>
                    <span class="text-lg font-semibold text-site-success">{fmt::money(data.earnings_cents)}</span>
                </div>
            </div>
            <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
                {stats
                    .into_iter()
                    .map(|(glyph, label, value, sub)| {
                        view! {
                            <div class="py-5">
                                {icon(glyph, "h-4 w-4 text-site-accent")}
                                <div class="mt-2 text-lg font-semibold text-site-text">{value}</div>
                                <div class="text-xs text-site-text-muted">{label}</div>
                                <div class="text-xs text-site-text-muted">{sub}</div>
                            </div>
                        }
                    })
                    .collect_view()}
            </div>
            {(!data.recent.is_empty())
                .then(|| {
                    view! {
                        <div>
                            <h3 class="mb-2 text-sm font-semibold text-site-text">{t.s("recent-trips", "Recent trips")}</h3>
                            <ul>{data.recent.into_iter().map(recent_trip).collect_view()}</ul>
                        </div>
                    }
                })}
        </section>
    }
}

/// `DriverEarnings`.
fn earnings(s: Cockpit) -> impl IntoView {
    let t = use_t("c-rideshare");
    move || {
        if s.earnings_loading.get() {
            return earnings_pending().into_any();
        }
        match s.earnings.get() {
            Some(data) => earnings_shown(data).into_any(),
            None => view! {
                <section class="space-y-4">
                    <h2 class="site-section-label">{t.s("earnings", "Earnings")}</h2>
                    <p class="t-body text-site-text-muted">{t.s("earnings-failed", "Could not load your earnings. Refresh to try again.")}</p>
                </section>
            }
            .into_any(),
        }
    }
}

fn ledger_row(s: Cockpit, ride: Ride, line: usize) -> impl IntoView {
    let t = use_t("rideshare");
    let id = StoredValue::new(ride.id.clone());
    let busy = move || s.busy.with(|b| id.with_value(|id| b.as_ref() == Some(id)));
    let rider = ride.rider.name.clone().unwrap_or_else(|| t.s("a-rider", "a rider").to_owned());
    let when = ride.scheduled_for.clone().filter(|_| ride.status == "SCHEDULED");
    let pay = calc::payout(ride.estimated_fare_cents, 0.0).driver;
    view! {
        <li class="dv-row" data-busy=move || if busy() { "yes" } else { "no" }>
            <span class="dv-row-no" aria-hidden="true">{fmt::two_digits(line as f64)}</span>
            <div class="dv-row-main">
                <p class="dv-row-head">
                    <span>{calc::class_name(&ride.ride_class).to_owned()}</span>
                    {when
                        .map(|at| {
                            view! {
                                <span data-slot="badge" data-variant="default" class="inline-flex shrink-0 items-center gap-1 rounded-site-sm border px-1.5 py-px text-caption font-medium whitespace-nowrap [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-3 border-site-border text-site-text-muted">
                                    {icon(Icon::CalendarClock, "")}
                                    {fmt::weekday_time(&at)}
                                </span>
                            }
                        })}
                    <span class="dv-row-for">{t.with("for-rider", "for {{name}}", &[("name", &rider)]).into_owned()}</span>
                </p>
                <p class="dv-row-leg" title=ride.pickup_label.clone()>
                    <span class="dv-dot dv-dot-from" aria-hidden="true"></span>
                    <span>{ride.pickup_label.clone()}</span>
                </p>
                <p class="dv-row-leg" title=ride.dropoff_label.clone()>
                    <span class="dv-dot dv-dot-to" aria-hidden="true"></span>
                    <span>{ride.dropoff_label.clone()}</span>
                </p>
                {ride.notes.clone().filter(|n| !n.is_empty()).map(|n| view! { <p class="dv-row-notes">"\"" {n} "\""</p> })}
                <p class="dv-row-meta">
                    {ride.distance_meters.map(|m| view! { <span>{fmt::distance(Some(m))}</span> })}
                    {ride.duration_seconds.map(|d| view! { <span>{calc::duration(Some(d))}</span> })}
                </p>
            </div>
            <div class="dv-row-pay">
                <span class="dv-pay">{fmt::money(pay)}</span>
                <span class="dv-pay-label">{t.s("est-pay", "est. pay")}</span>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    data-size="sm"
                    class=format!("{DEFAULT_SM} dv-accept")
                    data-act=format!("accept|{}", ride.id)
                    disabled=busy
                    aria-busy=move || busy().then_some("true")
                >
                    {super::ui::busy_content(
                        busy,
                        view! {
                            {move || (!busy()).then(|| icon(Icon::Car, ""))}
                            {t.s("accept", "Accept")}
                        }
                            .into_any(),
                    )}
                </button>
            </div>
        </li>
    }
}

fn dashboard(s: Cockpit, title: &'static str) -> impl IntoView {
    let t = use_t("rideshare");
    let online = move || s.online.get();
    let waiting = Memo::new(move |_| s.available.with(Vec::len));
    let flying = Memo::new(move |_| s.live.focus.with(Option::is_some));
    let vehicle = Memo::new(move |_| {
        s.driver.with(|d| {
            let d = d.as_ref()?;
            let car = format!("{} {} {} ·", d.vehicle_color, d.vehicle_make, d.vehicle_model);
            Some((car, format!("{} ·", d.license_plate), calc::class_name(&d.vehicle_class).to_owned()))
        })
    });
    let rating = Memo::new(move |_| s.driver.with(|d| d.as_ref().and_then(|d| d.rating_avg)).map(fmt::one_decimal));
    let week = move || s.earnings.with(|e| e.as_ref().map(|e| fmt::number(e.week_trips))).unwrap_or_else(|| "—".into());
    let take_home = t.s("take-home-label", "Total take-home");
    let drawn = Memo::new(move |_| trip_map(s.live));
    let active = t.s("your-active-trip", "Your active trip");
    view! {
        <div class="dv-cockpit">
            <div class="dv-panel">
                <header class="dv-head">
                    <p class="dv-eyebrow">
                        {move || {
                            vehicle
                                .get()
                                .map(|(car, plate, class)| {
                                    view! {
                                        <span class="dv-seg">{car}</span>
                                        " "
                                        <span class="dv-seg">{plate}</span>
                                        " "
                                        <span class="dv-seg">{class}</span>
                                    }
                                })
                        }}
                    </p>
                    <h1 class="dv-title">{title}</h1>
                </header>
                <div class="dv-lamps" role="group" aria-label=t.s("lamps-label", "Status lamps")>
                    {lamp(move || {
                        if online() {
                            ("disc", "ok", t.s("status-online", "Online").to_owned())
                        } else {
                            ("ring", "idle", t.s("status-offline", "Offline").to_owned())
                        }
                    })}
                    {lamp(move || {
                        let n = waiting.get();
                        let word = t.with("lamp-open", "{{n}} open", &[("n", &fmt::number(n as f64))]).into_owned();
                        if n > 0 { ("square", "amber", word) } else { ("ring", "idle", word) }
                    })}
                    {lamp(move || {
                        if flying.get() {
                            ("disc", "ok", t.s("lamp-on-trip", "On trip").to_owned())
                        } else {
                            ("ring", "idle", t.s("lamp-no-trip", "No trip").to_owned())
                        }
                    })}
                    {lamp(move || {
                        if s.link_ok.get() {
                            ("disc", "ok", t.s("lamp-link-ok", "Link ok").to_owned())
                        } else {
                            ("diamond", "alert", t.s("lamp-link-lost", "Link lost").to_owned())
                        }
                    })}
                </div>
                <div class="dv-duty">
                    <span id="drv-online-label" class="dv-label">{t.s("duty-label", "Duty")}</span>
                    <span class="dv-duty-state" aria-hidden="true">
                        {move || if online() { t.s("duty-on", "On duty") } else { t.s("duty-off", "Off duty") }}
                    </span>
                    {switch(online, move || s.toggling.get(), "drv-online-label", "online")}
                </div>
                <section class="dv-odometer" aria-label=take_home>
                    <p class="dv-label">{take_home}</p>
                    {move || {
                        match s.earnings.get() {
                            Some(e) => {
                                let week = t
                                    .with("this-week-sub", "This week {{amount}}", &[("amount", &format!("\u{2068}{}\u{2069}", fmt::money(e.week_earnings_cents)))])
                                    .into_owned();
                                let rated = move || {
                                    rating.get().map(|r| format!(" · {}", t.with("rating-sub", "Rated {{rating}}", &[("rating", &r)])))
                                };
                                view! {
                                    {odometer(e.earnings_cents, s.take_home)}
                                    <p class="dv-odo-sub">{week} {rated}</p>
                                }
                                    .into_any()
                            }
                            None => {
                                view! { <p class="dv-odo-none">{move || if s.earnings_loading.get() { "…" } else { "—" }}</p> }.into_any()
                            }
                        }
                    }}
                </section>
                {move || {
                    (!online())
                        .then(|| view! { <p class="dv-note">{t.s("offline-hint", "You're offline. Go online to receive new ride requests.")}</p> })
                }}
                <section class="dv-ledger-wrap">
                    <div class="dv-ledger-head">
                        <h2 class="dv-label">{t.s("open-ride-requests", "Open ride requests")}</h2>
                        {icon_button(Icon::RefreshCw, t.s("refresh", "Refresh"), "refresh")}
                    </div>
                    {move || {
                        if s.loading.get() {
                            return view! { <div class="flex justify-center py-8">{spinner(20, "text-site-text-muted")}</div> }.into_any();
                        }
                        let rides = s.available.get();
                        if rides.is_empty() {
                            return super::ui::empty_state(move || t.s("no-open-requests-now", "No open requests right now.")).into_any();
                        }
                        view! {
                            <ol class="dv-ledger">
                                {rides.into_iter().enumerate().map(|(i, ride)| ledger_row(s, ride, i + 1)).collect_view()}
                            </ol>
                        }
                            .into_any()
                    }}
                </section>
                <details class="dv-log">
                    <summary>
                        <span>{t.s("logbook", "Logbook")}</span>
                        <span class="dv-log-sub">{t.s("logbook-sub", "Earnings, pay split and recent trips")}</span>
                    </summary>
                    {earnings(s)}
                </details>
            </div>
            <section class="dv-trip" aria-label=active>
                {move || {
                    if flying.get() {
                        // A different trip is a panel of its own (`key={focusRideId}`).
                        s.live.focus.track();
                        view! {
                            <div class="dv-map">{ride_map(drawn)}</div>
                            <div class="dv-trip-body">
                                <h2 class="dv-label">{active}</h2>
                                {panel(s.live, s.user)}
                            </div>
                        }
                            .into_any()
                    } else {
                        view! {
                            <div class="dv-standby">
                                <p class="dv-standby-word">{move || if online() { t.s("standby", "Standby") } else { t.s("stood-down", "Off duty") }}</p>
                                <p class="dv-standby-line">
                                    {move || {
                                        if online() {
                                            t.s("standby-line", "No trip under way. Accept an open request and its route opens here.")
                                        } else {
                                            t.s("stood-down-line", "Go online and requests near you appear in the ledger.")
                                        }
                                    }}
                                </p>
                                <dl class="dv-standby-figs">
                                    <div>
                                        <dt>{t.s("fig-trips-week", "Trips this week")}</dt>
                                        <dd>{week}</dd>
                                    </div>
                                    <div>
                                        <dt>{t.s("fig-open", "Open requests")}</dt>
                                        <dd>{move || fmt::number(waiting.get() as f64)}</dd>
                                    </div>
                                    <div>
                                        <dt>{t.s("fig-rating", "Rating")}</dt>
                                        <dd>{move || rating.get().unwrap_or_else(|| "—".into())}</dd>
                                    </div>
                                </dl>
                            </div>
                        }
                            .into_any()
                    }
                }}
            </section>
        </div>
    }
}

fn application(s: Cockpit) -> impl IntoView {
    let t = use_t("rideshare");
    let rejected = s.driver.with_untracked(|d| {
        d.as_ref().filter(|d| d.status == "REJECTED").and_then(|d| d.rejection_reason.clone()).filter(|r| !r.is_empty())
    });
    // id, label, placeholder, longest.
    let fields = [
        ("drv-make", t.s("label-make", "Make"), t.s("placeholder-make", "Toyota"), Some(60)),
        ("drv-model", t.s("label-model", "Model"), t.s("placeholder-model", "Camry"), Some(60)),
        ("drv-year", t.s("label-year", "Year"), t.s("placeholder-year", "2022"), None),
        ("drv-color", t.s("label-color", "Color"), t.s("placeholder-color", "Silver"), Some(30)),
        (
            "drv-plate",
            t.s("label-license-plate", "License plate"),
            t.s("placeholder-license-plate", "ABC-1234"),
            Some(16),
        ),
        (
            "drv-license",
            t.s("label-drivers-license", "Driver's license #"),
            t.s("placeholder-drivers-license", "D1234567"),
            Some(40),
        ),
        ("drv-seats", t.s("label-passenger-seats", "Passenger seats"), "", None),
    ];
    // `new Date().getFullYear() + 2`.
    let next_year = (1970.0 + (fmt::now_ms() / 31_556_952_000.0).floor() + 2.0) as i64;
    let inputs = fields
        .into_iter()
        .enumerate()
        .map(|(at, (id, label, placeholder, longest))| {
            let number = longest.is_none();
            let (min, max) = match at {
                2 => (Some("1980".to_owned()), Some(next_year.to_string())),
                6 => (Some("1".to_owned()), Some("8".to_owned())),
                _ => (None, None),
            };
            let value = s.form[at];
            view! {
                <div>
                    <label for=id class=LABEL>{label}</label>
                    <input
                        data-slot="input"
                        id=id
                        class=INPUT
                        required=true
                        type=number.then_some("number")
                        maxlength=longest.map(|n: u32| n.to_string())
                        min=min
                        max=max
                        value=value.get_untracked()
                        prop:value=move || value.get()
                        data-field=format!("form|{at}")
                        placeholder=(!placeholder.is_empty()).then_some(placeholder)
                    />
                </div>
            }
        })
        .collect_view();
    let which = t.s("which-class-drive", "Which class will you drive?");
    let tabs = CLASSES
        .iter()
        .map(|c| {
            let on = move || s.class.with(|chosen| chosen == c.id);
            view! {
                <button
                    type="button"
                    role="tab"
                    id=format!("drv-class-{}", c.id)
                    aria-selected=move || on().to_string()
                    tabindex=move || if on() { "0" } else { "-1" }
                    data-act=format!("drive-class|{}", c.id)
                    data-tab-active=move || on().to_string()
                    class=move || {
                        format!(
                            "flex min-h-9 items-center gap-1.5 py-2.5 text-sm font-medium whitespace-nowrap transition-colors duration-(--m8) ease-(--m4-curve) pointer-coarse:min-h-11 disabled:cursor-not-allowed disabled:opacity-40 in-[.site-shell]:min-w-11 in-[.site-shell]:justify-center in-[.site-shell]:px-4 relative shrink-0 after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-[''] {}",
                            if on() { "text-site-text after:opacity-100" } else { "text-site-text-muted hover:text-site-text after:opacity-0" },
                        )
                    }
                >
                    <span class="liquid-tabs__label relative z-1">{c.name}</span>
                </button>
            }
        })
        .collect_view();
    let strip = move || {
        let at = s.class.with(|chosen| CLASSES.iter().position(|c| c.id == chosen).unwrap_or(0));
        format!("--tab-i:{at};--tab-n:{}", CLASSES.len())
    };
    view! {
        <form data-form="apply" class="dv-form space-y-4">
            <div class="space-y-2">
                <h2 class="site-section-label">{t.s("tell-us-about-your-ride", "Tell us about your ride")}</h2>
                <p class="text-sm text-site-text-muted">
                    {t.s("application-form-desc", "We'll review your vehicle details and license number, then let you know once you're approved to drive.")}
                </p>
            </div>
            {rejected
                .map(|reason| {
                    view! {
                        <div class="rule-notice" data-tone="danger" role="alert">
                            <div class="flex items-start gap-3 text-sm text-site-danger">
                                {icon(Icon::XCircle, "mt-0.5 h-5 w-5 shrink-0")}
                                <div class="space-y-1">
                                    <p class="font-semibold">{t.s("previous-application-rejected", "Your previous application wasn't approved")}</p>
                                    <p>{reason}</p>
                                    <p>{t.s("reapply-hint", "You can update your details and re-apply below.")}</p>
                                </div>
                            </div>
                        </div>
                    }
                })}
            <div class="py-5">
                <h3 class="site-section-label mb-3">{t.s("vehicle-details", "Vehicle details")}</h3>
                <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">{inputs}</div>
            </div>
            <div class="space-y-3 py-5">
                <div>
                    <h3 class="site-section-label">{which}</h3>
                </div>
                <div
                    role="tablist"
                    aria-label=which
                    data-slot="liquid-tabs"
                    data-tab-size="sm"
                    data-tab-fit="content"
                    data-tab-appearance="rule"
                    data-fade-start="false"
                    data-fade-end="false"
                    class="relative w-full min-w-0"
                    style=strip
                >
                    <span aria-hidden="true" data-tab-indicator="">
                        <span data-tab-indicator-slice="start"></span>
                        <span data-tab-indicator-slice="mid"></span>
                        <span data-tab-indicator-slice="end"></span>
                    </span>
                    {tabs}
                </div>
            </div>
            <button
                type="submit"
                data-slot="button"
                data-variant="default"
                data-size="lg"
                class=format!("{DEFAULT} w-full")
                disabled=move || s.submitting.get()
                aria-busy=move || s.submitting.get().then_some("true")
            >
                {super::ui::busy_content(
                    move || s.submitting.get(),
                    view! {
                        {icon(Icon::ShieldCheck, "")}
                        {t.s("submit-application", "Submit application")}
                    }
                        .into_any(),
                )}
            </button>
        </form>
    }
}

/// The page under the chrome.
pub fn view(s: Cockpit) -> impl IntoView {
    let t = use_t("rideshare");
    if s.user.with_value(Option::is_none) {
        return view! {
            <div class="rmhc-pg rmhc-site-tokens" data-pg="drive">
                {sign_in(
                    t.s("sign-in-to-drive", "Sign in to drive"),
                    t.s("sign-in-required", "You need an RMH account to apply as a driver."),
                    None,
                    "/rmh-cars/drive",
                )}
            </div>
        }
        .into_any();
    }
    let title = t.s("drive-page-title", "Drive with RMH");
    let mode = Memo::new(move |_| {
        s.driver.with(|d| match d.as_ref().map(|d| d.status.as_str()) {
            Some("APPROVED") => Mode::Dashboard,
            Some("PENDING") => Mode::Pending,
            _ => Mode::Form,
        })
    });
    (move || match mode.get() {
        Mode::Dashboard => view! {
            <div class="rmhc-pg rmhc-site-tokens dv-app" data-pg="drive">{dashboard(s, title)}</div>
        }
        .into_any(),
        mode => view! {
            <div class="rmhc-pg rmhc-site-tokens dv-app dv-plain" data-pg="drive">
                <div class="dv-plain-body">
                    <h1 class="dv-title">{title}</h1>
                    {if mode == Mode::Pending {
                        view! {
                            <div class="rounded-site">
                                <div data-slot="empty-state" class="flex flex-col items-start gap-2 py-8">
                                    <p class="t-heading text-site-text">{t.s("application-under-review", "Application under review")}</p>
                                    <p class="t-body max-w-prose text-site-text-muted">
                                        {t.s("application-review-note", "A reviewer is checking your details and licence number. You can accept rides once you are approved.")}
                                    </p>
                                </div>
                            </div>
                        }
                            .into_any()
                    } else {
                        application(s).into_any()
                    }}
                </div>
            </div>
        }
        .into_any(),
    })
    .into_any()
}
