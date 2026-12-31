//! /adaptive-intelligence/credits (`pages/CreditsPage.tsx`, `credits.css`): every picture of the site with where it
//! appears, who made it and its licence, then the two plates and the type.

use leptos::prelude::*;

use super::frame::{BAND_PHOTOS, frame, name};
use super::kit::{Band, Hero, SectionHead, ai_page};
use super::{Data, data};
use crate::address::Address;
use crate::i18n::{Locale, T, use_t};
use crate::pages::page::{Answers, Drawn, drawn};

/// Creative Commons deeds by the licence name the credit line prints.
fn deed(licence: &str) -> Option<&'static str> {
    Some(match licence {
        "CC BY 2.0" => "https://creativecommons.org/licenses/by/2.0/",
        "CC BY-SA 2.0" => "https://creativecommons.org/licenses/by-sa/2.0/",
        "CC BY-SA 3.0" => "https://creativecommons.org/licenses/by-sa/3.0/",
        _ => return None,
    })
}

const OFL: &str = "https://openfontlicense.org/";

fn licence_text(t: T, raw: &str) -> String {
    let licence = raw.trim();
    if licence.eq_ignore_ascii_case("public domain") {
        t.s("credits.licence.pd", "Public domain").to_owned()
    } else if licence.eq_ignore_ascii_case("used with permission") {
        t.s("credits.licence.permission", "Used with permission").to_owned()
    } else {
        licence.to_owned()
    }
}

/// The names as the language lists them, each isolated so that a right-to-left conjunction never runs into a
/// left-to-right page name.
fn list(data: &Data, names: &[&str]) -> String {
    let isolated = |name: &str| format!("\u{2068}{name}\u{2069}");
    let pattern = data
        .lists
        .get(Locale::current().code)
        .and_then(|patterns| patterns.get(names.len().checked_sub(1)?));
    match pattern {
        Some(pattern) => names
            .iter()
            .enumerate()
            .fold(pattern.clone(), |out, (i, name)| out.replace(&format!("{{{i}}}"), &isolated(name))),
        None => names.iter().map(|name| isolated(name)).collect::<Vec<_>>().join(", "),
    }
}

fn shown(t: T, pages: &str) -> String {
    t.with("credits.shown", "Shown on {{pages}}", &[("pages", &pages)]).into_owned()
}

fn where_shown(data: &Data, t: T, id: &str) -> String {
    let mut out = Vec::new();
    if id == "memorial" {
        out.push(t.s("credits.where.memorial", "the overview’s opening"));
    }
    if data.hall.iter().any(|one| one == id) {
        out.push(t.s("credits.where.hall", "the overview’s last section"));
    }
    for (page, photo) in BAND_PHOTOS {
        if photo != id {
            continue;
        }
        // The datasheet and the listing are templates: their band is at the foot of every model and every study.
        out.push(match page {
            "model" => t.s("credits.where.model", "every model’s page"),
            "simulation" => t.s("credits.where.simulation", "every study’s page"),
            page => name(t, page),
        });
    }
    shown(t, &list(data, &out))
}

struct Credit {
    img: (String, Option<String>, u32, u32),
    year: u32,
    author: String,
    licence: String,
    deed: Option<&'static str>,
    source: String,
    at: String,
}

fn print(credit: Credit, source_label: &'static str) -> impl IntoView {
    let (src, srcset, width, height) = credit.img;
    let licence = match credit.deed {
        Some(deed) => view! { <a href=deed rel="license noreferrer" class="cd-link">{credit.licence}</a> }.into_any(),
        None => credit.licence.into_any(),
    };
    view! {
        <li class="cd-item" data-rise="">
            <figure class="cd-fig">
                <div class="cd-thumb">
                    <img
                        src=src
                        srcset=srcset
                        width=width
                        height=height
                        sizes="(min-width: 1100px) 240px, (min-width: 700px) 30vw, 44vw"
                        alt=""
                        loading="lazy"
                        decoding="async"
                    />
                </div>
                <figcaption class="cd-cap">
                    <span class="cd-year">{credit.year}</span>
                    <span class="cd-author">{credit.author}</span>
                    <span class="cd-licence">{licence}</span>
                    <span class="cd-where" dir="auto">
                        {credit.at}
                    </span>
                    <a href=credit.source rel="noreferrer" class="cd-link cd-source">
                        {source_label}
                    </a>
                </figcaption>
            </figure>
        </li>
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let data = data(answers)?;
    let t = use_t("c-rmhtech");
    // The memorial first, then by the year each was taken.
    let mut ordered: Vec<_> = data.photos.iter().collect();
    ordered.sort_by(|a, b| {
        (a.id != "memorial", a.year, &a.id).cmp(&(b.id != "memorial", b.year, &b.id))
    });
    let source = t.s("credits.source", "Original");
    let photos = ordered
        .into_iter()
        .map(|p| {
            let (author, licence) = p.credit.rsplit_once(", ").unwrap_or((p.credit.as_str(), ""));
            let credit = Credit {
                img: (p.src.clone(), p.srcset.clone(), p.width, p.height),
                year: p.year,
                author: author.to_owned(),
                licence: licence_text(t, licence),
                deed: deed(licence),
                source: p.source.clone(),
                at: where_shown(&data, t, &p.id),
            };
            print(credit, source)
        })
        .collect_view();
    let plate = |file: &str, width, height, year, author: &str, from: &str, at: &str| {
        let credit = Credit {
            img: (format!("/images/adaptive-intelligence/{file}"), None, width, height),
            year,
            author: author.to_owned(),
            licence: licence_text(t, "public domain"),
            deed: None,
            source: from.to_owned(),
            at: shown(t, at),
        };
        print(credit, source)
    };
    let plates = view! {
        {plate(
            "cajal-purkinje.webp",
            437,
            694,
            1899,
            "Santiago Ramón y Cajal, Instituto Cajal, Madrid",
            "https://commons.wikimedia.org/wiki/File:PurkinjeCell.jpg",
            t.s("credits.where.overview", "the overview"),
        )}
        {plate(
            "atkins-plate.webp",
            1000,
            1382,
            1853,
            "Anna Atkins, Photographs of British Algae",
            "https://commons.wikimedia.org/wiki/File:Anna_Atkins_Cystoseira_granulata.jpg",
            name(t, "open-problems"),
        )}
    };
    let face = |face: &'static str, by: &'static str| {
        view! {
            <div class="cd-type-row">
                <dt>{face}</dt>
                <dd>
                    {by} " · "
                    <a href=OFL rel="license noreferrer" class="cd-link">
                        "SIL Open Font License 1.1"
                    </a>
                </dd>
            </div>
        }
    };
    let page = view! {
        <Band ground="paper" width="wide" class="cd-open" labelled_by="ai-h1">
            <Hero
                title=t.s("credits.title", "Every picture,")
                turn=t.s("credits.turn", "and who made it.")
                lede=t.s(
                    "credits.lede",
                    "The photographs and plates on this site, with where each appears, who made it, and the licence it is shared under.",
                )
            />
        </Band>
        <Band ground="paper" width="wide" labelled_by="cd-photos-h" tight=true>
            <SectionHead
                id="cd-photos-h"
                title=t.s("credits.photos.title", "Photographs of Steve Jobs.")
                lede=t.s(
                    "credits.photos.lede",
                    "Used with the consent of his estate. Four are shared under CC BY-SA, and our black and white copies of those four are shared under the same licence.",
                )
            />
            <ul class="cd-grid" aria-labelledby="cd-photos-h">
                {photos}
            </ul>
        </Band>
        <Band ground="paper" width="wide" labelled_by="cd-plates-h" tight=true>
            <SectionHead
                id="cd-plates-h"
                title=t.s("credits.plates.title", "Plates.")
                lede=t.s("credits.plates.lede", "Two nineteenth century prints, both in the public domain.")
            />
            <ul class="cd-grid" aria-labelledby="cd-plates-h">
                {plates}
            </ul>
        </Band>
        <Band ground="paper" width="wide" labelled_by="cd-type-h" tight=true>
            <SectionHead id="cd-type-h" title=t.s("credits.type.title", "Type.") />
            <dl class="cd-type" data-rise="">
                {face("Inter", "Rasmus Andersson")}
                {face("DM Mono", "Colophon Foundry")}
            </dl>
            <p class="cd-note" data-rise="">
                {t.s("credits.data-note", "Data sets and published models are cited on the pages that use them.")}
            </p>
        </Band>
    };
    drawn(frame(&data, "credits", ai_page("credits", "", page)))
}
