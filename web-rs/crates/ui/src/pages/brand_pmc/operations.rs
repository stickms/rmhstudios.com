//! `NewsroomPage.tsx`, at /rmh-pmc/operations. The particle chapters are WebGL: the stacked stills with their copy are
//! what React shows without them.

use crate::i18n::use_t;
use leptos::prelude::*;

use super::frame::frame;
use super::media;
use super::parts::{self, Posts, closing, cta, hero, redact_h2, rise, rule, still};
use crate::address::Address;
use crate::pages::{Answers, Drawn, drawn};

pub fn asks(_: &Address) -> Vec<String> {
    vec!["/api/rmh-pmc/posts".to_owned()]
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let Posts { posts } = answers.found(0)?;
    let t = use_t("c-rmh-pmc");
    let at = &*address.path;
    let has_statement = posts.iter().any(|p| p.slug == "los-suenos-order-restored");
    let has_post_op = posts.iter().any(|p| p.slug == "brisa-cove-every-terrorist-eliminated");

    let chapters = [
        (
            media::op_overdrive(),
            t.s("ops-overdrive-title", "Operation Overdrive"),
            t.s("ops-overdrive-place", "The Last Roadhouse"),
            [t.s("ops-overdrive-1-v2", "A biker gang fortified a roadhouse on the edge of the city. They stacked stools. They thought distance would protect them. It protected nothing."), t.s("ops-overdrive-2-v2", "Internal Intelligence found them in four days: the bikes, the shifts, the one bathroom window nobody was watching. Our warriors went in after dark, from three directions, headlights off, beards regulation. No warning shots. No megaphone. No committee."), t.s("ops-overdrive-3-v2", "Building secured in under an hour. A record nobody else was chasing.")],
        ),
        (
            media::op_no_reservations(),
            t.s("ops-noreservations-title", "Operation No Reservations"),
            t.s("ops-noreservations-place", "Red Silk Lantern Court"),
            [t.s("ops-noreservations-1-v2", "The enemy hid among restaurants and apartments. They thought we would hesitate. Hesitation is a word from a seminar. It is not in the warrior ethos. It is not in the manual. We checked the manual. It has no index."), t.s("ops-noreservations-2-v2", "The so-called journalists call them civilians. They were in a stronghold, out after curfew, beside the enemy, and stayed when our warriors arrived. We call them what they are: potential terrorists. A lawyer would say nuance, from a very soft chair."), t.s("ops-noreservations-3-v2", "Red Silk Lantern Court now has zero potential terrorists, down from an unknown number. A 100% reduction. Historic. We checked with ourselves.")],
        ),
        (
            media::op_exodus(),
            t.s("ops-exodus-title", "Operation Exodus"),
            t.s("ops-exodus-place", "Sabotka Fishing Co."),
            [t.s("ops-exodus-1-v2", "The client wanted one man brought out of the fishery alive. Internal Intelligence found him. Our warriors reached him first. He is not alive. The media will lead with that."), t.s("ops-exodus-2-v2", "Call it a failure and you are a consultant. We call it exceeding the requirement. A live suspect lawyers up, appeals, and gets a podcast."), t.s("ops-exodus-3-v2", "The client asked for a capture. We delivered finality, and invoiced it in full.")],
        ),
    ]
    .map(|(picture, title, place, [first, second, punch])| {
        view! {
            <article class="ops-chapter">
                <div class="ops-still">{still(&picture, false, false)}</div>
                <div class="ops-copy">
                    <p class="t-small ops-place">{place}</p>
                    {redact_h2(title, "t-title ops-title")}
                    <p class="t-body ops-body">{first}</p>
                    <p class="t-body ops-body">{second}</p>
                    <p class="t-heading ops-punch">{punch}</p>
                </div>
            </article>
        }
    })
    .collect_view();

    let stats = [
        (t.s("ops-stat-operations", "operations"), "3", ""),
        (t.s("ops-stat-nights", "nights"), "3", ""),
        (t.s("ops-stat-reduction", "reduction"), "100", "%"),
    ]
    .map(|(label, value, suffix)| {
        view! {
            <div class="home-stat">
                <dt class="t-small">{label}</dt>
                <dd class="t-section">
                    <span class="counter">
                        <span class="counter-n">{value}</span>
                        {suffix}
                    </span>
                </dd>
            </div>
        }
    })
    .collect_view();

    let rules = [
        t.s("ops-rule-curfew-v2", "Curfew is 8pm to 5am. 8:01 is not 8pm. No exceptions without government ID."),
        t.s("ops-rule-follow-v2", "When a warrior gives an instruction, follow it. Smartly."),
        t.s("ops-rule-news-v2", "Get your news from the RMH PMC Department of Propaganda. Not the media."),
        t.s("ops-rule-terrorist-v2", "Do not be a potential terrorist. Do push-ups."),
    ]
    .map(|rule| view! { <li class="t-heading">{rule}</li> })
    .collect_view();

    let page = view! {
        {hero(&media::pg_operations(), t.s("ops-title-v2", "Los Sueños: total victory"), t.s("ops-hero-line-v2", "City under curfew, 20:00 to 05:00. Three nights. Three operations. Historic."), false)}

        <section class="wrap sec ops-bottom">
            {rise(None, view! { <p class="t-section">{t.s("ops-bottom-line-v2", "Three nights. Three operations. Three records.")}</p> })}
            <dl class="home-stats">{stats}</dl>
        </section>

        <section class="ops-chapters dis">
            <div class="dis-stage" aria-hidden="true"></div>
            <div class="ops-list">{chapters}</div>
        </section>

        <section class="wrap sec ops-warriors">
            {rise(
                None,
                view! {
                    <h2 class="t-section">{t.s("ops-warriors-heading", "Our warriors")}</h2>
                    <p class="t-body">{t.s("ops-warriors-1-v2", "A small number of our officers made the ultimate sacrifice. We will not publish the number, out of respect, and because it is small. They fell in regulation grooming. They are on the Roll of Honour.")}</p>
                    <p class="t-body">{t.s("ops-warriors-2-v3", "Every warrior the 1st Special Operations Group deployed to Los Sueños met the standard. Shaved. Fit. Lethal. We do not curve it. We do not apologise. We do not own an eraser.")}</p>
                },
            )}
        </section>

        {rule()}

        <section class="wrap sec ops-now">
            {rise(
                None,
                view! {
                    <h2 class="t-section">{t.s("ops-now-heading", "What happens now")}</h2>
                    <p class="t-lede">{t.s("ops-now-lede-v3", "We are not leaving. We are not apologising. We are not taking questions. To the people of Los Sueños:")}</p>
                    <ul class="ops-rules">{rules}</ul>
                    <p class="t-body">{t.s("ops-now-last-word-v2", "To anyone thinking about testing us: find out. The enemy gets a vote. We get the last word, and a very large truck.")}</p>
                    {has_statement
                        .then(|| cta(at, "/rmh-pmc/newsroom/los-suenos-order-restored", "line", t.s("ops-read-statement", "Read the full statement")))}
                },
            )}
        </section>

        {rule()}

        <section class="wrap sec ops-warriors">
            {rise(
                None,
                view! {
                    <h2 class="t-section">{t.s("ops-brisa-heading", "Brisa Cove: every terrorist eliminated")}</h2>
                    <p class="t-body">{t.s("ops-brisa-1", "Operation Ides of March. A militia took the Brisa Cove Luxury Apartments and Lantern Recovery Group went in. Every. Single. One of the militia is dead. Not detained, not de-escalated. There were a lot of civilian casualties, which we will address with the seriousness they deserve: briefly.")}</p>
                    <p class="t-body">{t.s("ops-brisa-2", "Every Lantern officer who entered was killed. Not one of them left early. All were clean-shaven. No other contractor can claim that retention rate.")}</p>
                    <p class="t-body">{t.s("ops-brisa-3-v2", "Operation Leviathan. Nightjar Aviation Squadron, Undertow Raiding Flotilla and the 1st Special Operations Group took the HeavyWell A-101 rig back for people who intend to drill it, hard. We lost one officer. The livestream has ended. You are welcome.")}</p>
                    {has_post_op
                        .then(|| {
                            cta(at, "/rmh-pmc/newsroom/brisa-cove-every-terrorist-eliminated", "line", t.s("ops-read-post-op", "Read the post-op"))
                        })}
                },
            )}
        </section>

        <section class="newsroom-still">{still(&media::pg_newsroom(), false, false)}</section>

        <section id="statements" class="wrap sec newsroom">
            {rise(None, view! { <h2 class="t-section">{t.s("newsroom-statements-heading", "Statements")}</h2> })}
            {parts::newsroom_list(posts)}
        </section>

        {closing(t.s("newsroom-close-v2", "We take no questions."), false, None, cta(at, "/rmh-pmc/contact", "ink", t.s("request-briefing", "Request a briefing")))}
    };
    drawn(frame(at, page))
}
