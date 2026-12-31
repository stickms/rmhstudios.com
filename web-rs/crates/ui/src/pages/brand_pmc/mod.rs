//! RMH PMC: its own frame and look, on the sheets its React routes link (`Page::bare`).
//!
//! The three WebGL effects (the closing tunnel, the particle chapters, the thermal hero) are not drawn: each stays the
//! still the React page shows without them. `browser/brand_pmc/` moves what moves.

mod article;
mod capabilities;
mod company;
mod frame;
mod home;
mod media;
mod operations;
mod parts;
mod units;

use super::{Kept, PAGE, Page};

const BASE: Page = Page { bare: true, script: true, kept: Kept::Shortly, ..PAGE };

pub const HOME: Page = Page {
    path: "/rmh-pmc",
    route: "/rmh-pmc/",
    title: "RMH PMC: Peace through lethality",
    description: "RMH PMC is a private military company. Special operations, intelligence, influence, protective services and sovereign solutions, delivered by warfighters. Apologies are not issued.",
    asks: Some(home::asks),
    draw: home::draw,
    ..BASE
};

pub const CAPABILITIES: Page = Page {
    path: "/rmh-pmc/capabilities",
    route: "/rmh-pmc/capabilities/",
    title: "Capabilities — RMH PMC",
    description: "Every RMH PMC unit, under five umbrellas: Special Operations, Intelligence, Influence, Protective Services and Sovereign Solutions. Lethality included.",
    draw: capabilities::overview,
    ..BASE
};

/// Its head depends on the umbrella.
pub const UMBRELLA: Page = Page {
    path: "/rmh-pmc/capabilities/:id",
    route: "/rmh-pmc/capabilities/$id",
    draw: capabilities::umbrella,
    ..BASE
};

pub const CAREERS: Page = Page {
    path: "/rmh-pmc/careers",
    route: "/rmh-pmc/careers",
    title: "Careers — RMH PMC",
    description: "Four selection stages, six roles, one standard: operators from tier-one special forces units and officers from the best intelligence agencies.",
    draw: company::careers,
    ..BASE
};

pub const COMMAND: Page = Page {
    path: "/rmh-pmc/command",
    route: "/rmh-pmc/command",
    title: "Command — RMH PMC",
    description: "One command, one standard and six binding principles. How RMH PMC is run, and why lawyers are not invited to the operations centre.",
    draw: company::command,
    ..BASE
};

pub const CONTACT: Page = Page {
    path: "/rmh-pmc/contact",
    route: "/rmh-pmc/contact",
    title: "Contact — RMH PMC",
    description: "Open a channel with RMH PMC. Route an inquiry to operations, intelligence, protective services, selection or media. Vetting is mandatory.",
    draw: company::contact,
    ..BASE
};

pub const OPERATIONS: Page = Page {
    path: "/rmh-pmc/operations",
    route: "/rmh-pmc/operations",
    title: "Operations: Los Sueños — RMH PMC",
    description: "Los Sueños, order restored: three nights, three operations, three records. Plus every statement RMH PMC has cleared for release. No questions.",
    asks: Some(operations::asks),
    draw: operations::draw,
    ..BASE
};

/// One newsroom release; its head is the post's.
pub const ARTICLE: Page = Page {
    path: "/rmh-pmc/newsroom/:slug",
    route: "/rmh-pmc/newsroom/$slug",
    asks: Some(article::asks),
    draw: article::draw,
    ..BASE
};
