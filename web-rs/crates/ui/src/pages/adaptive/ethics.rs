//! /adaptive-intelligence/ethics (`pages/EthicsPage.tsx`, `ethics.css`): claims not made, the sentences made instead,
//! the open questions and further reading.

use leptos::prelude::*;

use super::frame::frame;
use super::kit::{Band, Hero, SectionHead, ai_page, cta};
use super::{Data, data};
use crate::address::Address;
use crate::i18n::use_t;
use crate::link::Link;
use crate::pages::page::{Answers, Drawn, drawn};

/// A list of references as cited, linked to the DOI or report (`Refs.tsx`), for the ids given, in that order.
fn references<'a>(data: &Data, ids: impl IntoIterator<Item = &'a str>, class: &'static str) -> AnyView {
    let items = ids
        .into_iter()
        .filter_map(|id| data.refs.iter().find(|r| r.id == id))
        .map(|r| {
            view! {
                <li id=format!("ref-{}", r.id) data-ref=r.id.clone()>
                    <span data-part="authors">{r.authors.clone()}</span>
                    {format!(" ({}). ", r.year)}
                    <a data-part="title" href=r.url.clone() rel="noopener noreferrer" target="_blank">
                        {r.title.clone()}
                    </a>
                    ". "
                    <span data-part="venue">{r.venue.clone()}</span>
                    "."
                </li>
            }
        })
        .collect_view();
    view! { <ol class=class>{items}</ol> }.into_any()
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let data = data(answers)?;
    let t = use_t("c-rmhtech");
    let not_claimed = t.s("ethics.not", "Not claimed:");
    let we_say = t.s("ethics.say", "We say:");
    let pairs = [
        (
            t.s("ethics.claim.1", "This is a copy of a worm."),
            t.s("ethics.rule.1", "We say “a model of” and “a simulation of”, never “a copy of”, for anything we run."),
        ),
        (
            t.s("ethics.claim.2", "It matches."),
            t.s("ethics.rule.2", "Every result states the model level, the scale, the parameters that were assumed and the statistics that were checked."),
        ),
        (
            t.s("ethics.claim.3", "We simulated a cortex."),
            t.s("ethics.rule.3", "A miniature is labelled as a miniature, and a point-neuron cost is labelled as a point-neuron cost."),
        ),
        (
            t.s("ethics.claim.4", "What a fly does, a person does."),
            t.s("ethics.rule.4", "We do not use a result about a worm or a fly to suggest something about a person."),
        ),
        (
            t.s("ethics.claim.5", "It is a tool for repairing brains."),
            t.s("ethics.rule.5", "We make no medical claims. This is software for studying models of nervous systems as mathematics and code, and it has no medical use."),
        ),
    ];
    let count = format!("{:02}", pairs.len());
    let lines = pairs
        .into_iter()
        .enumerate()
        .map(|(i, (claim, rule))| {
            view! {
                <li class="et-line">
                    <p class="et-count" aria-hidden="true">
                        <span>{format!("{:02}", i + 1)}</span>
                        <span class="et-count-of">{t.with("ethics.of", "of {{n}}", &[("n", &count)])}</span>
                    </p>
                    <div class="et-pair">
                        <p class="et-claim">
                            <span class="et-tag">{not_claimed}</span>
                            <s>
                                <span class="et-struck">{claim}</span>
                            </s>
                        </p>
                        <p class="et-rule">
                            <span class="et-tag">{we_say}</span>
                            {rule}
                        </p>
                    </div>
                </li>
            }
        })
        .collect_view();
    let questions = [
        (
            t.s("ethics.q.status.title", "If a simulation could have experience, what would we owe it?"),
            t.s("ethics.q.status.body", "No one knows whether any computation of this kind could have experiences, and the theories that bear on the question disagree. Nothing we simulate is a candidate, and we do not claim it is. The question matters because the answer could change how larger simulations should be treated, and it is cheaper to ask before the capability than after."),
        ),
        (
            t.s("ethics.q.evidence.title", "What would count as evidence either way?"),
            t.s("ethics.q.evidence.body", "A behavioural match is not obviously enough, and a mismatch is not obviously a proof of absence. Until there is an accepted test, the honest position is that we cannot tell, and that claims in either direction go beyond the evidence."),
        ),
        (
            t.s("ethics.q.copies.title", "Is running many copies, or pausing and resetting one, a moral act?"),
            t.s("ethics.q.copies.body", "Simulations are routinely copied, paused, rewound and deleted. If experience were ever in question, each of those would need an answer. For the models on this site they are routine software operations."),
        ),
        (
            t.s("ethics.q.data.title", "Whose data would a detailed emulation be built from?"),
            t.s("ethics.q.data.body", "Detailed models are built from measurements of a particular organism. Consent, ownership and the right to be left out would have to be settled for any individual’s data, long before such a model is run."),
        ),
    ];
    let tiles = questions
        .into_iter()
        .enumerate()
        .map(|(i, (title, body))| {
            view! {
                <li class="ai-tile et-qitem" data-span="6" data-rise="">
                    <div class="ai-tile-words">
                        <p class="ai-tile-eyebrow">
                            <span class="et-q-n">{format!("{:02}", i + 1)}</span>
                        </p>
                        <h3 class="ai-tile-title">{title}</h3>
                        <div class="ai-tile-body">
                            <p>{body}</p>
                        </div>
                    </div>
                </li>
            }
        })
        .collect_view();
    let refs = references(&data, ["sandberg-bostrom-2008"], "et-refs");
    let page = view! {
        <Band ground="paper" width="wide" class="et-open" labelled_by="ai-h1">
            <Hero
                title=t.s("ethics.hero.title-2", "Five claims we do not make.")
                turn=t.s("ethics.hero.turn", "And what we say instead.")
                lede=t.s(
                    "ethics.hero.line",
                    "How we keep our claims honest, and the questions about simulated minds that are open and that we do not pretend to have answered.",
                )
            />
        </Band>
        <Band ground="screen" width="wide" class="et-rules" labelled_by="et-rules-h">
            <SectionHead id="et-rules-h" align="center" title=t.s("ethics.rules.title", "Claims discipline") />
            <ol class="et-stack">{lines}</ol>
        </Band>
        <Band ground="sheet" width="wide" class="et-q" labelled_by="q-h">
            <SectionHead
                id="q-h"
                title=t.s("ethics.q.title", "Open questions about simulated minds")
                lede=t.s(
                    "ethics.q.lede",
                    "We list these as questions because they are. The roadmap literature raises them for whole brain emulation, which has not been achieved.",
                )
            />
            <ol class="ai-tiles et-qlist">{tiles}</ol>
            <div class="et-read">
                <SectionHead id="eth-refs-h" level=3 title=t.s("ethics.refs.title", "Further reading") />
                <div data-rise="">{refs}</div>
            </div>
        </Band>
        <Band ground="screen" width="base" class="et-close" labelled_by="et-close-h">
            {cta(
                "et-close-h",
                t.s("ethics.close.line", "The responsible claim is usually the smaller one."),
                None,
                view! {
                    <Link to="/adaptive-intelligence/open-problems" class="ai-btn">
                        {t.s("ethics.close.open", "Open problems")}
                    </Link>
                    <Link to="/adaptive-intelligence/contact" class="ai-btn ai-btn--ghost">
                        {t.s("ethics.close.contact", "Write to us")}
                    </Link>
                },
            )}
        </Band>
    };
    drawn(frame(&data, "ethics", ai_page("ethics", "et", page)))
}
