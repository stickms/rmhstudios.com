//! `/rmh-cars/safety`: three signs over the lane and one on the verge (`SafetyPage.tsx`).

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::parts::{cta, number};
use crate::data::{self, js};

fn arrow(bent: bool) -> impl IntoView {
    let inner = if bent {
        r#"<path d="M44 140V89L33 70" fill="none" stroke="currentColor" stroke-width="16" stroke-linejoin="miter"></path><polygon points="0,0 26,46 -26,46" transform="translate(10 30) rotate(-30)" fill="currentColor"></polygon>"#
    } else {
        r#"<rect x="32" y="40" width="16" height="100" fill="currentColor"></rect><polygon points="40,0 74,52 6,52" fill="currentColor"></polygon>"#
    };
    view! {
        <svg class="sf-arrow" data-bent=if bent { "yes" } else { "no" } viewBox="0 0 80 140" aria-hidden="true" focusable="false" inner_html=inner></svg>
    }
}

/// The chat that closes itself, as it opens: under way, with two of the three lines said.
fn chat() -> impl IntoView {
    let t = use_t("c-rmh-cars");
    let stops = [t.s("sf-stop-pickup", "Pickup"), t.s("sf-stop-route", "En route"), t.s("sf-stop-arrived", "Arrived")];
    let lines = [
        ("driver", t.s("sf-chat-1", "Two minutes away. Silver estate, plate on your map.")),
        ("rider", t.s("sf-chat-2", "I am by the bakery on the corner.")),
        ("driver", t.s("sf-chat-3", "Seen you. Pulling in now.")),
    ];
    let bar = stops
        .into_iter()
        .enumerate()
        .map(|(i, stop)| {
            view! {
                <li
                    data-done=if i <= 1 { "yes" } else { "no" }
                    data-now=if i == 1 { "yes" } else { "no" }
                    aria-current=(i == 1).then_some("step")
                >
                    <span class="sf-bar-dot" aria-hidden="true"></span>
                    {stop}
                </li>
            }
        })
        .collect_view();
    let said = lines[..2].iter().map(|&(from, text)| view! { <li data-from=from>{text}</li> }).collect_view();
    let placeholder = t.s("sf-chat-placeholder", "Write to your driver");
    view! {
        <div class="sf-demo" data-open="yes" data-chat="">
            <p class="sf-demo-title">{t.s("sf-chat-title", "The chat that closes itself")}</p>
            <ol class="sf-bar" aria-label=t.s("sf-bar-label", "Trip progress")>{bar}</ol>
            <ul class="sf-thread" aria-live="polite" data-third=lines[2].1 data-first=lines[0].1 data-second=lines[1].1>{said}</ul>
            <form class="sf-compose">
                <input
                    class="sf-field"
                    value=""
                    aria-label=t.s("sf-chat-input", "Message to your driver")
                    placeholder=placeholder
                    data-placeholder=placeholder
                />
                <button type="submit" class="sf-btn sf-btn-live">{t.s("sf-chat-send", "Send")}</button>
            </form>
            <p
                class="sf-closed"
                role="status"
                data-shown="no"
                data-block=t.s("sf-chat-closed-block", "✕ Chat closed: you blocked this driver.")
                data-trip=t.s("sf-chat-closed-trip", "✕ Chat closed: the trip ended.")
            ></p>
            <div class="sf-controls">
                <button type="button" class="sf-btn" data-act="play">{t.s("sf-play", "Play the trip")}</button>
                <button type="button" class="sf-btn" data-act="step">{t.s("sf-step", "Step")}</button>
                <button type="button" class="sf-btn" role="switch" aria-checked="false" data-act="block">
                    <span class="sf-tick" aria-hidden="true">"□"</span>
                    {t.s("sf-block", "Block this driver")}
                </button>
                <button type="button" class="sf-btn" data-act="reset">{t.s("sf-reset", "Reset")}</button>
            </div>
        </div>
    }
}

/// The report window: thirty ticks round a dial, filled by the days since the trip.
fn dial() -> impl IntoView {
    let t = use_t("c-rmh-cars");
    let total = data::REPORT_WINDOW_DAYS;
    let day = 12;
    let r2 = |n: f64| data::round(n * 100.0) / 100.0;
    let ticks: String = (0..total)
        .map(|i| {
            let a = f64::from(i) / f64::from(total) * std::f64::consts::TAU - std::f64::consts::FRAC_PI_2;
            format!(
                r#"<line x1="{}" y1="{}" x2="{}" y2="{}" data-on="{}"></line>"#,
                js(r2(a.cos() * 46.0)),
                js(r2(a.sin() * 46.0)),
                js(r2(a.cos() * 58.0)),
                js(r2(a.sin() * 58.0)),
                if i < day { "yes" } else { "no" }
            )
        })
        .collect();
    let inner = format!(
        r#"{ticks}<text x="0" y="12" text-anchor="middle" class="sf-dial-day">{}</text>"#,
        number(f64::from(day))
    );
    let open_words = t.s("sf-dial-open", "Report open: {{left}} days left.");
    let shut = t
        .with("sf-dial-shut", "Window closed: the {{days}} days are over.", &[("days", &number(f64::from(total)))])
        .into_owned();
    view! {
        <div class="sf-demo sf-dial" data-open="yes" data-dial=total>
            <p class="sf-demo-title">{t.s("sf-dial-title", "The report window")}</p>
            <svg viewBox="-66 -66 132 132" class="sf-dial-svg" aria-hidden="true" focusable="false" inner_html=inner></svg>
            <label class="sf-dial-label" for="sf-day">{t.s("sf-dial-days", "Days since the trip")}</label>
            <input id="sf-day" class="sf-range" type="range" min="0" max="40" step="1" value=day />
            <p class="sf-dial-state" role="status" data-open-words=open_words data-shut=shut>
                <span aria-hidden="true">"✓"</span>
                {format!(" {}", open_words.replace("{{left}}", &number(f64::from(total - day))))}
            </p>
        </div>
    }
}

fn gantry(verge: bool) -> impl IntoView {
    view! {
        <div class="sf-gantry" data-verge=if verge { "yes" } else { "no" } aria-hidden="true">
            <span class="sf-post sf-post-a"></span>
            <span class="sf-post sf-post-b"></span>
            {(!verge).then(|| view! {
                <span class="sf-truss"></span>
                <span class="sf-lamps">
                    <i></i>
                    <i></i>
                    <i></i>
                </span>
            })}
        </div>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-cars");
    let days = number(f64::from(data::REPORT_WINDOW_DAYS));
    let stages = [
        (
            "before",
            t.s("safety-before-kicker", "Before the trip"),
            t.s("safety-before-title", "Every driver is reviewed"),
            [
                t.s("safety-before-1", "A driver applies with their car’s make, model, year, colour, plate and seats, the class it fits, and their driver’s licence number.").to_owned(),
                t.s("safety-before-2", "An RMH reviewer approves or rejects each application by hand. A rejected driver is told why and can correct the details and apply again.").to_owned(),
                t.s("safety-before-3", "The licence number is shown to reviewers and to no one else. Riders see the driver’s name, car, colour and plate.").to_owned(),
            ],
        ),
        (
            "during",
            t.s("safety-during-kicker", "During the trip"),
            t.s("safety-during-title", "You can see who is coming"),
            [
                t.s("safety-during-1", "Once a driver accepts, the rider sees the car, the plate and the driver’s position on the map. The driver’s phone shares its position about every eight seconds, and only while a trip is live.").to_owned(),
                t.s("safety-during-2", "Rider and driver can message each other while the trip is accepted or under way. Before that and after it, the chat is off.").to_owned(),
                t.s("safety-during-3", "Either party can cancel, and the trip panel keeps a report button on every trip that had a driver.").to_owned(),
            ],
        ),
        (
            "after",
            t.s("safety-after-kicker", "After the trip"),
            t.s("safety-after-title", "Reports, ratings and blocks"),
            [
                t.with("safety-after-1", "Any trip that a driver accepted can be reported by its rider or its driver for {{days}} days after it ended or was cancelled.", &[("days", &days)]).into_owned(),
                t.s("safety-after-2", "A moderator reading a report sees the trip’s times, the names of its pickup and drop-off, the two people involved and the trip’s chat. Never coordinates, never a saved place.").to_owned(),
                t.s("safety-after-3", "Rider and driver rate each other from one to five stars. A block works in both directions: a blocked rider’s requests never appear in that driver’s list, and any chat between them closes.").to_owned(),
            ],
        ),
    ];
    let count = stages.len();
    let route = |n: usize, kicker: &'static str| {
        view! {
            <p class="sf-route">
                <span class="sf-box" aria-hidden="true">{number(n as f64)}</span>
                <span class="sf-tab">{kicker}</span>
            </p>
        }
    };
    let signs = stages
        .into_iter()
        .enumerate()
        .map(|(i, (id, kicker, title, items))| {
            let side = match id {
                "during" => chat().into_any(),
                "after" => dial().into_any(),
                _ => arrow(false).into_any(),
            };
            view! {
                <div class="sf-bay" data-stop=i + 1 style=format!("--n:{}", i + 1)>
                    <section class="sf-sign" aria-labelledby=format!("sf-{id}-h")>
                        {gantry(false)}
                        <div class="sf-sign-main">
                            {route(i + 1, kicker)}
                            <h2 class="sf-h2" id=format!("sf-{id}-h")>{title}</h2>
                            <ul class="sf-list">{items.into_iter().map(|item| view! { <li>{item}</li> }).collect_view()}</ul>
                        </div>
                        <div class="sf-sign-side">{side}</div>
                    </section>
                </div>
            }
        })
        .collect_view();

    view! {
        <div class="rmhc-pg sf-page" data-pg="safety">
            <div class="sf-scene">
                <div class="sf-stage">
                    <div class="sf-sky" aria-hidden="true"></div>
                    <div class="sf-ground" aria-hidden="true"></div>
                    <header class="sf-head rmhc-head">
                        <h1 class="rmhc-head-title">{t.s("safety-title", "Safe conduct")}</h1>
                        <p class="sf-line">
                            {t.s("safety-line", "A coach used to travel under a letter of safe conduct. Ours is a set of rules built into the rideshare itself, before, during and after every trip.")}
                        </p>
                        <p class="sf-hint" aria-hidden="true">
                            {t.with("safety-sign-count", "{{n}} signs on the road", &[("n", &count)]).into_owned()}
                        </p>
                    </header>
                    <div class="sf-world">
                        {signs}
                        <div class="sf-bay" data-stop="4" data-verge="yes" style="--n:4">
                            <section class="sf-sign sf-verge" aria-labelledby="sf-places-h">
                                {gantry(true)}
                                <div class="sf-sign-main">
                                    {route(4, t.s("safety-places-kicker", "Your places"))}
                                    <h2 class="sf-h2" id="sf-places-h">{t.s("safety-places-title", "Saved places stay yours")}</h2>
                                    <p class="sf-lede">
                                        {t.s("safety-places-lede", "Home, work and the rest of your saved places are visible only to you. A trip records the names of its pickup and drop-off, and that is what a driver and, if it is reported, a moderator will read.")}
                                    </p>
                                </div>
                                <div class="sf-sign-side">{arrow(true)}</div>
                            </section>
                        </div>
                    </div>
                </div>
            </div>
            <footer class="sf-close">
                <p class="sf-close-line">{t.s("safety-closing", "Ride under safe conduct.")}</p>
                <div class="sf-actions">
                    {cta("/rmh-cars/ride", t.s("cta-ride", "Request a ride"), false)}
                    {cta("/rmh-cars/drive", t.s("cta-drive", "Drive with us"), true)}
                </div>
            </footer>
        </div>
    }
    .into_any()
}
