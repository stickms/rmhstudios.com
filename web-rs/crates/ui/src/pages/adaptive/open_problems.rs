//! /adaptive-intelligence/open-problems (`pages/OpenProblemsPage.tsx`, `open-problems.css`): the six problems and the
//! annotated bibliography. `browser/adaptive.rs` answers a numeral: its tile, and the works that bear on it first.

use leptos::prelude::*;

use super::data;
use super::frame::frame;
use super::kit::{Band, Hero, SectionHead, ai_page, chevron, cta};
use crate::address::Address;
use crate::i18n::{T, use_t};
use crate::link::Link;
use crate::pages::page::{Answers, Drawn, drawn};

/// The bento: six tiles in three rows, the wide one swapping sides each row.
const SPANS: [&str; 6] = ["7", "5", "5", "7", "7", "5"];

/// What each work is cited for (`useReferenceNotes`).
fn note(t: T, id: &str) -> &'static str {
    match id {
        "hodgkin-huxley-1952" => t.s("ref.hh", "The conductance-based equations behind the Hodgkin–Huxley model page and the step-size study."),
        "izhikevich-2003" => t.s("ref.izh", "The two-variable model and the parameter sets shown on its page."),
        "brunel-2000" => t.s("ref.brunel", "The balanced network, its regimes and its parameters."),
        "potjans-diesmann-2014" => t.s("ref.pd", "The layered microcircuit: 77,169 neurons, eight populations."),
        "markram-2015" => t.s("ref.markram", "A detailed reconstruction of neocortical microcircuitry, and an example of how many parameters were still estimated."),
        "white-1986" => t.s("ref.white", "The 302-neuron wiring diagram of the nematode."),
        "dorkenwald-2024" => t.s("ref.flywire", "The FlyWire wiring diagram of an adult fly brain."),
        "azevedo-2009" => t.s("ref.azevedo", "The count of about 86 billion neurons in the human brain."),
        "furber-2014" => t.s("ref.spinnaker", "The SpiNNaker neuromorphic machine."),
        "merolla-2014" => t.s("ref.truenorth", "The TrueNorth chip: one million spiking neurons."),
        "davies-2018" => t.s("ref.loihi", "The Loihi chip and its on-chip learning."),
        "stimberg-2019" => t.s("ref.brian", "Brian 2, a Python simulator whose equations are written as equations."),
        "gewaltig-2007" => t.s("ref.nest", "NEST, the simulator used for large spiking networks."),
        "sandberg-bostrom-2008" => t.s("ref.wbe", "The roadmap for whole brain emulation and the capabilities it would need."),
        _ => "",
    }
}

fn problems(t: T) -> [(&'static str, &'static str, &'static str); 6] {
    [
        (
            t.s("open.wiring.title", "Wiring is not a model"),
            t.s("open.wiring.body", "A connectome says which neurons connect, not how strongly, with which sign, on which timescale or with what plasticity. Two animals with identical wiring can differ in all of these, and simulation cannot recover them from the graph alone."),
            t.s("open.wiring.solved", "One animal’s wiring published with the sign and strength of each connection, and a model built from it that predicts a measurement it was not fitted to."),
        ),
        (
            t.s("open.param.title", "Parameters are underdetermined"),
            t.s("open.param.body", "Many different parameter sets give the same firing statistics. A fit to the data that exist does not identify the model, so predictions from it carry a spread that is rarely reported."),
            t.s("open.param.solved", "A fit that reports every parameter set consistent with the data, not one point, and predictions that carry that spread."),
        ),
        (
            t.s("open.scale.title", "The right level of detail is unknown"),
            t.s("open.scale.body", "Point neurons, compartments, ion channels, molecules: which differences change behaviour is itself the question. The roadmap literature lists the levels and does not settle which is enough."),
            t.s("open.scale.solved", "For one named behaviour, the coarsest level at which a simulation still gets it right, shown by a finer level that changes nothing more."),
        ),
        (
            t.s("open.valid.title", "No agreed test of equivalence"),
            t.s("open.valid.body", "For a small network “matches” can be defined by statistics. For a whole nervous system there is no agreed behavioural or physiological standard against which an emulation could be called faithful."),
            t.s("open.valid.solved", "A written standard, accepted by people who disagree, naming which measurements an emulation must reproduce and to what tolerance."),
        ),
        (
            t.s("open.cost.title", "Compute and memory at the top of the ladder"),
            t.s("open.cost.body", "Even the point-neuron count for a human brain is a large supercomputing problem, and it prices a model that is certainly too simple. Detailed models cost orders of magnitude more per neuron."),
            t.s("open.cost.solved", "A full-scale run at a stated level of detail, with its hours and energy published and its output checked against the smaller runs."),
        ),
        (
            t.s("open.wbe.title", "Whole-brain emulation of a human has not been achieved"),
            t.s("open.wbe.body", "No human wiring diagram exists, and nothing on this site approaches one. The largest complete wiring diagram of an adult brain that we cite is that of a fly, and a simulation of it still needs the strengths and dynamics it does not contain."),
            t.s("open.wbe.solved", "The wiring, strengths and dynamics of one human brain, published so that a stranger can rerun the emulation and check it."),
        ),
    ]
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let data = data(answers)?;
    let t = use_t("c-rmhtech");
    let tiles = problems(t)
        .into_iter()
        .zip(SPANS)
        .enumerate()
        .map(|(i, ((title, body, solved), span))| {
            let n = i + 1;
            let hits = data.refs.iter().filter(|r| r.problems.contains(&(n as u32))).count();
            view! {
                // What choosing it says: the tile's tag, the mark beside each work and the status line.
                <li
                    class="ai-tile op-problem"
                    data-span=span
                    data-rise=""
                    data-selected=t.s("open.selected-2", "Selected")
                    data-mark=t.with("open.bears", "Bears on problem {{p}}", &[("p", &n)])
                    data-status=t
                        .with(
                            "open.filter.status",
                            "Problem {{p}} selected: the {{n}} works that bear on it come first.",
                            &[("p", &n), ("n", &hits)],
                        )
                >
                    <div class="ai-tile-words">
                        <p class="ai-tile-eyebrow">
                            <button
                                type="button"
                                class="op-num"
                                aria-pressed="false"
                                aria-label=t
                                    .with(
                                        "open.pick",
                                        "Problem {{n}}: {{title}}. Show the works that bear on it.",
                                        &[("n", &n), ("title", &title)],
                                    )
                            >
                                <span aria-hidden="true">{format!("{n:02}")}</span>
                            </button>
                        </p>
                        <h3 class="ai-tile-title">{title}</h3>
                        <div class="ai-tile-body">
                            <p>{body}</p>
                        </div>
                        <div class="op-solved">
                            <p class="op-solved-label">{t.s("open.solved.label", "What would count as solved")}</p>
                            <p>{solved}</p>
                        </div>
                    </div>
                </li>
            }
        })
        .collect_view();
    let works = data
        .refs
        .iter()
        .map(|r| {
            let problems = r.problems.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
            view! {
                <li id=format!("ref-{}", r.id) data-ref=r.id.clone() data-problems=problems>
                    <span data-part="authors">{r.authors.clone()}</span>
                    {format!(" ({}). ", r.year)}
                    <a data-part="title" href=r.url.clone() rel="noopener noreferrer" target="_blank">
                        {r.title.clone()}
                    </a>
                    ". "
                    <span data-part="venue">{r.venue.clone()}</span>
                    "."
                    <span data-part="note">{note(t, &r.id)}</span>
                </li>
            }
        })
        .collect_view();
    let page = view! {
        <Band ground="paper" width="wide" class="op-open" labelled_by="ai-h1">
            <Hero
                align="start"
                title=t.s("open.hero.title", "Open problems")
                lede=t.s(
                    "open.hero.line",
                    "What is not known, what has not been done, and what we would want settled before believing a bigger simulation.",
                )
                actions=view! {
                    <a href="#problems-h" class="ai-btn">
                        {t.s("open.hero.read", "Read the six")}
                    </a>
                    <a href="#bib-h" class="ai-more">
                        {t.s("open.bib.title", "Annotated bibliography")}
                        {chevron()}
                    </a>
                }
                    .into_any()
                media=view! {
                    <figure class="op-plate">
                        <div class="op-plate-frame">
                            <img
                                src="/images/adaptive-intelligence/atkins-plate.webp"
                                alt=t.s(
                                    "open.plate.alt",
                                    "A cyanotype of a branching seaweed, white on Prussian blue, its fronds dividing again and again like a nerve cell’s dendrites.",
                                )
                                width="1000"
                                height="1382"
                                fetchpriority="high"
                                decoding="async"
                            />
                        </div>
                    </figure>
                }
                    .into_any()
            />
        </Band>
        <Band ground="screen" width="base" class="op-first-band">
            <p class="ai-fill op-first">
                {t.s("open.first", "Whole-brain emulation of a human has not been achieved.")}
            </p>
        </Band>
        <Band ground="paper" width="wide" class="op-problems" labelled_by="problems-h">
            <SectionHead
                id="problems-h"
                title=t.s("open.list.title", "Six things we do not know")
                lede=t.s("open.hint", "Choose a numeral to see the works that bear on that problem.")
            />
            <ol class="ai-tiles op-list">{tiles}</ol>
        </Band>
        <Band ground="sheet" width="base" class="op-bib" labelled_by="bib-h">
            <SectionHead
                id="bib-h"
                title=t.s("open.bib.title", "Annotated bibliography")
                lede=t.s(
                    "open.bib.lede-v2",
                    "Every paper the site cites, with what it is cited for. The authors are not affiliated with us.",
                )
            />
            <p class="op-status" role="status" data-all=t.s("open.filter.all", "Show every work in order")></p>
            <div>
                <ol class="op-refs">{works}</ol>
            </div>
        </Band>
        <Band ground="paper" width="base" class="op-close" labelled_by="op-close-h">
            {cta(
                "op-close-h",
                t.s("open.close.line", "Say what is unknown before saying what is possible."),
                None,
                view! {
                    <Link to="/adaptive-intelligence/ethics" class="ai-btn">
                        {t.s("open.close.ethics", "The ethics questions")}
                    </Link>
                    <Link to="/adaptive-intelligence/method" class="ai-btn ai-btn--ghost">
                        {t.s("open.close.method", "How we validate")}
                    </Link>
                },
            )}
        </Band>
    };
    drawn(frame(&data, "open-problems", ai_page("open", "op", page)))
}
