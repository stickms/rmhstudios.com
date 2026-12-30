//! RMH Datacenter: its own frame and look, on the sheets its React routes link (`Page::bare`). The React version is
//! `components/rmh-datacenter/`; the figures and arithmetic are `calc/brand_datacenter.rs`.
//!
//! The front page's globe and the campus model's WebGL are not drawn: both show what React shows without WebGL.

mod campus;
mod contact;
mod cooling;
mod facilities;
mod home;
mod network;
mod platform;
mod power;
mod power_drawing;
mod shared;
mod sla;
mod sustainability;
mod tour;

use super::page::{Kept, PAGE, Page, drawn};

/// What every page of the site is, but for where and what it says.
const SITE: Page = Page { bare: true, script: true, kept: Kept::Shortly, ..PAGE };

pub const HOME: Page = Page {
    path: "/rmh-datacenter",
    route: "/rmh-datacenter/",
    title: "RMH Datacenter — Colocation, Bare Metal and Accelerated Compute",
    description: "The infrastructure arm of RMH Studios. Six owned campuses with colocation, bare metal, liquid-cooled accelerated compute, storage and disaster recovery.",
    draw: |_, _| drawn(home::page()),
    ..SITE
};

pub const FACILITIES: Page = Page {
    path: "/rmh-datacenter/facilities",
    route: "/rmh-datacenter/facilities/",
    title: "Facilities — RMH Datacenter",
    description: "Six owned campuses in Ashburn, Dublin, Singapore, Frankfurt, Hillsboro and São Paulo, with the power, cooling, PUE and attestations of each.",
    draw: |_, _| drawn(facilities::page()),
    ..SITE
};

pub const CAMPUS: Page = Page {
    path: "/rmh-datacenter/facilities/:campus",
    route: "/rmh-datacenter/facilities/$campus",
    draw: |address, _| campus::draw(address),
    ..SITE
};

pub const POWER: Page = Page {
    path: "/rmh-datacenter/power",
    route: "/rmh-datacenter/power",
    title: "Power — RMH Datacenter",
    description: "The 2N power train from substation to PDU, the trailing PUE of every campus with the worst included, and where the heat goes afterwards.",
    draw: |_, _| drawn(power::page()),
    ..SITE
};

pub const COOLING: Page = Page {
    path: "/rmh-datacenter/cooling",
    route: "/rmh-datacenter/cooling",
    title: "Cooling — RMH Datacenter",
    description: "Free cooling, rear-door exchangers and direct-to-chip liquid, chosen by climate; a thermal model of one hall under each, and the PUE and WUE of every campus.",
    draw: |_, _| drawn(cooling::page()),
    ..SITE
};

pub const NETWORK: Page = Page {
    path: "/rmh-datacenter/network",
    route: "/rmh-datacenter/network",
    title: "Network — RMH Datacenter",
    description: "One autonomous system across six campuses: a 400G private backbone, 640+ settlement-free peers, always-on DDoS scrubbing and the measured latency between every pair of campuses.",
    draw: |_, _| drawn(network::page()),
    ..SITE
};

pub const PLATFORM: Page = Page {
    path: "/rmh-datacenter/platform",
    route: "/rmh-datacenter/platform",
    title: "Platform — RMH Datacenter",
    description: "Colocation, bare metal, liquid-cooled accelerated compute, storage and resilience: the same halls, power and network, sold at five depths and quoted against a load.",
    draw: |_, _| drawn(platform::page()),
    ..SITE
};

pub const SLA: Page = Page {
    path: "/rmh-datacenter/sla",
    route: "/rmh-datacenter/sla",
    title: "Service levels — RMH Datacenter",
    description: "99.999% power and cooling availability, the credit schedule from the first missed minute, response times, maintenance policy and exclusions, with a credit calculator.",
    draw: |_, _| drawn(sla::page()),
    ..SITE
};

pub const SUSTAINABILITY: Page = Page {
    path: "/rmh-datacenter/sustainability",
    route: "/rmh-datacenter/sustainability",
    title: "Sustainability — RMH Datacenter",
    description: "Where each RMH campus buys its power, the 91% bought on renewable PPAs, heat exported into district heating, water counted per campus, and what we do not claim.",
    draw: |_, _| drawn(sustainability::page()),
    ..SITE
};

pub const TOUR: Page = Page {
    path: "/rmh-datacenter/tour",
    route: "/rmh-datacenter/tour",
    title: "Hall tour — RMH Datacenter",
    description: "Walk an RMH campus door by door: lobby, mantrap, data hall, cage, meet-me room, electrical rooms, plant and the NOC, with the figures an engineer would show you.",
    draw: |_, _| drawn(tour::page()),
    ..SITE
};

/// `?intent=` picks the desk, so what one reader got is not kept for the next.
pub const CONTACT: Page = Page {
    path: "/rmh-datacenter/contact",
    route: "/rmh-datacenter/contact",
    title: "Contact — RMH Datacenter",
    description: "Request capacity from RMH Datacenter: the colocation, bare metal, accelerated compute, peering, site-tour and sustainability-reporting desks, with what each one commits to answering in.",
    kept: Kept::No,
    draw: |address, _| drawn(contact::page(address.query("intent"))),
    ..SITE
};
