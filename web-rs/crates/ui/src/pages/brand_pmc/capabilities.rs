//! `CapabilitiesPage.tsx` and `UmbrellaPage.tsx` with its `UnitCard`s.

use crate::i18n::use_t;
use leptos::prelude::*;

use super::frame::frame;
use super::media;
use super::parts::{closing, cta, hero, link, rise, rule, still};
use super::units::{self, Unit};
use crate::address::Address;
use crate::pages::{Answers, Drawn, Head, drawn};

pub fn overview(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("c-rmh-pmc");
    let at = &*address.path;
    let rosters = units::all()
        .into_iter()
        .map(|u| {
            let to = format!("/rmh-pmc/capabilities/{}", u.id);
            let rows = u
                .units
                .iter()
                .map(|c| {
                    view! {
                        <li>
                            <a class="roster-row" data-preview=c.media.poster href=format!("{to}#{}", c.id)>
                                <span class="t-heading roster-name">{c.name}</span>
                                <span class="t-body roster-line">{c.line}</span>
                            </a>
                        </li>
                    }
                })
                .collect_view();
            let head = view! {
                <h2 id=format!("roster-{}", u.id) class="t-section">
                    {link(at, to.clone(), "link-draw", u.name)}
                </h2>
                <p class="t-lede roster-catch">{u.catchphrase}</p>
                {u.owner.map(|owner| view! { <p class="t-small roster-owner">{owner}</p> })}
            };
            view! {
                <section class="wrap sec roster" aria-labelledby=format!("roster-{}", u.id)>
                    {rise(Some("roster-head"), head)}
                    <ul class="roster-list">{rows}</ul>
                </section>
            }
        })
        .collect_view();

    let page = view! {
        {hero(&media::pg_capabilities(), t.s("capabilities-title-v2", "Five umbrellas. Zero apologies."), t.s("capabilities-line-v2", "Everything we do sits under one of five names. Pick the one that matches your problem. Lethality comes with all of them."), false)}
        {rosters}
        {closing(t.s("capabilities-close-v2", "Name the problem. We bring the warriors."), false, None, cta(at, "/rmh-pmc/contact", "ink", t.s("request-briefing", "Request a briefing")))}
    };
    drawn(frame(at, page))
}

/// Both faces are plain content, the back under the front; `browser/brand_pmc/` stands the card up and turns it.
fn card(unit: &Unit) -> impl IntoView + use<> {
    let t = use_t("c-rmh-pmc");
    let label = t.with("unit-flip", "Dossier: {{name}}", &[("name", &unit.name)]).into_owned();
    view! {
        <li id=unit.id class="unit" data-flipped="false" data-flip-label=label>
            <article class="unit-card">
                <div class="unit-face unit-front">
                    {still(&unit.media, true, false)} <h3 class="t-subhead unit-name">{unit.name}</h3>
                </div>
                <div class="unit-face unit-back" style=format!("--unit-img:url(\"{}\")", unit.media.poster)>
                    <p class="t-subhead unit-line">{unit.line}</p>
                    <p class="t-body unit-body">{unit.body}</p>
                </div>
            </article>
        </li>
    }
}

/// The English of each umbrella's head (the route's `NAMES` and `SUMMARIES`).
fn said(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "special-operations" => (
            "Special Operations — RMH PMC",
            "Special Operations Command fields five units, each built for one kind of problem. Every operator is a warrior.",
        ),
        "intelligence" => (
            "Intelligence — RMH PMC",
            "The Department of Internal Intelligence reads movement, communications and property records, and hands over locations, without a committee or a memo.",
        ),
        "influence" => (
            "Influence — RMH PMC",
            "The Department of Propaganda runs information operations and civil affairs, and writes the account of events before the events.",
        ),
        "protective-services" => (
            "Protective Services — RMH PMC",
            "Protective Services keeps principals alive and moving, and sites standing. Quiet is the outcome.",
        ),
        "sovereign-solutions" => (
            "Sovereign Solutions — RMH PMC",
            "Sovereign Solutions offers one relationship to states rebuilding their security from the ground up. The era of asking permission is over.",
        ),
        _ => return None,
    })
}

pub fn umbrella(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("c-rmh-pmc");
    let at = &*address.path;
    let id = address.param("id");
    let (title, description) = said(id)?;
    let u = units::one(id)?;
    let cards = u.units.iter().map(card).collect_view();
    let others = units::IDS
        .into_iter()
        .filter(|other| *other != u.id)
        .map(|other| {
            let to = format!("/rmh-pmc/capabilities/{other}");
            view! { <li>{link(at, to, "t-heading link-draw", units::name(other))}</li> }
        })
        .collect_view();

    let intro = view! {
        {u.owner.map(|owner| view! { <p class="t-small">{owner}</p> })}
        <p class="t-heading umb-summary">{u.summary}</p>
    };
    let page = view! {
        {hero(&u.media, u.catchphrase, u.name, true)}
        <section class="wrap sec umb-intro">{rise(None, intro)}</section>
        <section class="wrap sec umb-units" aria-label=t.s("umbrella-units-heading", "Units")>
            <ul class="unit-grid">{cards}</ul>
        </section>
        {rule()}
        <nav class="wrap sec umb-others" aria-label=t.s("umbrella-others-label", "Other capabilities")>
            <h2 class="t-small">{t.s("umbrella-others-heading", "Other capabilities")}</h2>
            <ul class="umb-others-list">{others}</ul>
        </nav>
        {closing(t.s("capabilities-close-v2", "Name the problem. We bring the warriors."), false, None, cta(at, "/rmh-pmc/contact", "ink", t.s("request-briefing", "Request a briefing")))}
    };
    let head = Head {
        title: title.to_owned(),
        description: description.to_owned(),
        path: format!("/rmh-pmc/capabilities/{}", u.id),
        ..Head::default()
    };
    Some(drawn(frame(at, page))?.with_head(head))
}
