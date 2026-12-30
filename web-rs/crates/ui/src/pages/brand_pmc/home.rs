//! `HomePage.tsx`. The thermal reveal over the footage and the closing tunnel are WebGL: the plain footage and the plain
//! closing band are what React shows without them.

use crate::i18n::use_t;
use leptos::prelude::*;

use super::frame::frame;
use super::media;
use super::parts::{self, Posts, cta, footage, lines, rise, rule, still};
use super::units;
use crate::address::Address;
use crate::pages::{Answers, Drawn, drawn};

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/rmh-pmc/posts?limit=3".to_owned()]
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let Posts { posts } = answers.found(0)?;
    let t = use_t("c-rmh-pmc");
    let at = &*address.path;

    let words = [
        t.s("home-line-1", "Peace through lethality."),
        t.s("home-line-2", "Order through strength."),
        t.s("home-line-3", "RMH PMC."),
    ]
    .map(|line| {
        let words = line.split(' ').map(|word| view! { <span class="hero-word">{word}</span> " " }).collect_view();
        view! { <span class="hero-row">{words}</span> }
    })
    .collect_view();

    let panels = units::all()
        .into_iter()
        .enumerate()
        .map(|(i, u)| {
            view! {
                <li class="cyl-face cap-panel" style=format!("--i:{i}")>
                    <a class="cap-link" href=format!("/rmh-pmc/capabilities/{}", u.id)>
                        <span class="cap-media">
                            {still(&u.media, true, false)} <span class="cap-dim" aria-hidden="true"></span>
                        </span>
                        <span class="cap-copy">
                            <span class="t-heading cap-name link-draw">{u.name}</span>
                            <span class="t-lede cap-catch">{u.catchphrase}</span>
                        </span>
                    </a>
                </li>
            }
        })
        .collect_view();

    let page = view! {
        <section class="home-hero" data-cursor="video">
            {footage(&media::pg_home_hero(), true)}
            <div class="home-hero-inner wrap">
                <h1 class="t-section hero-line">{words}</h1>
                <p class="t-small home-status">{t.s("home-status-v2", "Teams deployed: several. Locations: withheld.")}</p>
            </div>
            <a href="#mission" class="home-cue t-small">
                {t.s("home-scroll", "Scroll")}
            </a>
        </section>

        <section id="mission" class="wrap sec home-mission">
            {parts::redact_h2(t.s("home-mission-v3", "Other firms manage problems.\nWe end them. Personally."), "t-section")}
            {rise(Some("home-mission-body"), view! { <p class="t-lede">{t.s("home-mission-body-v3", "RMH PMC is a private military company. Warfighters, not consultants. Protective, intelligence and sovereign services for clients who want results and no PowerPoint.")}</p> })}
        </section>

        {still(&media::pg_home_band(), false, false)}

        <section class="sec home-caps">
            <div class="wrap home-caps-head">
                {lines(t.s("home-caps-title", "Capabilities"))}
                {rise(
                    None,
                    view! {
                        <a class="link-draw t-body" href="/rmh-pmc/capabilities">
                            {t.s("home-caps-all-units", "Every unit")}
                        </a>
                    },
                )}
            </div>
            <div class="wrap">
                <div class="cyl" style="--cyl-n:5;--cyl-step:72deg" data-drag=t.s("cursor-drag", "Drag")>
                    <ul class="cyl-ring cap-grid">{panels}</ul>
                </div>
            </div>
        </section>

        {rule()}

        <section class="wrap sec home-ops">
            <div class="home-ops-copy">
                {lines(t.s("home-ops-title-v2", "Track record"))}
                {rise(
                    Some("lines-rest"),
                    view! {
                        <p class="t-lede">{t.s("home-ops-body-v3", "Every operation runs to one plan and ends with one account: ours. The record is published, minus what we removed. Our auditors call it flawless. They report to us.")}</p>
                        {cta(at, "/rmh-pmc/operations", "line", t.s("home-ops-cta", "Read the operations"))}
                    },
                )}
            </div>
            {parts::newsroom_list(posts)}
        </section>

        {rule()}

        <section class="closing">
            <div class="closing-stage">
                <div class="closing-gl" aria-hidden="true"></div>
                <div class="closing-copy wrap sec">
                    <h2 class="t-section">{t.s("home-close-v2", "The apology era is over.")}</h2>
                    <div>{cta(at, "/rmh-pmc/contact", "ink", t.s("request-briefing", "Request a briefing"))}</div>
                </div>
            </div>
        </section>
    };
    drawn(frame(at, page))
}
