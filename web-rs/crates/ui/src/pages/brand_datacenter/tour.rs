//! The walk from the front door to the NOC, as eight doors (`TourPage.tsx`). The server draws every door open; the
//! leaves, the place kept on the plan and the keys are `browser/brand_datacenter/`.

use leptos::prelude::*;

use super::shared::{ROOT, desk_href, frame, panel_head};
use crate::i18n::use_t;

/// The plan, 200 x 600: each room's box and the port that stands for it.
const ROOMS: [([u32; 4], [u32; 2]); 8] = [
    ([24, 14, 152, 52], [100, 40]),
    ([84, 66, 32, 44], [100, 88]),
    ([16, 110, 168, 190], [150, 140]),
    ([30, 150, 70, 60], [65, 180]),
    ([112, 232, 58, 56], [141, 260]),
    ([16, 320, 104, 54], [68, 347]),
    ([16, 394, 168, 96], [150, 442]),
    ([56, 512, 88, 62], [100, 543]),
];

struct Door {
    id: &'static str,
    name: &'static str,
    room: &'static str,
    body: &'static str,
    alt: &'static str,
}

fn doors() -> [Door; 8] {
    let t = use_t("c-rmh-datacenter");
    [
        Door {
            id: "lobby",
            name: t.s("tour-1-name-2", "Lobby"),
            room: t.s("tour-1-room", "Perimeter and lobby · L1, L2"),
            body: t.s("tour-1-body", "You arrive through a vehicle trap and an anti-ram fence to a staffed desk. Your name is on a ticket raised at least 24 hours ago, and the photo ID you bring has to match it. Nobody is on the floor without one."),
            alt: t.s("tour-1-photo-2", "A standing lobby desk with a brass lamp, beneath two glazed notice boards on a stone wall."),
        },
        Door {
            id: "mantrap",
            name: t.s("tour-2-name-2", "Mantrap"),
            room: t.s("tour-2-room", "Interlock · L3"),
            body: t.s("tour-2-body", "A single-occupancy interlock that weighs you and reads your badge. The door behind closes before the one in front opens, so tailgating is not against the rules; it is impossible."),
            alt: t.s("tour-2-photo-2", "A caged revolving turnstile and a keypad door in a white corridor."),
        },
        Door {
            id: "hall",
            name: t.s("tour-3-name-2", "Data hall"),
            room: t.s("tour-3-room", "Cold aisle, hot aisle · L4"),
            body: t.s("tour-3-body-2", "Ninety-six metres of cabinets at Ashburn, cold aisle in front and a contained hot aisle behind. Biometric at the hall door; cameras on every aisle, kept 90 days."),
            alt: t.s("tour-3-photo-2", "A row of perforated-door cabinets receding down an aisle."),
        },
        Door {
            id: "cage",
            name: t.s("tour-4-name-2", "Your cage"),
            room: t.s("tour-4-room", "Cage and cabinet · L5"),
            body: t.s("tour-4-body", "Biometric again at the cage, an electronic lock on every cabinet and a log of each opening you can export. The A and B busway taps are labelled at the top of the rack, metered per outlet."),
            alt: t.s("tour-4-photo-2", "A wire-mesh cage beside a row of locked cabinets, with a crash cart parked in front."),
        },
        Door {
            id: "meetme",
            name: t.s("tour-5-name-2", "Meet-me room"),
            room: t.s("tour-5-room", "Carriers and cross-connects"),
            body: t.s("tour-5-body", "Fourteen carriers at Ashburn, eighteen at Frankfurt, entering through two diverse conduits. A cross-connect from your cage to any of them is a one-time fee and a patch documented with both ends named."),
            alt: t.s("tour-5-photo-2", "Racks of switches and routers with bundles of patch cables looking up the rack."),
        },
        Door {
            id: "electrical",
            name: t.s("tour-6-name-2", "Electrical rooms"),
            room: t.s("tour-6-room", "Switchgear and UPS"),
            body: t.s("tour-6-body", "Two of everything, in two rooms with a fire wall between them: switchgear, then two lithium-ion UPS trains, each holding the hall for eight minutes. Either room can be shut for work while the hall runs on the other."),
            alt: t.s("tour-6-photo-2", "A curved switchboard of round dials and breaker switches above an operator’s desk."),
        },
        Door {
            id: "plant",
            name: t.s("tour-7-name-2", "Plant yard and roof"),
            room: t.s("tour-7-room", "Plant yard and roof deck"),
            body: t.s("tour-7-body", "The generator yard, with 72 hours of fuel and two contracted resupply routes, then up to the roof deck where the dry coolers and chillers reject the heat — or, at Frankfurt, the exchangers that sell it."),
            alt: t.s("tour-7-photo-2", "A diesel generator set with its radiator and exhaust pipework in a plant room."),
        },
        Door {
            id: "noc",
            name: t.s("tour-8-name-2", "NOC"),
            room: t.s("tour-8-room", "Network operations centre"),
            body: t.s("tour-8-body", "Where it ends: the room that watches all six campuses. Every outlet’s draw at one-minute resolution, every inlet temperature, every border router. A P1 raised here is acknowledged in fifteen minutes by a named person."),
            alt: t.s("tour-8-photo-2", "A curved control-room wall of chart recorders and indicator panels around a central console."),
        },
    ]
}

fn plan(doors: &[Door; 8]) -> impl IntoView + use<> {
    let t = use_t("c-rmh-datacenter");
    let port = |i: usize| {
        t.with("tour-port", "Door {{n}}: {{name}}", &[("n", &(i + 1)), ("name", &doors[i].name)]).into_owned()
    };
    let strip = (0..doors.len())
        .map(|i| {
            view! {
                <li>
                    <a href=format!("#tour-door-{}", i + 1) aria-current=(i == 0).then_some("step") aria-label=port(i) data-port=i>
                        {i + 1}
                    </a>
                </li>
            }
        })
        .collect_view();
    let route: String =
        ROOMS.iter().enumerate().map(|(i, (_, [x, y]))| format!("{}{x} {y}", if i == 0 { "M" } else { "L" })).collect();
    let rooms = ROOMS
        .iter()
        .enumerate()
        .map(|(i, &([x, y, w, h], _))| {
            view! { <rect class=if i == 0 { "tr-room is-lit" } else { "tr-room" } x=x y=y width=w height=h></rect> }
        })
        .collect_view();
    let racks = (0..5)
        .map(|k| {
            let y = 192 + k * 22;
            view! { <path class="tr-rows" d=format!("M28 {y}H92M112 {y}H176")></path> }
        })
        .collect_view();
    let ports = ROOMS
        .iter()
        .enumerate()
        .map(|(i, &(_, [x, y]))| {
            view! {
                <a
                    href=format!("#tour-door-{}", i + 1)
                    aria-label=port(i)
                    aria-current=(i == 0).then_some("step")
                    class=if i == 0 { "tr-port is-lit" } else { "tr-port" }
                    data-port=i
                >
                    <circle class="tr-hit" cx=x cy=y r="22"></circle>
                    <circle class="tr-dot" cx=x cy=y r="13"></circle>
                    <text x=x y=y + 5 text-anchor="middle">{i + 1}</text>
                </a>
            }
        })
        .collect_view();
    let now = t.with("tour-now", "Door {{n}} of {{total}}", &[("n", &1), ("total", &doors.len())]).into_owned();
    view! {
        <aside class="tr-plan" aria-label=t.s("tour-plan-label", "Plan of the hall, with the eight stations")>
            <div class="tr-badge" aria-hidden="true">
                <span>{t.s("tour-badge", "ACCESS")}</span>
                <b>"01"</b>
                <span>"/ 08"</span>
            </div>
            <p class="tr-now" role="status" aria-live="polite">
                <span
                    class="tr-now-n"
                    data-words=t.with("tour-now", "Door {{n}} of {{total}}", &[("n", &"%n%"), ("total", &doors.len())])
                >
                    {now}
                </span>
                <span class="tr-now-name">{doors[0].name}</span>
            </p>
            <ol class="tr-strip">{strip}</ol>
            <svg class="tr-plan-svg" viewBox="0 0 200 600">
                <path class="tr-route" d=route></path>
                {rooms}
                {racks}
                <path class="tr-rows" d="M68 320V374"></path>
                {ports}
            </svg>
        </aside>
    }
}

fn door(i: usize, d: &Door) -> impl IntoView + use<> {
    let t = use_t("c-rmh-datacenter");
    let (heading, labelled) = (format!("tour-h-{}", i + 1), format!("tour-h-{}", i + 1));
    let second = (d.id == "mantrap").then(|| {
        view! {
            <i class="tr-leaf tr-leaf-a tr-leaf-2"></i>
            <i class="tr-leaf tr-leaf-b tr-leaf-2"></i>
        }
    });
    view! {
        <section id=format!("tour-door-{}", i + 1) class="tr-door" data-i=i aria-labelledby=labelled style=format!("--i:{i}")>
            <div class="tr-media">
                <img
                    src=format!("/rmh-datacenter/tour-{}.webp", d.id)
                    alt=d.alt
                    width="1440"
                    height="900"
                    loading=(i != 0).then_some("lazy")
                    decoding="async"
                />
                <i class="tr-leaf tr-leaf-a"></i>
                <i class="tr-leaf tr-leaf-b"></i>
                {second}
            </div>
            <div class="tr-card">
                <p class="tr-tag">
                    {t.with("tour-door-of", "Door {{n}} of {{total}}", &[("n", &(i + 1)), ("total", &8)])}
                    <span>{format!(" · {}", d.room)}</span>
                </p>
                <h2 id=heading class="tr-h2" tabindex="-1">{d.name}</h2>
                <p class="tr-body">{d.body}</p>
            </div>
        </section>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let doors = doors();
    let sections = doors.iter().enumerate().map(|(i, d)| door(i, d)).collect_view();
    let main = view! {
        <div class="tr-page" data-cur="1">
            <header class="tr-head">
                {panel_head("tour", None)}
                <h1 class="tr-h1">{t.s("tour-title-2", "From the front door to the NOC, in eight doors.")}</h1>
                <p class="tr-lede">
                    {t.s("tour-lede-2", "The tour every campus runs on weekday mornings, escorted by the engineer who runs that floor. Scroll to walk it; the plan beside you keeps your place. The figures are Ashburn’s unless a door says otherwise.")}
                </p>
            </header>
            <div class="tr-walk">
                {plan(&doors)}
                <div class="tr-doors" role="group" aria-label=t.s("tour-doors-label", "The eight doors of the tour")>
                    {sections}
                    <section class="tr-end" aria-labelledby="tour-end-h">
                        <h2 id="tour-end-h" class="tr-end-h">{t.s("fac-cta-heading", "Walk the hall before you sign for it")}</h2>
                        <p class="tr-end-p">
                            {t.s("con-response-tour", "Site tours run on weekday mornings and are escorted by the engineer who runs that floor. Bring photo ID that matches the name on the request.")}
                        </p>
                        <div class="tr-end-links">
                            <a href=desk_href("Site tour") class="tr-btn">{t.s("book-a-tour", "Book a tour")}</a>
                            <a href=format!("{ROOT}/facilities") class="tr-link">{t.s("all-six-campuses", "All six campuses")}</a>
                        </div>
                        <p class="tr-credit">
                            {t.s("tour-credit-3", "The stills are found photographs, graded to one graphite tone: the hall, the cage and the meet-me room by Brett Sayles and Sergei Starostin (Pexels); the generator by Mikael Häggström (CC0); the lobby desk by Carol M. Highsmith, the turnstile, the switchboard and the control room from the Historic American Engineering Record (Library of Congress).")}
                        </p>
                    </section>
                </div>
            </div>
        </div>
    };
    frame("tour", &format!("{ROOT}/tour"), main)
}
