//! /credits: every third-party work the site ships, by kind (`components/credits/CreditsPage.tsx`). The rows come from
//! `credits.gen.ts` through the build; `browser/credits.rs` searches and filters them.

use std::collections::HashMap;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::calc::chips::{CHIP_OFF, CHIP_ON};
use crate::i18n::{Locale, T, use_t};
use crate::icons::{Icon, icon};
use crate::layout::PageLayout;

const REPO: &str = "https://github.com/stickms/rmhstudios.com/blob/main/";

#[derive(Deserialize)]
struct Data {
    kinds: Vec<Kind>,
    records: Vec<String>,
    /// The total and each kind's, as each language writes them.
    numbers: HashMap<String, Vec<String>>,
}

#[derive(Deserialize)]
struct Kind {
    kind: String,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    n: String,
    a: String,
    l: String,
    lu: Option<String>,
    u: Option<String>,
}

fn kind_label(t: T, kind: &str) -> &'static str {
    match kind {
        "pictures" => t.s("credits-kind-pictures", "Pictures"),
        "fonts" => t.s("credits-kind-fonts", "Fonts"),
        "models" => t.s("credits-kind-models", "3D models"),
        "sounds" => t.s("credits-kind-sounds", "Sounds"),
        "code" => t.s("credits-kind-code", "Code"),
        _ => t.s("credits-kind-data", "Data and maps"),
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let Data { kinds, records, numbers } = answers.found(0)?;
    let t = use_t("pages");
    let written = numbers.get(Locale::current().code).or_else(|| numbers.get("en"))?;
    let total: usize = kinds.iter().map(|group| group.rows.len()).sum();
    let count = t.count("credits-count", "{{n}} work", "{{n}} works", total).replace("{{n}}", written.first()?);

    let chip = |label: &'static str, count: usize, on: bool| {
        view! {
            <button type="button" aria-pressed=on.to_string() class=if on { CHIP_ON } else { CHIP_OFF }>
                {label}
                <span class="font-normal text-site-text-muted tabular-nums">{count}</span>
            </button>
        }
    };
    let chips = kinds.iter().map(|group| chip(kind_label(t, &group.kind), group.rows.len(), false)).collect_view();
    let all = chip(t.s("credits-kind-all", "All"), total, true);
    let groups = kinds
        .into_iter()
        .enumerate()
        .map(|(at, group)| {
            let id = ["credits-", &group.kind].concat();
            let labelled = id.clone();
            view! {
                <section class="credits__group" aria-labelledby=labelled>
                    <h2 id=id class="credits__group-title">
                        <span>{kind_label(t, &group.kind)}</span>
                        <span class="credits__group-count">{written.get(at + 1).cloned()}</span>
                    </h2>
                    <ul class="credits__list">{group.rows.into_iter().map(|row| item(t, row)).collect_view()}</ul>
                </section>
            }
        })
        .collect_view();
    let records = records
        .into_iter()
        .map(|record| {
            let url = [REPO, &record].concat();
            view! {
                <li>
                    <a href=url class="credits__record" rel="noopener" target="_blank">
                        <bdi>{record}</bdi>
                    </a>
                </li>
            }
        })
        .collect_view();
    drawn(view! {
        <PageLayout title=t.s("credits-title", "Credits")>
            <div class="credits" data-slot="credits">
                <div class="credits__controls">
                    <div class="relative min-w-0 credits__search" data-slot="search-field">
                        {icon(
                            Icon::Search,
                            "pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted",
                        )}
                        <input
                            type="search"
                            value=""
                            class="h-10 w-full rounded-site border border-site-border bg-site-surface py-2 ps-10 pe-11 text-base sm:text-sm text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted credits__search-input"
                            aria-label=t.s("credits-search-label", "Search credits")
                            aria-describedby="credits-count"
                            placeholder=t.s("credits-search-hint", "Work, author or licence")
                        />
                    </div>
                    <p id="credits-count" class="credits__count" aria-live="polite">
                        <bdi>{count}</bdi>
                    </p>
                </div>
                <div
                    role="group"
                    aria-label=t.s("credits-kind-filter", "Kind of work")
                    data-slot="filter-chips"
                    class="relative flex min-w-0 gap-1 overflow-x-auto overscroll-x-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden credits__kinds"
                >
                    <span aria-hidden="true" data-tab-indicator="">
                        <span data-tab-indicator-slice="start"></span>
                        <span data-tab-indicator-slice="mid"></span>
                        <span data-tab-indicator-slice="end"></span>
                    </span>
                    {all}
                    {chips}
                </div>
                {groups}
                <section class="credits__records" aria-labelledby="credits-records">
                    <h2 id="credits-records" class="credits__group-title">
                        {t.s("credits-records-title", "The records")}
                    </h2>
                    <p class="credits__note">
                        {t
                            .s(
                                "credits-records-body",
                                "Each row comes from a record kept beside the files, with the date it was taken and what was changed. Some records are written as prose and are only here in full.",
                            )}
                    </p>
                    <ul class="credits__record-list">{records}</ul>
                </section>
            </div>
        </PageLayout>
    })
}

fn item(t: T, row: Row) -> impl IntoView {
    let source = row.u.filter(|url| !url.is_empty()).map(|url| {
        let label = t.with("credits-source-label", "Source of {{name}}", &[("name", &row.n)]).into_owned();
        view! {
            <a href=url class="credits__link" rel="noopener" target="_blank" aria-label=label>
                {t.s("credits-source", "Source")}
                {icon(Icon::ArrowUpRight, "credits__arrow")}
            </a>
        }
    });
    let licence = match row.lu {
        Some(url) => view! {
            <a href=url class="credits__link" rel="noopener license" target="_blank">
                <bdi>{row.l}</bdi>
            </a>
        }
        .into_any(),
        None => view! {
            <span class="credits__licence">
                <bdi>{row.l}</bdi>
            </span>
        }
        .into_any(),
    };
    view! {
        <li class="credits__row rule-row">
            <p class="credits__name" dir="auto">
                {row.n}
            </p>
            <div class="credits__meta">
                {(!row.a.is_empty())
                    .then(|| {
                        view! {
                            <span class="credits__author" dir="auto">
                                {row.a}
                            </span>
                        }
                    })} <span class="credits__links">{licence}{source}</span>
            </div>
        </li>
    }
}
