//! Adaptive Intelligence (RMH Tech): its own frame and look, on the sheets its React routes link (`Page::bare`).
//!
//! The markup is the React pages' own, kept as templates under `html/` with every translated string marked by its key
//! and English ([`frame`]). What changes in the browser is `browser/brand_rmhtech/`, on that markup.

mod frame;

use leptos::prelude::*;

use super::page::{Drawn, Head, Image, Kept, PAGE, Page, drawn};
use crate::address::Address;

const BASE: Page = Page { kept: Kept::Shortly, script: true, bare: true, ..PAGE };

fn page(path: &str, ground: &'static str, main: &'static str) -> Option<Drawn> {
    let inner = frame::whole(main, path);
    drawn(view! { <div class="tmc-root" data-ai-ground=ground inner_html=inner></div> })
}

pub const HOME: Page = Page {
    path: "/adaptive-intelligence",
    route: "/adaptive-intelligence/",
    title: "Adaptive Intelligence — the brain in silico",
    description: "A brain-simulation lab. Software that runs nervous systems on computers, and the Emulator that proposes, runs and validates the simulations, with every run recorded in a reproducibility Ledger.",
    draw: |_, _| page("/adaptive-intelligence", "paper", include_str!("html/home.html")),
    ..BASE
};

pub const MODELS: Page = Page {
    path: "/adaptive-intelligence/models",
    route: "/adaptive-intelligence/models/",
    title: "Models — Adaptive Intelligence",
    description: "Five neuron models, from leaky integrate-and-fire to multi-compartment cables and rate equations, each with its equations, assumptions and costs.",
    draw: |_, _| page("/adaptive-intelligence/models", "screen", include_str!("html/models.html")),
    ..BASE
};

pub const SIMULATIONS: Page = Page {
    path: "/adaptive-intelligence/simulations",
    route: "/adaptive-intelligence/simulations/",
    title: "Simulations — Adaptive Intelligence",
    description: "Five simulation studies on published models: a Brunel network, a cortical microcircuit, a C. elegans connectome, a time-step study and a neuromorphic port.",
    draw: |_, _| page("/adaptive-intelligence/simulations", "paper", include_str!("html/simulations.html")),
    ..BASE
};

pub const LEDGER: Page = Page {
    path: "/adaptive-intelligence/ledger",
    route: "/adaptive-intelligence/ledger",
    title: "The Ledger — Adaptive Intelligence",
    description: "An append-only record of every simulation run: model version, parameters, seed, integrator, hardware and output hashes, so every figure points back to the run that made it.",
    draw: |_, _| page("/adaptive-intelligence/ledger", "paper", include_str!("html/ledger.html")),
    ..BASE
};

pub const METHOD: Page = Page {
    path: "/adaptive-intelligence/method",
    route: "/adaptive-intelligence/method",
    title: "Method and validation — Adaptive Intelligence",
    description: "What it means for a simulation to match: bit-exact, spike-time and statistical agreement, the statistics we use and the failure modes we look for.",
    draw: |_, _| page("/adaptive-intelligence/method", "paper", include_str!("html/method.html")),
    ..BASE
};

pub const ETHICS: Page = Page {
    path: "/adaptive-intelligence/ethics",
    route: "/adaptive-intelligence/ethics",
    title: "Ethics — Adaptive Intelligence",
    description: "Claims discipline for brain simulation, and the open questions about the moral status of simulated minds.",
    draw: |_, _| page("/adaptive-intelligence/ethics", "paper", include_str!("html/ethics.html")),
    ..BASE
};

pub const CREDITS: Page = Page {
    path: "/adaptive-intelligence/credits",
    route: "/adaptive-intelligence/credits",
    title: "Credits — Adaptive Intelligence",
    description: "Every photograph and plate on the site, with its photographer, its licence and where it appears.",
    draw: |_, _| page("/adaptive-intelligence/credits", "paper", include_str!("html/credits.html")),
    ..BASE
};

pub const CAREERS: Page = Page {
    path: "/adaptive-intelligence/careers",
    route: "/adaptive-intelligence/careers",
    title: "Careers — Adaptive Intelligence",
    description: "Founding roles in simulation numerics, the Ledger, computational neuroscience and neuromorphic software.",
    draw: |_, _| page("/adaptive-intelligence/careers", "paper", include_str!("html/careers.html")),
    ..BASE
};

pub const OPEN_PROBLEMS: Page = Page {
    path: "/adaptive-intelligence/open-problems",
    route: "/adaptive-intelligence/open-problems",
    title: "Open problems — Adaptive Intelligence",
    description: "What is not known about simulating nervous systems, what has not been achieved, and an annotated bibliography of the literature the site rests on.",
    draw: |_, _| page("/adaptive-intelligence/open-problems", "paper", include_str!("html/open_problems.html")),
    ..BASE
};

pub const CONTACT: Page = Page {
    path: "/adaptive-intelligence/contact",
    route: "/adaptive-intelligence/contact",
    title: "Request access — Adaptive Intelligence",
    description: "Request early access to the Emulator, or write to the team.",
    draw: |_, _| page("/adaptive-intelligence/contact", "paper", include_str!("html/contact.html")),
    ..BASE
};

pub const COMPUTE: Page = Page {
    path: "/adaptive-intelligence/compute",
    route: "/adaptive-intelligence/compute",
    title: "Compute-budget calculator — Adaptive Intelligence",
    description: "Neurons, synapses, firing rate and time step in; memory, synaptic events, FLOP and spike communication out. The formula is shown and every constant is editable.",
    draw: |_, _| page("/adaptive-intelligence/compute", "paper", include_str!("html/compute.html")),
    ..BASE
};

pub const NEUROMORPHIC: Page = Page {
    path: "/adaptive-intelligence/neuromorphic",
    route: "/adaptive-intelligence/neuromorphic",
    title: "Neuromorphic hardware — Adaptive Intelligence",
    description: "SpiNNaker, TrueNorth and Loihi: what chips built for spiking networks change about a simulation, and what to measure when porting one.",
    draw: |_, _| page("/adaptive-intelligence/neuromorphic", "paper", include_str!("html/neuromorphic.html")),
    ..BASE
};

pub const EMULATOR: Page = Page {
    path: "/adaptive-intelligence/emulator",
    route: "/adaptive-intelligence/emulator",
    title: "The Emulator — Adaptive Intelligence",
    description: "A simulation co-scientist: it proposes models, picks integrators and time steps, sizes the compute, runs and validates a simulation and logs it. One run, end to end.",
    draw: |_, _| page("/adaptive-intelligence/emulator", "paper", include_str!("html/emulator.html")),
    ..BASE
};

fn model(address: &Address) -> Option<Drawn> {
    let id = address.param("model");
    let (html, title, description, card) = match id {
        "lif" => (
            include_str!("html/model_lif.html"),
            "Leaky integrate-and-fire: the equation, its f–I curve and its cost — Adaptive Intelligence",
            "The leaky integrate-and-fire neuron: one linear ODE and a reset rule, its closed-form firing rate, what it assumes and what a step costs.",
            "/api/og/section/ai-model-lif?v=ai-1",
        ),
        "izhikevich" => (
            include_str!("html/model_izhikevich.html"),
            "The Izhikevich model: two variables, many firing patterns — Adaptive Intelligence",
            "The two-variable Izhikevich neuron: equations, the four parameter sets that give regular spiking, bursting, chattering and fast spiking, and its cost.",
            "/api/og/section/ai-model-izhikevich?v=ai-1",
        ),
        "hodgkin-huxley" => (
            include_str!("html/model_hodgkin_huxley.html"),
            "Hodgkin–Huxley: conductance-based current balance, with numerics — Adaptive Intelligence",
            "The Hodgkin–Huxley equations, the gating variables, why the system is stiff-ish and what a time step costs, with the dt study computed on the page.",
            "/api/og/section/ai-model-hodgkin-huxley?v=ai-1",
        ),
        "multicompartment" => (
            include_str!("html/model_multicompartment.html"),
            "Multi-compartment models: the cable equation, discretised — Adaptive Intelligence",
            "The cable equation and its compartmental discretisation: what a tree of cylinders adds to a point neuron, the tridiagonal-like solve and its cost.",
            "/api/og/section/ai-model-multicompartment?v=ai-1",
        ),
        "rate" => (
            include_str!("html/model_rate.html"),
            "Rate models: populations as one equation — Adaptive Intelligence",
            "Rate and mean-field models: a population as a single differential equation, what that gives up, and where it agrees with spiking networks.",
            "/api/og/section/ai-model-rate?v=ai-1",
        ),
        _ => return None,
    };
    let path = format!("/adaptive-intelligence/models/{id}");
    let image = Image { url: card.into(), size: Some((1200, 630)), alt: None };
    let head = Head {
        title: title.into(),
        description: description.into(),
        path: path.clone(),
        image: Some(image),
        ..Head::default()
    };
    Some(page(&path, "paper", html)?.with_head(head))
}

pub const MODEL: Page = Page {
    path: "/adaptive-intelligence/models/:model",
    route: "/adaptive-intelligence/models/$model",
    draw: |address, _| model(address),
    ..BASE
};

fn simulation(address: &Address) -> Option<Drawn> {
    let id = address.param("simulation");
    let (html, title, description, card) = match id {
        "brunel-2000" => (
            include_str!("html/sim_brunel_2000.html"),
            "Brunel 2000: asynchronous irregular regimes in a spiking network — Adaptive Intelligence",
            "A run of the Brunel network family: model, parameters, the regimes it can sit in, how the Emulator checks which one it got, and a miniature raster computed on the page.",
            "/api/og/section/ai-sim-brunel-2000?v=ai-1",
        ),
        "potjans-diesmann" => (
            include_str!("html/sim_potjans_diesmann.html"),
            "The Potjans–Diesmann cortical microcircuit: 77,169 neurons, one column — Adaptive Intelligence",
            "Simulating the eight-population layered microcircuit: what the model fixes, what a run costs, and how a result is validated against published rates.",
            "/api/og/section/ai-sim-potjans-diesmann?v=ai-1",
        ),
        "c-elegans" => (
            include_str!("html/sim_c_elegans.html"),
            "A connectome-constrained network for C. elegans: 302 neurons as a graph — Adaptive Intelligence",
            "Turning the 302-neuron wiring diagram into a simulated network: what the graph fixes, what it leaves free, and why parameters are the hard part.",
            "/api/og/section/ai-sim-c-elegans?v=ai-1",
        ),
        "hh-dt-study" => (
            include_str!("html/sim_hh_dt_study.html"),
            "Hodgkin–Huxley numerics: a time-step study, Euler against RK4 — Adaptive Intelligence",
            "First-spike error against step size for forward Euler and fourth-order Runge–Kutta on the Hodgkin–Huxley model, computed live from the equations.",
            "/api/og/section/ai-sim-hh-dt-study?v=ai-1",
        ),
        "neuromorphic-port" => (
            include_str!("html/sim_neuromorphic_port.html"),
            "Porting a spiking network to neuromorphic hardware: accuracy against energy — Adaptive Intelligence",
            "What changes when a floating-point network is quantised onto a neuromorphic chip, which errors to measure, and how the trade is reported.",
            "/api/og/section/ai-sim-neuromorphic-port?v=ai-1",
        ),
        _ => return None,
    };
    let path = format!("/adaptive-intelligence/simulations/{id}");
    let image = Image { url: card.into(), size: Some((1200, 630)), alt: None };
    let head = Head {
        title: title.into(),
        description: description.into(),
        path: path.clone(),
        image: Some(image),
        ..Head::default()
    };
    Some(page(&path, "paper", html)?.with_head(head))
}

pub const SIMULATION: Page = Page {
    path: "/adaptive-intelligence/simulations/:simulation",
    route: "/adaptive-intelligence/simulations/$simulation",
    draw: |address, _| simulation(address),
    ..BASE
};
