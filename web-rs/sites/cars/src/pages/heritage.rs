//! `/rmh-cars/heritage`: one road from the 1600s to now (`HeritagePage.tsx`).

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::parts::{cta, figure, model_path, plan, words};
use crate::data::{self, BODIES};

/// The lineage in date order, with the mark the rail shows and the road's width under it.
const LINEAGE: [(&str, &str, u32); 7] = [
    ("x", "1600s", 44),
    ("black", "1700s", 50),
    ("heli", "1783", 3),
    ("bike", "1817", 10),
    ("comfort", "1838", 26),
    ("green", "1897", 38),
    ("xl", "1910s", 58),
];

const ROUTE: &str = "M30 0C30 24 16 30 30 50S44 76 30 100";

fn segment(class: &'static str, paths: &'static [&'static str]) -> impl IntoView {
    view! {
        <svg class=class viewBox="0 0 60 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            {paths.iter().map(|class| view! { <path class=*class d=ROUTE></path> }).collect_view()}
        </svg>
    }
}

pub fn page() -> AnyView {
    let t = use_t("c-rmh-cars");
    let halls = [
        ("1600s", t.s("fx-hall-coach", "The coach house")),
        ("1783", t.s("fx-hall-early", "The workshop")),
        ("1897", t.s("fx-hall-motor", "The motor age")),
    ];
    let glosses = [
        (
            t.s("word-coach", "Coach"),
            t.s("word-coach-gloss", "From Kocs, a village in Hungary whose wheelwrights built a light, sprung carriage in the fifteenth century. The kocsi szekér, the cart of Kocs, gave the word to most of Europe."),
        ),
        (
            t.s("word-cab", "Cab"),
            t.s("word-cab-gloss", "Short for cabriolet, a light two-wheeled carriage with a folding hood, let out for hire in Paris and then in London."),
        ),
        (
            t.s("word-dashboard", "Dashboard"),
            t.s("word-dashboard-gloss", "A board across the front of a carriage that stopped the mud dashed up by the horses’ hooves. The name moved to the panel in front of the driver when the horses went."),
        ),
        (
            t.s("word-chauffeur", "Chauffeur"),
            t.s("word-chauffeur-gloss", "French for one who heats: the stoker who kept up steam in an early steam car. The job outlived the boiler."),
        ),
        (
            t.s("word-limousine", "Limousine"),
            t.s("word-limousine-gloss", "From the Limousin region of France, whose shepherds wore a hooded cloak. The covered compartment of the first limousines was thought to resemble it."),
        ),
    ];
    let stones = LINEAGE
        .iter()
        .filter_map(|&(slug, mark, road)| {
            let body = &BODIES[data::index_of(slug)?];
            let copy = words(slug);
            let hall = halls.iter().find(|(first, _)| *first == mark).map(|&(_, title)| title);
            // The first words in small capitals.
            let split = copy.ancestry.match_indices(' ').nth(2).map_or(copy.ancestry.len(), |(at, _)| at);
            let (first, rest) = copy.ancestry.split_at(split);
            let became = t.with("heritage-became", "Became {{name}}", &[("name", &body.name)]).into_owned();
            Some(view! {
                <li class="hr-stone" data-model=slug style=format!("--road:{road}px")>
                    {segment("hr-seg hr-seg-route", &["hr-route"])}
                    {segment("hr-seg hr-seg-drawn", &["hr-edge", "hr-bed", "hr-centre"])}
                    <span class="hr-marker" aria-hidden="true">{plan(body, "hr-parked")}</span>
                    <div class="hr-plate">
                        {hall.map(|title| view! { <p class="hr-hall">{title}</p> })}
                        <p class="hr-ghost" aria-hidden="true">{mark}</p>
                        <p class="hr-date">{mark}</p>
                        <h2 class="hr-name">{copy.ancestor}</h2>
                        <figure class="hr-fig">{figure(body.slug)}</figure>
                        <p class="hr-text">
                            <span class="hr-sc">{first}</span>
                            {rest}
                        </p>
                        <a class="hr-became" href=model_path(slug)>{became}</a>
                    </div>
                </li>
            })
        })
        .collect_view();

    view! {
        <div class="rmhc-pg hr-page" data-pg="heritage">
            <header class="hr-head rmhc-head">
                <h1 class="rmhc-head-title">{t.s("heritage-title", "From coach-house to kerb")}</h1>
                <p class="hr-line">
                    {t.s("heritage-line", "A mews was the row of stables and coach-houses behind a great house. Every body in ours is named for the carriage that did its job first.")}
                </p>
                <p class="hr-hint" aria-hidden="true">{t.s("heritage-road-span", "Seven milestones, 1600s to 1910s.")}</p>
            </header>
            <div class="hr-book rmhc-paper">
                <div class="hr-road-wrap">
                    <div class="hr-traveller" aria-hidden="true">{plan(&BODIES[0], "hr-traveller-car")}</div>
                    <ol class="hr-road" aria-label=t.s("heritage-chapters-label", "The lineage, in date order")>{stones}</ol>
                </div>
                <section class="hr-lexicon" aria-labelledby="hr-words-h">
                    <div class="hr-lex-head">
                        <h2 class="hr-lex-title" id="hr-words-h">{t.s("heritage-words-title", "Words the coach-house left behind")}</h2>
                    </div>
                    <dl class="hr-glosses">
                        {glosses.into_iter().map(|(word, gloss)| view! {
                            <div class="hr-gloss">
                                <dt>{word}</dt>
                                <dd>{gloss}</dd>
                            </div>
                        }).collect_view()}
                    </dl>
                </section>
            </div>
            <footer class="hr-close">
                <p class="hr-close-line">{t.s("heritage-closing", "The horses have gone. The coach still comes to the door.")}</p>
                <div class="hr-actions">
                    {cta("/rmh-cars/models", t.s("cta-showroom", "Tour the showroom"), false)}
                    {cta("/rmh-cars/ride", t.s("cta-ride", "Request a ride"), true)}
                </div>
            </footer>
        </div>
    }
    .into_any()
}
