//! Adaptive Intelligence (`components/rmhtech/`): the pages that are documents. Each has a frame of its own (the bar,
//! the menu and the footer), takes the stylesheets of its React route, and is drawn whole here; what moves or answers
//! is a behaviour (`browser/adaptive.rs`). The simulators and the other pages of the site stay React's.

mod careers;
mod contact;
mod credits;
mod ethics;
mod frame;
mod kit;
mod open_problems;

use std::collections::HashMap;

use serde::Deserialize;

use super::{Answers, PAGE, Page};

/// What the build takes from the React app (`scripts/web-rs/adaptive.ts`).
#[derive(Deserialize, Default)]
pub struct Data {
    photos: Vec<Photo>,
    hall: Vec<String>,
    refs: Vec<Reference>,
    arbor: Arbor,
    lists: HashMap<String, Vec<String>>,
}

#[derive(Deserialize, Clone)]
struct Photo {
    id: String,
    src: String,
    srcset: Option<String>,
    width: u32,
    height: u32,
    year: u32,
    bitmap: bool,
    credit: String,
    source: String,
}

#[derive(Deserialize)]
struct Reference {
    id: String,
    authors: String,
    year: u32,
    title: String,
    venue: String,
    url: String,
    problems: Vec<u32>,
}

#[derive(Deserialize, Default)]
struct Arbor {
    paths: Vec<ArborPath>,
    soma: String,
    tips: Vec<(f64, f64)>,
}

#[derive(Deserialize)]
struct ArborPath {
    d: String,
    depth: u32,
    w: f64,
    twig: bool,
}

fn data(answers: &Answers) -> Option<Data> {
    answers.found(0)
}

const BASE: Page = Page { script: true, bare: true, parts: &["adaptive"], data: Some("adaptive-intelligence"), ..PAGE };

pub const CAREERS: Page = Page {
    path: "/adaptive-intelligence/careers",
    route: "/adaptive-intelligence/careers",
    title: "Careers — Adaptive Intelligence",
    description: "Founding roles in simulation numerics, the Ledger, computational neuroscience and neuromorphic software.",
    draw: careers::draw,
    ..BASE
};

pub const CONTACT: Page = Page {
    path: "/adaptive-intelligence/contact",
    route: "/adaptive-intelligence/contact",
    title: "Request access — Adaptive Intelligence",
    description: "Request early access to the Emulator, or write to the team.",
    draw: contact::draw,
    ..BASE
};

pub const CREDITS: Page = Page {
    path: "/adaptive-intelligence/credits",
    route: "/adaptive-intelligence/credits",
    title: "Credits — Adaptive Intelligence",
    description: "Every photograph and plate on the site, with its photographer, its licence and where it appears.",
    draw: credits::draw,
    ..BASE
};

pub const ETHICS: Page = Page {
    path: "/adaptive-intelligence/ethics",
    route: "/adaptive-intelligence/ethics",
    title: "Ethics — Adaptive Intelligence",
    description: "Claims discipline for brain simulation, and the open questions about the moral status of simulated minds.",
    draw: ethics::draw,
    ..BASE
};

pub const OPEN_PROBLEMS: Page = Page {
    path: "/adaptive-intelligence/open-problems",
    route: "/adaptive-intelligence/open-problems",
    title: "Open problems — Adaptive Intelligence",
    description: "What is not known about simulating nervous systems, what has not been achieved, and an annotated bibliography of the literature the site rests on.",
    draw: open_problems::draw,
    ..BASE
};
