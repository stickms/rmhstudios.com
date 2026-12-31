//! `ActiveRidePanel` with its chat, fare or pay, rating, tip and report (components/rideshare/). The page draws the map
//! beside it, so the panel has none of its own.

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};
use site_ui::ui::button::{DEFAULT, GHOST_SM, PRIMARY};

use super::calc;
use super::fmt;
use super::state::{Live, Sharing};
use super::types::{Place, Ride};
use super::ui::{INPUT, Trip, danger_text, spinner};

/// Location is live if it was updated within the last two minutes.
fn fresh(at: Option<&str>) -> bool {
    at.and_then(site_ui::dates::Moment::read).is_some_and(|at| fmt::now_ms() - (at.ms() as f64) < 120_000.0)
}

/// What the page's map draws while the panel has a trip.
pub fn trip_map(live: Live) -> Trip {
    live.ride.with(|ride| {
        let Some(ride) = ride else { return Trip::default() };
        let end = |label: &str, lat, lng| Some(Place { label: label.to_owned(), lat, lng, ..Place::default() });
        let vehicle = ride.driver.as_ref().and_then(|d| d.rideshare_driver.as_ref());
        let driver = vehicle
            .filter(|v| !live.driving.get() && fresh(v.location_updated_at.as_deref()))
            .and_then(|v| v.last_lat.zip(v.last_lng));
        Trip {
            pickup: end(&ride.pickup_label, ride.pickup_lat, ride.pickup_lng),
            dropoff: end(&ride.dropoff_label, ride.dropoff_lat, ride.dropoff_lng),
            driver,
        }
    })
}

fn over(status: &str) -> bool {
    status == "COMPLETED" || status == "CANCELLED"
}

fn under_way(status: &str) -> bool {
    status == "ACCEPTED" || status == "IN_PROGRESS"
}

fn of<T: PartialEq + Clone + Default + Send + Sync + 'static>(
    live: Live,
    read: impl Fn(&Ride) -> T + Send + Sync + 'static,
) -> Memo<T> {
    Memo::new(move |_| live.ride.with(|ride| ride.as_ref().map(&read).unwrap_or_default()))
}

/// `useConfirm`, `FareBreakdown`: an amount kept in one piece in right-to-left text.
fn isolated(cents: f64) -> String {
    format!("\u{2068}{}\u{2069}", fmt::money(cents))
}

/// `FareBreakdown`, or its rows alone.
pub fn fare_breakdown(
    meters: Option<f64>,
    seconds: Option<f64>,
    class: &str,
    rows_only: bool,
) -> impl IntoView + use<> {
    let t = use_t("c-rideshare");
    let fare = calc::fare(meters, seconds, class);
    let rows = [
        (t.s("base-fare", "Base fare").to_owned(), fare.base),
        (
            t.with("distance-label", "Distance · {{distance}}", &[("distance", &fmt::distance(meters))]).into_owned(),
            fare.distance,
        ),
        (
            t.with("time-label", "Time · {{duration}}", &[("duration", &calc::duration(seconds))]).into_owned(),
            fare.time,
        ),
    ];
    let head = (!rows_only).then(|| {
        view! {
            <p class="rd-fare-label">{t.s("estimated-fare", "Estimated fare")} " · " {calc::class_name(class).to_owned()}</p>
            <p class="rd-figure" data-size="xl" data-empty="no">
                <span aria-hidden="true">{fmt::money(fare.total)}</span>
                <span class="rd-sr">{fmt::money(fare.total)}</span>
            </p>
        }
    });
    let multiplier = (fare.multiplier != 1.0).then(|| {
        view! {
            <div>
                <dt>{t.s("class-multiplier", "Class multiplier")}</dt>
                <dd>"×" {fmt::number(fare.multiplier)}</dd>
            </div>
        }
    });
    view! {
        <section class="rd-fare" data-rows=rows_only.then_some("only") aria-label=t.s("fare-estimate", "Fare estimate")>
            {head}
            <dl class="rd-fare-rows">
                {rows
                    .into_iter()
                    .map(|(label, value)| {
                        view! {
                            <div>
                                <dt>{label}</dt>
                                <dd>{isolated(value)}</dd>
                            </div>
                        }
                    })
                    .collect_view()}
                {multiplier}
            </dl>
            <p class="rd-fare-note">{t.s("charged-after-trip", "Charged after your trip · tip optional.")}</p>
        </section>
    }
}

fn pay_row(glyph: Icon, label: &'static str, value: f64, tone: &'static str) -> impl IntoView {
    let said = if value < 0.0 { format!("−{}", fmt::money(-value)) } else { fmt::money(value) };
    view! {
        <div class="flex items-center justify-between text-sm">
            <dt class="flex items-center gap-2 text-site-text-muted">{icon(glyph, "h-3.5 w-3.5")} " " {label}</dt>
            <dd class=tone>{said}</dd>
        </div>
    }
}

/// `PayoutBreakdown`, whose words React does not translate.
fn payout_breakdown(fare: f64, tip: f64, estimate: bool) -> impl IntoView {
    let pay = calc::payout(fare, tip);
    let aside = if estimate {
        "Before tips"
    } else if pay.tip > 0.0 {
        "Incl. tip"
    } else {
        "No tip"
    };
    view! {
        <div class="py-5">
            <div class="mb-3 flex items-center justify-between">
                <h4 class="text-sm font-semibold text-site-text">{if estimate { "Estimated pay" } else { "Your earnings" }}</h4>
                <span class="text-xs text-site-text-muted">{aside}</span>
            </div>
            <dl class="space-y-2">
                {pay_row(Icon::CircleDollarSign, "Trip fare", pay.fare, "text-site-text")}
                {pay_row(Icon::Building2, "RMH Studios fee", -pay.service, "text-site-text-muted")}
                {pay_row(Icon::ShieldCheck, "Insurance & safety", -pay.insurance, "text-site-text-muted")}
                {(pay.tip > 0.0).then(|| pay_row(Icon::Gift, "Rider tip", pay.tip, "text-site-success"))}
            </dl>
            <div class="mt-3 flex items-center justify-between border-t border-site-border pt-3">
                <div class="flex items-center gap-2">
                    {icon(Icon::Wallet, "h-4 w-4 text-site-success")}
                    <span class="text-base font-semibold text-site-text">{if estimate { "You earn" } else { "Take-home" }}</span>
                </div>
                <div class="text-lg font-semibold text-site-success">{fmt::money(pay.driver)}</div>
            </div>
        </div>
    }
}

/// `StarRating`: buttons, or read only when there is nothing to choose.
fn stars(value: impl Fn() -> u8 + Copy + Send + 'static, chooses: Option<Live>, size: u8) -> impl IntoView {
    view! {
        <div class="flex items-center gap-1">
            {(1u8..=5)
                .map(|n| {
                    let filled = move || n <= value();
                    let star = move || {
                        let class = if filled() { "fill-site-warning text-site-warning" } else { "text-site-text-muted" };
                        view! { <span style=format!("width:{size}px;height:{size}px") class="inline-flex [&>svg]:h-full [&>svg]:w-full">{icon(Icon::Star, class)}</span> }
                    };
                    match chooses {
                        Some(_) => {
                            view! {
                                <button
                                    type="button"
                                    data-act=format!("rate|{n}")
                                    data-star=n.to_string()
                                    aria-label=format!("{n} star{}", if n > 1 { "s" } else { "" })
                                    class="inline-flex cursor-pointer transition-transform"
                                >
                                    {star}
                                </button>
                            }
                                .into_any()
                        }
                        None => view! { <span class="inline-flex">{star}</span> }.into_any(),
                    }
                })
                .collect_view()}
        </div>
    }
}

/// `TipPrompt`.
fn tip_prompt(live: Live, fare: f64, given: f64) -> AnyView {
    let t = use_t("c-rideshare");
    if given > 0.0 {
        let tipped = t.with("you-tipped", "You tipped {{amount}}", &[("amount", &fmt::usd(given))]).into_owned();
        return view! {
            <div class="rule-notice" data-tone="success" role="status">
                {icon(Icon::Heart, "mx-auto h-7 w-7 fill-site-success text-site-success")}
                <h3 class="mt-2 font-semibold text-site-text">{tipped}</h3>
                <p class="mt-1 text-sm text-site-text-muted">{t.s("driver-gets-all", "Your driver gets all of it.")}</p>
            </div>
        }
        .into_any();
    }
    let amount = Memo::new(move |_| tip_amount(live));
    let valid = move || amount.get() > 0.0 && amount.get() <= calc::MAX_TIP_CENTS;
    let custom_words = t.s("custom-amount-placeholder", "Custom amount");
    view! {
        <div class="relative py-5">
            <div class="flex items-center gap-2">
                {icon(Icon::Gift, "h-5 w-5 text-site-accent")}
                <h3 class="font-semibold text-site-text">{t.s("add-tip-header", "Add a tip for your driver")}</h3>
            </div>
            <p class="mt-1 text-sm text-site-text-muted">{t.s("tip-goes-to-driver", "100% of your tip goes straight to your driver.")}</p>
            <div class="mt-4 grid grid-cols-4 gap-2">
                {calc::TIP_PERCENTS
                    .into_iter()
                    .map(|percent| {
                        let cents = calc::tip_of(fare, percent);
                        let active = move || live.tip.get() == Some(cents) && live.custom.with(String::is_empty);
                        view! {
                            <button
                                type="button"
                                data-act=format!("tip-pick|{cents}")
                                class=move || {
                                    format!(
                                        "surface-press min-h-11 rounded-site-sm px-2 py-2 text-center transition-colors {}",
                                        if active() {
                                            "border-site-accent bg-site-accent/10 text-site-text"
                                        } else {
                                            "text-site-text hover:border-site-text"
                                        },
                                    )
                                }
                            >
                                <div class="text-sm font-semibold">
                                    {if percent == 0.0 {
                                        t.s("no-tip", "No tip").to_owned()
                                    } else {
                                        format!("{}%", calc::round(percent * 100.0))
                                    }}
                                </div>
                                {(percent > 0.0).then(|| view! { <div class="text-xs text-site-text-muted">{fmt::usd(cents)}</div> })}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
            <div class="mt-3 flex items-center gap-2">
                <div class="relative flex-1">
                    <span class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-sm text-site-text-muted">"$"</span>
                    <input
                        data-slot="input"
                        type="number"
                        min="0"
                        step="0.50"
                        inputmode="decimal"
                        prop:value=move || live.custom.get()
                        data-field="tip"
                        placeholder=custom_words
                        aria-label=custom_words
                        class=format!("{INPUT} pl-7")
                    />
                </div>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="default"
                    data-size="default"
                    data-act="tip-send"
                    class=DEFAULT
                    disabled=move || !valid() || live.tipping.get()
                    aria-busy=move || live.tipping.get().then_some("true")
                >
                    {super::ui::busy_content(
                        move || live.tipping.get(),
                        view! {
                            {move || (!live.tipping.get()).then(|| icon(Icon::Gift, ""))}
                            {move || {
                                if amount.get() > 0.0 {
                                    t.with("tip-with-amount", "Tip {{amount}}", &[("amount", &fmt::usd(amount.get()))]).into_owned()
                                } else {
                                    t.s("tip-label", "Tip").to_owned()
                                }
                            }}
                        }
                            .into_any(),
                    )}
                </button>
            </div>
        </div>
    }
    .into_any()
}

/// The chosen percentage, or the custom amount.
pub fn tip_amount(live: Live) -> f64 {
    let custom = live.custom.with(|c| c.trim().parse::<f64>().ok()).map_or(0.0, |d| calc::round(d * 100.0));
    live.tip.get().unwrap_or(if custom > 0.0 { custom } else { 0.0 })
}

fn chat(live: Live, user: StoredValue<Option<String>>) -> impl IntoView {
    let t = use_t("c-rideshare");
    let other = Memo::new(move |_| {
        live.ride.with(|ride| {
            let ride = ride.as_ref()?;
            let name = if live.driving.get() { ride.rider.name.clone() } else { ride.driver.as_ref()?.name.clone() };
            name.filter(|n| !n.is_empty())
        })
    });
    let disabled = of(live, |r| !under_way(&r.status));
    let closed = of(live, |r| r.chat_closed && under_way(&r.status));
    let messages = of(live, |r| r.messages.clone());
    let write = t.s("type-message", "Type a message…");
    let title = move || match other.get() {
        Some(name) => t.with("chat-with-name", "Chat with {{name}}", &[("name", &name)]).into_owned(),
        None => t.s("chat", "Chat").to_owned(),
    };
    view! {
        <div class="flex flex-col rounded-site">
            <div class="flex items-center gap-2 border-b border-site-border px-4 py-2.5">
                {icon(Icon::MessageCircle, "h-4 w-4 text-site-accent")}
                <span class="text-sm font-semibold text-site-text">{title}</span>
            </div>
            <div data-chat-scroll="" class="max-h-56 min-h-32 flex-1 space-y-2 overflow-y-auto p-3">
                {move || {
                    let list = messages.get();
                    if list.is_empty() {
                        let none = if disabled.get() {
                            t.s("chat-unavailable-msg", "Chat is unavailable.")
                        } else {
                            t.s("chat-empty-private", "No messages yet. Messages are visible only to you and your driver/rider.")
                        };
                        return view! { <p class="py-8 text-center text-xs text-site-text-muted">{none}</p> }.into_any();
                    }
                    let me = user.get_value();
                    list.into_iter()
                        .map(|m| {
                            let mine = Some(&m.sender_id) == me.as_ref();
                            view! {
                                <div class=if mine { "flex justify-end" } else { "flex justify-start" }>
                                    <div class=format!(
                                        "max-w-[80%] rounded-site px-3 py-1.5 text-sm {}",
                                        if mine {
                                            "rounded-br-sm bg-site-accent text-(--site-accent-fg)"
                                        } else {
                                            "rounded-bl-sm bg-site-surface-hover text-site-text"
                                        },
                                    )>
                                        <span dir="auto">{m.content}</span>
                                    </div>
                                </div>
                            }
                        })
                        .collect_view()
                        .into_any()
                }}
            </div>
            {move || {
                if closed.get() {
                    let off = use_t("rideshare-safety").s("chat-off", "Chat is off for this trip");
                    return view! {
                        <p role="status" class="t-meta border-t border-site-border px-4 py-3 text-site-text-muted">{off}</p>
                    }
                        .into_any();
                }
                view! {
                    <form data-form="chat" class="flex items-center gap-2 border-t border-site-border p-3">
                        <input
                            data-slot="input"
                            prop:value=move || live.draft.get()
                            data-field="chat"
                            disabled=move || disabled.get()
                            maxlength="500"
                            aria-label=write
                            placeholder=move || if disabled.get() { t.s("chat-unavailable", "Chat unavailable") } else { write }
                            class=format!("{INPUT} min-w-0 flex-1")
                        />
                        <button
                            type="submit"
                            data-slot="button"
                            data-variant="default"
                            data-size="icon"
                            class=DEFAULT.replace("h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3", "size-9 pointer-coarse:size-11")
                            disabled=move || disabled.get() || live.sending.get() || live.draft.with(|d| d.trim().is_empty())
                            aria-label=t.s("send-message", "Send message")
                        >
                            {icon(Icon::Send, "")}
                        </button>
                    </form>
                }
                    .into_any()
            }}
        </div>
    }
}

/// "Report this trip".
pub fn report_button(ride: &str, class: &str) -> impl IntoView + use<> {
    let words = use_t("rideshare-safety").s("report-trip", "Report this trip");
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="ghost"
            data-size="sm"
            class=format!("{GHOST_SM} {class}")
            data-act=format!("report|{ride}")
        >
            {icon(Icon::Flag, "")}
            " "
            {words}
        </button>
    }
}

fn timeline(live: Live) -> impl IntoView {
    let t = use_t("c-rideshare");
    let head = of(live, |r| {
        (r.ride_class.clone(), r.status.clone(), fmt::distance(r.distance_meters), calc::duration(r.duration_seconds))
    });
    view! {
        <div class="py-5">
            {move || {
                let (class, status, distance, duration) = head.get();
                let reached = ["REQUESTED", "ACCEPTED", "IN_PROGRESS", "COMPLETED"].iter().position(|s| *s == status);
                let aside = if status == "CANCELLED" {
                    view! {
                        <span class="flex items-center gap-1 rounded-full bg-site-surface-hover px-2.5 py-1 text-xs font-medium text-site-text-muted">
                            {icon(Icon::XCircle, "h-3.5 w-3.5")}
                            " "
                            {t.s("cancelled", "Cancelled")}
                        </span>
                    }
                        .into_any()
                } else {
                    view! { <span class="text-xs text-site-text-muted">{distance} " · " {duration}</span> }.into_any()
                };
                let steps = (status != "CANCELLED")
                    .then(|| {
                        let steps = [
                            (Icon::Navigation, t.s("step-requested", "Requested")),
                            (Icon::Car, t.s("step-matched", "Matched")),
                            (Icon::MapPin, t.s("step-on-trip", "On trip")),
                            (Icon::Flag, t.s("step-done", "Done")),
                        ];
                        view! {
                            <div class="flex items-center">
                                {steps
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, (glyph, label))| {
                                        let here = reached.is_some_and(|at| at >= i);
                                        let past = reached.is_some_and(|at| at > i);
                                        view! {
                                            <div class="flex flex-1 items-center last:flex-none">
                                                <div class="flex flex-col items-center gap-1">
                                                    <div class=format!(
                                                        "flex h-9 w-9 items-center justify-center rounded-full transition-colors {}",
                                                        if here {
                                                            "bg-site-accent text-(--site-accent-fg)"
                                                        } else {
                                                            "bg-site-surface-hover text-site-text-muted"
                                                        },
                                                    )>{icon(glyph, "h-4 w-4")}</div>
                                                    <span class=if here { "text-xs text-site-text" } else { "text-xs text-site-text-muted" }>{label}</span>
                                                </div>
                                                {(i < 3)
                                                    .then(|| {
                                                        view! {
                                                            <div class=if past {
                                                                "mx-1 h-0.5 flex-1 rounded bg-site-accent"
                                                            } else {
                                                                "mx-1 h-0.5 flex-1 rounded bg-site-surface-hover"
                                                            }></div>
                                                        }
                                                    })}
                                            </div>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        }
                    });
                view! {
                    <div class="mb-4 flex items-center justify-between">
                        <h2 class="text-lg font-semibold text-site-text">{calc::class_name(&class).to_owned()}</h2>
                        {aside}
                    </div>
                    {steps}
                }
            }}
        </div>
    }
}

fn party(live: Live) -> impl IntoView {
    let t = use_t("c-rideshare");
    let other = Memo::new(move |_| {
        live.ride.with(|ride| {
            let ride = ride.as_ref()?;
            let driving = live.driving.get();
            if !driving && ride.driver.is_none() {
                return None;
            }
            let name =
                if driving { ride.rider.name.clone() } else { ride.driver.as_ref().and_then(|d| d.name.clone()) };
            let vehicle = ride.driver.as_ref().and_then(|d| d.rideshare_driver.as_ref()).filter(|_| !driving);
            let rating =
                vehicle.filter(|v| v.rating_count > 0.0).map(|v| fmt::fixed(v.rating_total / v.rating_count, 1));
            let car = vehicle.map(|v| {
                (format!("{} {} {}", v.vehicle_color, v.vehicle_make, v.vehicle_model), v.license_plate.clone())
            });
            Some((driving, name, rating, car))
        })
    });
    move || {
        other.get().map(|(driving, name, rating, car)| {
            let name = name.unwrap_or_else(|| {
                if driving { t.s("your-rider", "Your rider") } else { t.s("your-driver", "Your driver") }.to_owned()
            });
            view! {
                <div class="flex items-center gap-3 py-5">
                    <div class="flex h-11 w-11 items-center justify-center rounded-full bg-site-accent/15 text-site-accent">
                        {icon(Icon::Car, "h-5 w-5")}
                    </div>
                    <div class="min-w-0 flex-1">
                        <div class="flex items-center gap-2">
                            <span class="font-semibold text-site-text">{name}</span>
                            {rating
                                .map(|rating| {
                                    view! {
                                        <span class="flex items-center gap-0.5 text-xs text-site-warning">
                                            {icon(Icon::Star, "h-3 w-3 fill-site-warning")}
                                            " "
                                            {rating}
                                        </span>
                                    }
                                })}
                        </div>
                        {car
                            .map(|(car, plate)| {
                                view! {
                                    <p class="truncate text-xs text-site-text-muted">
                                        {car} " · " <span class="font-medium text-site-text">{plate}</span>
                                    </p>
                                }
                            })}
                    </div>
                </div>
            }
        })
    }
}

fn after(live: Live) -> impl IntoView {
    let t = use_t("c-rideshare");
    // Whether it is over and by whom it has been rated.
    let done = Memo::new(move |_| {
        live.ride.with(|ride| {
            let ride = ride.as_ref()?;
            let driving = live.driving.get();
            (ride.status == "COMPLETED").then(|| {
                (driving, if driving { ride.rating_by_driver } else { ride.rating_by_rider }.filter(|r| *r > 0))
            })
        })
    });
    let tip = Memo::new(move |_| {
        live.ride.with(|ride| {
            let ride = ride.as_ref()?;
            (ride.status == "COMPLETED" && !live.driving.get() && ride.driver.is_some())
                .then_some((ride.estimated_fare_cents, ride.tip_cents))
        })
    });
    let status = of(live, |r| r.status.clone());
    let finished = Memo::new(move |_| status.with(|s| over(s)));
    view! {
        {move || {
            done.get()
                .map(|(driving, given)| {
                    let heading = if given.is_some() {
                        t.s("riding-thanks", "Thank you for riding with RMH.")
                    } else if driving {
                        t.s("rate-your-rider", "Rate your rider")
                    } else {
                        t.s("rate-your-driver", "Rate your driver")
                    };
                    let row = match given {
                        Some(given) => view! { <div class="mt-2 flex justify-center">{stars(move || given, None, 22)}</div> }.into_any(),
                        None => {
                            view! {
                                <div class="mt-3 flex justify-center">
                                    {move || match live.rating.get() {
                                        Some(sent) => stars(move || sent, None, 30).into_any(),
                                        None => stars(move || live.hover.get(), Some(live), 30).into_any(),
                                    }}
                                </div>
                            }
                                .into_any()
                        }
                    };
                    view! {
                        <div class="py-5 text-center">
                            {icon(Icon::CircleCheck, "mx-auto h-8 w-8 text-site-success")}
                            <h3 class="mt-2 font-semibold text-site-text">{heading}</h3>
                            {row}
                        </div>
                    }
                })
        }}
        {move || tip.get().map(|(fare, given)| tip_prompt(live, fare, given))}
        {move || {
            finished
                .get()
                .then(|| {
                    view! {
                        <button type="button" data-slot="button" data-variant="default" data-size="default" class=format!("{DEFAULT} w-full") data-act="dismiss">
                            <span data-slot="button-label" class="contents">{t.s("done", "Done")}</span>
                        </button>
                    }
                })
        }}
        {move || {
            (!finished.get())
                .then(|| {
                    let driving = live.driving.get();
                    let busy = move || live.busy.get();
                    let step = match (driving, status.get().as_str()) {
                        (true, "ACCEPTED") => Some(("act|start", PRIMARY_NONE, Icon::Navigation, t.s("start-trip", "Start trip"))),
                        (true, "IN_PROGRESS") => Some(("act|complete", COMPLETE, Icon::Flag, t.s("complete-trip", "Complete trip"))),
                        _ => None,
                    };
                    view! {
                        <div class="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
                            {step
                                .map(|(act, tone, glyph, words)| {
                                    let class = if tone == COMPLETE {
                                        format!("{} sm:flex-1", DEFAULT.replace("bg-site-surface text-site-text ", "bg-site-success text-site-success-fg "))
                                    } else {
                                        format!("{DEFAULT} sm:flex-1")
                                    };
                                    view! {
                                        <button type="button" data-slot="button" data-variant="default" data-size="default" class=class data-act=act disabled=busy>
                                            {icon(glyph, "")}
                                            " "
                                            {words}
                                        </button>
                                    }
                                })}
                            <button type="button" data-slot="button" data-variant="default" data-size="default" class=danger_text() data-act="act|cancel" disabled=busy>
                                {icon(Icon::XCircle, "")}
                                " "
                                {t.s("cancel", "Cancel")}
                            </button>
                        </div>
                    }
                })
        }}
    }
}

const PRIMARY_NONE: &str = "";
const COMPLETE: &str = PRIMARY;

/// The panel. `user` is who reads it.
pub fn panel(live: Live, user: StoredValue<Option<String>>) -> impl IntoView {
    let t = use_t("c-rideshare");
    let shown = Memo::new(move |_| (live.loading.get(), live.ride.with(Option::is_some)));
    move || match shown.get() {
        (true, _) => {
            view! { <div class="flex justify-center rounded-site py-12">{spinner(24, "text-site-text-muted")}</div> }
                .into_any()
        }
        (false, false) => ().into_any(),
        (false, true) => {
            let sharing = Memo::new(move |_| {
                live.driving.get() && live.ride.with(|r| r.as_ref().is_some_and(|r| under_way(&r.status)))
            });
            let money = of(live, |r| {
                (
                    r.ride_class.clone(),
                    r.status == "COMPLETED",
                    r.distance_meters,
                    r.duration_seconds,
                    r.estimated_fare_cents,
                    r.tip_cents,
                )
            });
            let reportable = Memo::new(move |_| {
                live.ride.with(|ride| {
                    let ride = ride.as_ref()?;
                    let ended = ride.completed_at.as_deref().or(ride.cancelled_at.as_deref());
                    let ended = ended.and_then(site_ui::dates::Moment::read).map(|at| at.ms());
                    (ride.driver.is_some() && ride.accepted_at.is_some() && calc::reportable_at(ended, fmt::now_ms()))
                        .then(|| ride.id.clone())
                })
            });
            view! {
                <div class="space-y-4">
                    {timeline(live)}
                    {party(live)}
                    {move || {
                        sharing
                            .get()
                            .then(|| {
                                let at = live.sharing.get();
                                let words = match at {
                                    Sharing::On => t.s("location-sharing", "Sharing your live location with the rider."),
                                    Sharing::Denied => t.s("location-denied", "Enable location access so your rider can track your approach."),
                                    Sharing::Unavailable => t.s("location-unavailable", "Live location isn't available on this device."),
                                    Sharing::Idle => t.s("location-starting", "Starting location sharing…"),
                                };
                                let glyph = if at == Sharing::On { "h-4 w-4 text-site-success" } else { "h-4 w-4 text-site-warning" };
                                view! {
                                    <div class="flex items-center gap-2 py-2.5 text-xs">
                                        {icon(Icon::Crosshair, glyph)}
                                        <span class="text-site-text-muted">{words}</span>
                                    </div>
                                }
                            })
                    }}
                    {move || {
                        let (class, completed, meters, seconds, fare, tip) = money.get();
                        if live.driving.get() {
                            payout_breakdown(fare, tip, !completed).into_any()
                        } else {
                            fare_breakdown(meters, seconds, &class, false).into_any()
                        }
                    }}
                    {chat(live, user)}
                    {move || reportable.get().map(|id| report_button(&id, ""))}
                    {after(live)}
                </div>
            }
                .into_any()
        }
    }
}
