//! The school's combined MD-PhD (DO-PhD) program (`MdPhdProgram.tsx`): its name, MSTP status and its timeline as a bar
//! of phases. A program that states no layout is drawn as the typical one, dashed and labelled so.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::dates::Day;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use super::fmt;
use super::rules::{self, Bar, Phase, Segment, Total};
use super::source_ref::SourceRef;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Program {
    exists: bool,
    name: Option<String>,
    source: String,
    source_url: String,
    checked_on: String,
}

#[derive(Clone, Debug, Deserialize)]
struct PhaseDto {
    phase: String,
    years: Option<f64>,
    label: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Timeline {
    pattern: Option<String>,
    total_years: Option<f64>,
    phases: Vec<PhaseDto>,
    evidence: String,
    source_url: String,
    checked_on: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mstp {
    listed: bool,
    grant: Option<String>,
    fiscal_year: Option<i32>,
    source_url: String,
    checked_on: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MdPhd {
    program: Program,
    timeline: Option<Timeline>,
    mstp: Option<Mstp>,
}

fn phase_name(phase: &str) -> &'static str {
    let t = use_t("medschools");
    match phase {
        "preclinical" => t.s("mdphd-phase-preclinical", "Preclinical"),
        "research" => t.s("mdphd-phase-research", "PhD research"),
        _ => t.s("mdphd-phase-clinical", "Clinical"),
    }
}

fn phase_in_sentence(phase: &str) -> &'static str {
    let t = use_t("medschools");
    match phase {
        "preclinical" => t.s("mdphd-phase-preclinical-lc", "preclinical"),
        "research" => t.s("mdphd-phase-research-lc", "PhD research"),
        _ => t.s("mdphd-phase-clinical-lc", "clinical"),
    }
}

fn page_source(checked_on: &str, href: String, quote: Option<String>) -> impl IntoView {
    let t = use_t("medschools");
    let date = fmt::day(checked_on, Day::Long);
    view! {
        <SourceRef
            name=t.s("mdphd-source-school-page", "The school’s program page")
            detail=Some(t.s("mdphd-checked", "Checked {{date}}").replace("{{date}}", &date))
            quote=quote
            href=href
            attribution=t
                .s("mdphd-attribution-page", "Source: the school’s own program page, checked {{date}}")
                .replace("{{date}}", &date)
        />
    }
}

pub fn program(data: &MdPhd, degree: &str) -> AnyView {
    let t = use_t("medschools");
    let short = if degree == "DO" { "DO-PhD" } else { "MD-PhD" };
    let program = &data.program;
    if !program.exists {
        return view! {
            <section class="medapp-section medapp-section--panel medapp-mdphd" aria-label=short>
                <dl class="medapp-defs medapp-defs--facts medapp-mdphd__rows">
                    <div class="medapp-mdphd__row">
                        <dt>{short}</dt>
                        <dd>
                            <span class="medapp-mdphd__value">{t.s("mdphd-none", "No combined program")}</span>
                            {page_source(&program.checked_on, program.source_url.clone(), None)}
                        </dd>
                    </div>
                </dl>
            </section>
        }
        .into_any();
    }

    let years = |n: f64| {
        if n == 1.0 {
            t.s("mdphd-one-year", "1 year").to_owned()
        } else {
            t.s("mdphd-years", "{{years}} years").replace("{{years}}", &fmt::number(n))
        }
    };
    let range = |from: f64, to: f64| {
        t.s("mdphd-years-range", "{{from}}–{{to}} years")
            .replace("{{from}}", &fmt::number(from))
            .replace("{{to}}", &fmt::number(to))
    };
    let length_of = |s: &Segment| match (s.years, s.range) {
        (Some(y), _) => years(y),
        (None, Some((from, to))) => range(from, to),
        _ => t.s("mdphd-length-not-stated", "Length not stated").to_owned(),
    };
    let spoken = |s: &Segment| {
        if s.years.is_none() && s.range.is_none() {
            t.s("mdphd-length-not-stated-lc", "length not stated").to_owned()
        } else {
            length_of(s)
        }
    };

    let timeline = data.timeline.as_ref();
    let phases: Vec<Phase> = timeline
        .map(|tl| tl.phases.iter().map(|p| Phase { phase: &p.phase, years: p.years, label: &p.label }).collect())
        .unwrap_or_default();
    let own = timeline.filter(|_| rules::drawable(&phases));
    let typical = own.is_none();
    let model = if typical { rules::bar_model(&rules::TYPICAL) } else { rules::bar_model(&phases) };
    // When no phase has a length, say so once under the bar instead of under every segment.
    let no_lengths = model.segments.iter().all(|s| s.years.is_none() && s.range.is_none());
    let total = timeline.and_then(|tl| rules::stated_total(tl.total_years, &tl.evidence)).map(|total| match total {
        Total::Years(n) => years(n),
        Total::Range(from, to) => range(from, to),
    });
    let sentence = model
        .segments
        .iter()
        .enumerate()
        .map(|(i, s)| {
            t.s("mdphd-step", "{{phase}} {{length}}")
                .replace("{{phase}}", if i == 0 { phase_name(s.phase) } else { phase_in_sentence(s.phase) })
                .replace("{{length}}", &spoken(s))
        })
        .collect::<Vec<_>>()
        .join(t.s("mdphd-then", ", then "));
    let bar_label = if typical {
        t.s("mdphd-typical-label", "Typical layout: {{steps}}").replace("{{steps}}", &sentence)
    } else {
        sentence
    };
    let lengths: Vec<String> =
        model.segments.iter().map(|s| if no_lengths { String::new() } else { length_of(s) }).collect();

    let heading =
        if degree == "DO" { t.s("mdphd-heading-do", "DO-PhD program") } else { t.s("mdphd-heading", "MD-PhD program") };
    let name_row = program.name.clone().filter(|n| program.source == "SCHOOL_PAGE" && !n.is_empty()).map(|name| {
        view! {
            <div class="medapp-mdphd__row">
                <dt>{t.s("mdphd-program", "Program")}</dt>
                <dd>
                    <span class="medapp-mdphd__value">{name}</span>
                    {page_source(&program.checked_on, program.source_url.clone(), None)}
                </dd>
            </div>
        }
    });
    let mstp_row = data.mstp.as_ref().map(|mstp| {
        let date = fmt::day(&mstp.checked_on, Day::Long);
        let mark = if mstp.listed {
            let grant = mstp.grant.clone().filter(|g| !g.is_empty());
            let year = mstp.fiscal_year.filter(|y| *y != 0);
            view! {
                <span class="medapp-mdphd__value medapp-mdphd__mark is-funded">
                    {icon(Icon::BadgeCheck, "size-4")}
                    <span>
                        {t.s("mdphd-mstp-funded", "Funded")}
                        {grant.map(|g| view! { <span class="medapp-meta">{format!(" · {g}")}</span> })}
                        {year
                            .map(|y| {
                                let fy = t.s("mdphd-fiscal-year", "FY {{year}}").replace("{{year}}", &y.to_string());
                                view! { <span class="medapp-meta">{format!(" · {fy}")}</span> }
                            })}
                    </span>
                </span>
            }
            .into_any()
        } else {
            view! {
                <span class="medapp-mdphd__value medapp-mdphd__mark">
                    {icon(Icon::CircleDashed, "size-4")}
                    <span>
                        {t.s("mdphd-mstp-not-listed", "Not listed as an NIH MSTP")}
                        <span class="medapp-meta medapp-mdphd__checked">
                            {t.s("mdphd-checked-lc", "checked {{date}}").replace("{{date}}", &date)}
                        </span>
                    </span>
                </span>
            }
            .into_any()
        };
        let detail = if mstp.listed {
            t.s("mdphd-reporter-detail", "NIGMS T32 Medical Scientist Training Program grant, checked {{date}}")
        } else {
            t.s("mdphd-reporter-none", "No active NIGMS T32 MSTP grant found for this school, checked {{date}}")
        }
        .replace("{{date}}", &date);
        view! {
            <div class="medapp-mdphd__row">
                <dt>{t.s("mdphd-mstp", "NIH MSTP (T32)")}</dt>
                <dd>
                    {mark}
                    <SourceRef
                        name=t.s("mdphd-source-reporter", "NIH RePORTER")
                        detail=Some(detail)
                        href=mstp.source_url.clone()
                        attribution=t
                            .s("mdphd-attribution-reporter", "Source: NIH RePORTER, checked {{date}}")
                            .replace("{{date}}", &date)
                    />
                </dd>
            </div>
        }
    });
    let length_row = typical.then_some(()).and(timeline).zip(total.clone()).map(|(tl, total)| {
        view! {
            <div class="medapp-mdphd__row">
                <dt>{t.s("mdphd-length", "Length")}</dt>
                <dd>
                    <span class="medapp-mdphd__value">{total}</span>
                    {page_source(
                        &tl.checked_on,
                        rules::fragment_url(&tl.source_url, &tl.evidence),
                        Some(tl.evidence.clone()),
                    )}
                </dd>
            </div>
        }
    });
    let head = match own {
        Some(own) => view! {
            <div class="medapp-mdphd__head">
                <span class="medapp-mdphd__summary">
                    {own
                        .pattern
                        .clone()
                        .filter(|p| !p.is_empty())
                        .map(|p| view! { <span class="medapp-mdphd__pattern">{p}</span> })}
                    {total
                        .as_ref()
                        .map(|total| {
                            view! {
                                <span class="medapp-meta">
                                    {t.s("mdphd-total", "{{length}} in all").replace("{{length}}", total)}
                                </span>
                            }
                        })}
                </span>
                {page_source(
                    &own.checked_on,
                    rules::fragment_url(&own.source_url, &own.evidence),
                    Some(own.evidence.clone()),
                )}
            </div>
        }
        .into_any(),
        None => view! {
            <div class="medapp-mdphd__head">
                <span class="medapp-mdphd__summary">
                    <span class="medapp-mdphd__pattern is-typical">{rules::TYPICAL_PATTERN}</span>
                    <span class="medapp-mdphd__typical medapp-meta">
                        {icon(Icon::Info, "size-4")}
                        {t.s("mdphd-typical", "Typical layout; the program does not publish its own")}
                    </span>
                </span>
            </div>
        }
        .into_any(),
    };
    let extras = (!model.extras.is_empty()).then(|| {
        view! {
            <ul class="medapp-mdphd__extras">
                {model
                    .extras
                    .iter()
                    .map(|x| {
                        let mut chars = x.chars();
                        let text: String = chars
                            .next()
                            .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect());
                        view! { <li>{icon(Icon::FlaskConical, "size-4")} <span>{text}</span></li> }
                    })
                    .collect_view()}
            </ul>
        }
    });
    let note = (own.is_some() && (no_lengths || !model.complete)).then(|| {
        let text = if no_lengths {
            t.s("mdphd-no-lengths", "The page gives the order of the phases, not their lengths.")
        } else {
            t.s("mdphd-partial", "Only what the page states; it does not give every phase.")
        };
        view! { <p class="medapp-meta medapp-mdphd__note">{text}</p> }
    });
    view! {
        <section class="medapp-section medapp-section--panel medapp-mdphd" aria-labelledby="school-mdphd-heading">
            <h2 id="school-mdphd-heading" class="medapp-h2">
                <span class="medapp-headicon">{icon(Icon::Microscope, "size-5")} {heading}</span>
            </h2>
            <dl class="medapp-defs medapp-defs--facts medapp-mdphd__rows">
                {name_row}
                {mstp_row}
                {length_row}
                <div class="medapp-mdphd__row is-timeline">
                    <dt>{t.s("mdphd-timeline", "Timeline")}</dt>
                    <dd>
                        <div class="medapp-mdphd__timeline">
                            {head}
                            {phase_bar(&model, typical, bar_label, &lengths)}
                            {extras}
                            {note}
                        </div>
                    </dd>
                </div>
            </dl>
        </section>
    }
    .into_any()
}

/// The bar and the names and lengths under it, one grid so each label sits under its own segment. It is one image for a
/// screen reader, named by the sentence.
fn phase_bar(model: &Bar, typical: bool, label: String, lengths: &[String]) -> impl IntoView {
    let shares = rules::shares(model);
    let columns = shares.iter().map(|s| format!("minmax(3.5rem, {s}fr)")).collect::<Vec<_>>().join(" ");
    let total: f64 = shares.iter().sum();
    // A segment under 15% cannot hold its name on one line: the phases are listed under the bar instead.
    let legend = total > 0.0 && shares.iter().any(|s| s / total < 0.15);
    let class = [Some("medapp-phasebar"), typical.then_some("is-typical"), legend.then_some("is-legend")]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    let years = |i: usize| {
        lengths
            .get(i)
            .filter(|l| !l.is_empty())
            .map(|l| view! { <span class="medapp-phasebar__years">{l.clone()}</span> })
    };
    view! {
        <div class="medapp-phasefig">
            <div
                role="img"
                aria-label=label
                class=class
                data-proportional=model.proportional.to_string()
                style=format!("grid-template-columns:{columns}")
            >
                {model
                    .segments
                    .iter()
                    .zip(&shares)
                    .map(|(s, share)| {
                        view! {
                            <span
                                class=format!("medapp-phasebar__seg medapp-phase--{}", s.phase)
                                data-share=share.to_string()
                            ></span>
                        }
                    })
                    .collect_view()}
                {model
                    .segments
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        view! {
                            <span class="medapp-phasebar__label">
                                <span class="medapp-phasebar__name">{phase_name(s.phase)}</span>
                                {years(i)}
                            </span>
                        }
                    })
                    .collect_view()}
            </div>
            <ul
                class=if legend { "medapp-phasebar__legend is-legend" } else { "medapp-phasebar__legend" }
                aria-hidden="true"
            >
                {model
                    .segments
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        let swatch = format!(
                            "medapp-phasebar__swatch medapp-phase--{}{}",
                            s.phase,
                            if typical { " is-typical" } else { "" },
                        );
                        view! {
                            <li>
                                <span class=swatch></span>
                                <span class="medapp-phasebar__name">{phase_name(s.phase)}</span>
                                {years(i)}
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        </div>
    }
}
