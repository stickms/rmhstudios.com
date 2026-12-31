//! Five products as five slabs of one stack (`PlatformPage.tsx`). Choosing one, and the slider, are
//! `browser/brand_datacenter/`.

use leptos::prelude::*;

use super::shared::{ROOT, frame, panel_head};
use crate::i18n::use_t;

struct Row {
    code: Option<&'static str>,
    term: &'static str,
    desc: &'static str,
    chip: Option<&'static str>,
}

struct Product {
    id: &'static str,
    code: &'static str,
    name: &'static str,
    heading: &'static str,
    lede: &'static str,
    rows: Vec<Row>,
}

fn row(term: &'static str, desc: &'static str) -> Row {
    Row { code: None, term, desc, chip: None }
}

fn coded(code: &'static str, term: &'static str, desc: &'static str, chip: Option<&'static str>) -> Row {
    Row { code: Some(code), term, desc, chip }
}

fn products() -> [Product; 5] {
    let t = use_t("c-rmh-datacenter");
    [
        Product {
            id: "colocation",
            code: "PL-01",
            name: t.s("home-pl-colo-name", "Colocation"),
            heading: t.s("plat-colo-heading", "Colocation — your hardware, our floor"),
            lede: t.s("plat-colo-lede", "Half racks, full racks and locked cages from a quarter cabinet to a private suite. Sold by drawn kilowatts rather than by rack unit, so a half-empty cabinet full of GPUs is priced honestly and a full cabinet of storage is not penalised for existing."),
            rows: vec![
                row(t.s("plat-colo-t1", "Power"), t.s("plat-colo-t1-desc", "A+B feeds from separate UPS trains and separate generators, metered per PDU and readable through the API. Standard cabinets are provisioned to 12 kW; high-density rows go to 40 kW on liquid.")),
                row(t.s("plat-colo-t2", "Remote hands"), t.s("plat-colo-t2-desc", "Staffed 24/7 at every campus, with a 15-minute response commitment on a P1. Reboots, media swaps and cabling are included; anything longer than an hour is quoted before it starts.")),
                row(t.s("plat-colo-t3", "Cross-connects"), t.s("plat-colo-t3-desc", "A one-time install fee and no monthly rent. Connecting to another tenant in the same building should not be an annuity, and treating it as one is why so much traffic takes a detour through an exchange.")),
                row(t.s("plat-colo-t4", "Change windows"), t.s("plat-colo-t4-desc", "Published a quarter ahead, because we schedule our own platform migrations against the same calendar. Emergency work is announced within 30 minutes of the decision, not after it.")),
            ],
        },
        Product {
            id: "bare-metal",
            code: "PL-02",
            name: t.s("home-pl-metal-name", "Bare metal"),
            heading: t.s("plat-metal-heading", "Bare metal — a whole machine, provisioned in minutes"),
            lede: t.s("plat-metal-lede", "Single-tenant servers with no hypervisor between your workload and the silicon: no noisy neighbour, no steal time, and a NUMA topology that is the one on the datasheet."),
            rows: vec![
                coded("GP", t.s("plat-metal-gp", "General purpose"), t.s("plat-metal-gp-desc", "32–192 cores, 256 GB–3 TB, dual 25G. The default for application and database tiers."), Some(t.s("chip-minutes", "Ready in ~7 min"))),
                coded("ST", t.s("plat-metal-st", "Storage dense"), t.s("plat-metal-st-desc", "Up to 1.2 PB raw per chassis on spinning disk, or 240 TB of NVMe for hot sets."), Some(t.s("chip-raid", "Hardware or ZFS"))),
                coded("MEM", t.s("plat-metal-mem", "Memory optimised"), t.s("plat-metal-mem-desc", "Up to 12 TB of RAM for in-memory databases and analytics that refuse to shard."), Some(t.s("chip-numa", "Pinned NUMA"))),
            ],
        },
        Product {
            id: "accelerated",
            code: "PL-03",
            name: t.s("home-pl-gpu-name", "Accelerated compute"),
            heading: t.s("plat-gpu-heading", "Accelerated compute — halls built for 40 kW racks"),
            lede: t.s("plat-gpu-lede", "A training run does not fail because the GPUs are slow; it fails because the rack cannot dissipate them. These halls are direct-to-chip liquid cooled from the slab up, with a coolant distribution unit per row and a dry cooler loop that never touches the building chillers."),
            rows: vec![
                row(t.s("plat-gpu-t1", "By the node"), t.s("plat-gpu-t1-desc", "Eight accelerators, NVLink inside the chassis, 400G to the fabric. Hourly, or reserved for a year at roughly a third of that.")),
                row(t.s("plat-gpu-t2", "By the pod"), t.s("plat-gpu-t2-desc", "Thirty-two nodes on a non-blocking rail-optimised fabric, delivered as one scheduler domain with a shared parallel filesystem.")),
                row(t.s("plat-gpu-t3", "Bring your own"), t.s("plat-gpu-t3-desc", "If you already own the accelerators, we will cool them. Liquid-ready cabinets are available in Ashburn, Singapore and Frankfurt with manifolds pre-plumbed.")),
                row(t.s("plat-gpu-t4", "What we tell you first"), t.s("plat-gpu-t4-desc", "Lead time, honestly. Accelerator supply moves, and a delivery date we cannot hold is worth less to you than a slot two months out that we can.")),
            ],
        },
        Product {
            id: "storage",
            code: "PL-04",
            name: t.s("home-pl-storage-name", "Storage"),
            heading: t.s("plat-store-heading", "Storage — in the same building as the compute"),
            lede: t.s("plat-store-lede", "Block, object and archive tiers on the same floor as your servers, reachable over a cross-connect rather than the internet — which is the difference between a restore that is a scheduling problem and one that is a budget problem."),
            rows: vec![
                row(t.s("plat-store-block", "Block"), t.s("plat-store-block-desc", "Triple-replicated NVMe, single-digit millisecond p99, snapshots that do not stall the writer. Attaches to bare metal and to colocated hosts alike.")),
                row(t.s("plat-store-object", "Object"), t.s("plat-store-object-desc", "S3-compatible, erasure coded across three halls in a region, versioned and object-locked where a retention rule says so. No egress charge within our own network.")),
                row(t.s("plat-store-archive", "Archive"), t.s("plat-store-archive-desc", "LTO in a robot library, two copies in two campuses, retrieval measured in hours and quoted before you commit. Written, verified and periodically re-read rather than assumed.")),
            ],
        },
        Product {
            id: "resilience",
            code: "PL-05",
            name: t.s("home-pl-dr-name", "Resilience"),
            heading: t.s("plat-dr-heading", "Resilience — a second site, and a rehearsal you cannot skip"),
            lede: t.s("plat-dr-lede", "A warm standby on a different grid interconnection and a different fibre path, replicated over the backbone at no egress cost. The contract requires two rehearsed failovers a year, because an untested plan is a document rather than a recovery."),
            rows: vec![
                coded("RPO", t.s("plat-dr-rpo", "Down to 30 seconds"), t.s("plat-dr-rpo-desc", "Continuous block replication between campuses in the same region, or asynchronous across regions."), None),
                coded("RTO", t.s("plat-dr-rto", "Under 15 minutes"), t.s("plat-dr-rto-desc", "Measured at the last rehearsal, not at the design review — and the report is yours."), None),
                coded("TEST", t.s("plat-dr-test", "Twice a year"), t.s("plat-dr-test-desc", "Scheduled with you, run against production data, and written up whether or not it went well."), None),
            ],
        },
    ]
}

/// The drawing on the top face of each slab, in a 64-unit box.
fn pictogram(i: usize) -> AnyView {
    match i {
        0 => view! {
            <g>
                <rect x="18" y="2" width="28" height="60"></rect>
                {[10, 20, 30, 40, 50].map(|y| view! { <path d=format!("M22 {y}H42M38 {}h4", y + 4)></path> }).into_iter().collect_view()}
            </g>
        }
        .into_any(),
        1 => view! {
            <g>
                <rect x="2" y="20" width="60" height="24"></rect>
                <path d="M9 28H30M9 36H30M40 32h14"></path>
                <circle cx="54" cy="27" r="2"></circle>
            </g>
        }
        .into_any(),
        2 => view! {
            <g>
                <rect x="12" y="12" width="40" height="40"></rect>
                <rect x="24" y="24" width="16" height="16"></rect>
                {[20, 32, 44].map(|v| view! { <path d=format!("M{v} 2V12M{v} 52V62M2 {v}H12M52 {v}H62")></path> }).into_iter().collect_view()}
            </g>
        }
        .into_any(),
        3 => view! {
            <g>
                {[4, 21, 38]
                    .map(|y| view! {
                        <g>
                            <ellipse cx="32" cy=y + 6 rx="28" ry="8"></ellipse>
                            <path d=format!("M4 {}V{}M60 {}V{}", y + 6, y + 15, y + 6, y + 15)></path>
                        </g>
                    })
                    .into_iter()
                    .collect_view()}
                <path d="M4 53a28 8 0 0 0 56 0"></path>
            </g>
        }
        .into_any(),
        _ => view! {
            <g>
                <rect x="1" y="14" width="24" height="36"></rect>
                <rect x="39" y="14" width="24" height="36"></rect>
                <path d="M25 26H39M34 21l5 5-5 5M39 40H25M30 35l-5 5 5 5"></path>
            </g>
        }
        .into_any(),
    }
}

/* The stack is one flat SVG in a low isometric projection. */
const IX: f64 = 0.9;
const IY: f64 = 0.38;
const W: f64 = 240.0;
const D: f64 = 150.0;
const THICK: f64 = 20.0;
const PITCH: f64 = 100.0;
const PULL: f64 = 54.0;

fn iso(x: f64, y: f64, z: f64) -> (f64, f64) {
    let one = |v: f64| (v * 10.0).round() / 10.0;
    (one((x - y) * IX), one((x + y) * IY - z))
}

fn points(corners: &[(f64, f64, f64)]) -> String {
    corners
        .iter()
        .map(|&(x, y, z)| {
            let (x, y) = iso(x, y, z);
            format!("{x:.1},{y:.1}")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn slab(i: usize, id: &'static str) -> impl IntoView {
    let z = i as f64 * PITCH + THICK;
    let top = points(&[(0.0, 0.0, z), (W, 0.0, z), (W, D, z), (0.0, D, z)]);
    let front = points(&[(0.0, D, z), (W, D, z), (W, D, z - THICK), (0.0, D, z - THICK)]);
    let side = points(&[(W, 0.0, z), (W, D, z), (W, D, z - THICK), (W, 0.0, z - THICK)]);
    let (cx, cy) = iso(W / 2.0, D / 2.0, z);
    let k = D * 0.5 / 64.0;
    let (nx, ny) = iso(0.0, D, z - THICK);
    view! {
        <g class="pf-slab" data-ours=(i < 2).to_string() data-active=(i == 0).then_some("true") data-product=id aria-hidden="true">
            {(i == 0).then(|| view! { <polygon class="pf-ring" points=top.clone()></polygon> })}
            <polygon class="pf-front" points=front></polygon>
            <polygon class="pf-side" points=side></polygon>
            <polygon class="pf-top" points=top.clone()></polygon>
            <g class="pf-pic" transform=format!("translate({cx} {cy}) matrix({IX} {IY} {} {IY} 0 0) scale({k}) translate(-32 -32)", -IX)>
                {pictogram(i)}
            </g>
            <text class="pf-no" x=nx + 6.0 y=ny + 22.0>{format!("{:02}", i + 1)}</text>
        </g>
    }
}

fn sheet(p: &Product, active: bool) -> impl IntoView + use<> {
    let sub = p.heading.split_once(" — ").map_or(p.heading, |(_, sub)| sub);
    let (heading_id, labelled) = (format!("{}-h", p.id), format!("{}-h", p.id));
    let rows = p
        .rows
        .iter()
        .map(|r| {
            view! {
                <div class="pf-row">
                    <dt>
                        {r.code.map(|code| view! { <span class="pf-rowcode">{code}</span> })}
                        {r.term}
                    </dt>
                    <dd>
                        {r.desc}
                        {r.chip.map(|chip| view! { <span class="pf-chip">{chip}</span> })}
                    </dd>
                </div>
            }
        })
        .collect_view();
    view! {
        <section id=p.id class="pf-sheet" hidden=!active aria-labelledby=labelled>
            <p class="pf-code">{p.code}</p>
            <h2 id=heading_id class="pf-name">{p.name}</h2>
            <p class="pf-sub">{sub}</p>
            <p class="pf-lede">{p.lede}</p>
            <dl class="pf-spec">{rows}</dl>
        </section>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-datacenter");
    let products = products();
    let view_box = format!(
        "{} {} {} {}",
        -(D * IX) - 14.0,
        -(PITCH * 4.0 + THICK) - 14.0,
        (W + D + PULL) * IX + 28.0,
        (W + D + PULL) * IY + PITCH * 4.0 + THICK + 28.0
    );
    let stack = products.iter().enumerate().map(|(i, p)| slab(i, p.id)).collect_view();
    let tabs = products
        .iter()
        .enumerate()
        .map(|(i, p)| {
            view! {
                <button type="button" class="pf-tab" aria-pressed=(i == 0).to_string() data-product=p.id>
                    <span class="pf-tab-n">{i + 1}</span>
                    <span class="pf-tab-t">{p.name}</span>
                </button>
            }
        })
        .collect_view();
    let sheets = products.iter().enumerate().map(|(i, p)| sheet(p, i == 0)).collect_view();
    let lamps = (0..5)
        .map(|i| view! { <i class="dc-seg" style=format!("--i:{i}") data-on=(i < 2).to_string()></i> })
        .collect_view();
    let main = view! {
        <div class="pf-page">
            <header class="pf-head">
                {panel_head("platform", None)}
                <h1 class="pf-h1">{t.s("plat-description", "The same halls, sold at whichever layer you want to stop caring at.")}</h1>
                <p class="pf-intro">
                    {t.s("plat-lede-2", "Five depths of one building, from an empty cage you rack yourself to a pod of accelerators we run for you. The power train and the network underneath do not change. Moving between depths is a contract change, not a migration.")}
                </p>
            </header>
            <div class="pf-grid">
                <div class="pf-left">
                    <div class="pf-stage">
                        <svg class="pf-stack" viewBox=view_box preserveAspectRatio="xMidYMid meet" aria-hidden="true">
                            {stack}
                        </svg>
                    </div>
                    <div class="pf-control">
                        <label for="pf-range" class="pf-clabel">
                            {t.s("plat-slider", "Stop caring at layer")} " " <b>"2"</b>
                        </label>
                        <input
                            id="pf-range"
                            class="pf-range"
                            type="range"
                            min="0"
                            max="5"
                            step="1"
                            value="2"
                            aria-describedby="pf-readout"
                        />
                        <p
                            id="pf-readout"
                            class="pf-readout"
                            role="status"
                            data-words=t.with("plat-readout", "You own {{you}} layers, we own {{us}}.", &[("you", &"%you%"), ("us", &"%us%")])
                        >
                            {t.with("plat-readout", "You own {{you}} layers, we own {{us}}.", &[("you", &3), ("us", &2)])}
                        </p>
                        <div class="dc-led pf-led" data-dc-light="" aria-hidden="true">{lamps}</div>
                        <p
                            class="dc-label pf-led-key"
                            data-words=t.with("plat-led-key", "RMH {{us}} · You {{you}}", &[("you", &"%you%"), ("us", &"%us%")])
                        >
                            {t.with("plat-led-key", "RMH {{us}} · You {{you}}", &[("us", &2), ("you", &3)])}
                        </p>
                    </div>
                </div>
                <div class="pf-right">
                    <div class="pf-drawer">
                        <div class="pf-tabs" role="group" aria-label=t.s("plat-tabs", "The five products")>{tabs}</div>
                        {sheets}
                    </div>
                </div>
            </div>
            <footer class="pf-cta">
                <h2 class="pf-cta-h">{t.s("plat-cta-heading", "Send a load, get a hall")}</h2>
                <p class="pf-cta-p">
                    {t.s("plat-cta-body", "Kilowatts, cabinets, regions and compliance obligations. A quote comes back within two working days, with the campuses that do not fit named as well as the ones that do.")}
                </p>
                <div class="pf-cta-row">
                    <a href=format!("{ROOT}/contact") class="pf-btn">{t.s("request-capacity", "Request capacity")}</a>
                    <a href=format!("{ROOT}/sla") class="pf-link">{t.s("plat-cta-sla", "Read the service levels")}</a>
                </div>
            </footer>
        </div>
    };
    frame("platform", &format!("{ROOT}/platform"), main)
}
