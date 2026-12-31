//! "Entering class" (`EnteringClass.tsx`): the newest class as the school's own class-profile page states it. Only what
//! the page states, exactly as written; each group's source is the book icon at the end of its row.

use leptos::prelude::*;
use serde::Deserialize;
use site_ui::dates::Day;
use site_ui::i18n::{T, use_t};
use site_ui::icons::{Icon, icon};

use super::source_ref::SourceRef;
use super::{fmt, rules};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stat {
    kind: String,
    program: String,
    value: String,
    qualifier: Option<String>,
    evidence: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Class {
    label: String,
    entering_year: Option<i32>,
    url: String,
    checked_on: String,
    #[serde(default)]
    stats: Vec<Stat>,
}

/// The tiles' order: MCAT, GPA, science GPA, then the counts. A kind not listed here is a definition row.
const TILE_ORDER: [&str; 17] = [
    "MCAT_MEDIAN",
    "MCAT_MEAN",
    "MCAT_RANGE",
    "MCAT_10_90",
    "MCAT_SCORE",
    "GPA_MEDIAN",
    "GPA_MEAN",
    "GPA_RANGE",
    "GPA_SCORE",
    "SGPA_MEDIAN",
    "SGPA_MEAN",
    "SGPA_SCORE",
    "APPLICANTS",
    "INTERVIEWED",
    "MATRICULANTS",
    "IN_STATE_PCT",
    "IN_STATE_COUNT",
];

/// The figure's name, per profile kind (also the list builder's figure labels).
pub fn kind_label(kind: &str) -> &'static str {
    let t = use_t("medschools");
    match kind {
        "MCAT_MEDIAN" => t.s("profile-mcat-median", "Median MCAT"),
        "MCAT_MEAN" => t.s("profile-mcat-mean", "Mean MCAT"),
        "MCAT_RANGE" => t.s("profile-mcat-range", "MCAT range"),
        "MCAT_10_90" => t.s("profile-mcat-10-90", "MCAT 10th–90th percentile"),
        "GPA_MEDIAN" => t.s("profile-gpa-median", "Median GPA"),
        "GPA_MEAN" => t.s("profile-gpa-mean", "Mean GPA"),
        "GPA_RANGE" => t.s("profile-gpa-range", "GPA range"),
        "SGPA_MEDIAN" => t.s("profile-sgpa-median", "Median science GPA"),
        "SGPA_MEAN" => t.s("profile-sgpa-mean", "Mean science GPA"),
        "MCAT_SCORE" => t.s("profile-mcat", "MCAT"),
        "GPA_SCORE" => t.s("profile-gpa", "GPA"),
        "SGPA_SCORE" => t.s("profile-sgpa", "Science GPA"),
        "APPLICANTS" => t.s("profile-applicants", "Applicants"),
        "INTERVIEWED" => t.s("profile-interviewed", "Interviewed"),
        "MATRICULANTS" => t.s("profile-class-size", "Class size"),
        _ => t.s("profile-in-state", "In state"),
    }
}

struct Page<'a> {
    school: &'a str,
    degree: &'a str,
    t: T,
}

impl Page<'_> {
    fn source_line(&self, class: &Class) -> String {
        self.t
            .s("profile-source", "Source: {{school}}’s class profile, checked {{date}}")
            .replace("{{school}}", self.school)
            .replace("{{date}}", &fmt::day(&class.checked_on, Day::Long))
    }

    /// The book icon for a group of figures.
    fn source(&self, class: &Class, stats: &[&Stat]) -> AnyView {
        let t = self.t;
        let mut quotes: Vec<&str> = Vec::new();
        for s in stats {
            if !quotes.contains(&s.evidence.as_str()) {
                quotes.push(&s.evidence);
            }
        }
        let href =
            if rules::is_pdf(&class.url) { class.url.clone() } else { rules::fragments_url(&class.url, &quotes) };
        let note = t.s("profile-as-published", "Figures as the school publishes them.");
        let detail =
            t.s("profile-checked", "Checked {{date}}").replace("{{date}}", &fmt::day(&class.checked_on, Day::Long));
        view! {
            <SourceRef
                name=t.s("profile-source-name", "{{school}} class profile").replace("{{school}}", self.school)
                detail=Some(detail)
                quote=(quotes.len() == 1).then(|| quotes[0].to_owned())
                note=Some(note.to_owned())
                href=href
                attribution=format!("{}. {note}", self.source_line(class))
            />
        }
        .into_any()
    }

    fn group(&self, class: &Class, stats: &[&Stat]) -> AnyView {
        let tiles = tiles(stats);
        let others: Vec<&Stat> = stats.iter().copied().filter(|s| !TILE_ORDER.contains(&s.kind.as_str())).collect();
        let tiles = (!tiles.is_empty()).then(|| {
            view! {
                <dl class="medapp-figs">
                    {tiles
                        .into_iter()
                        .map(|s| {
                            // In the MD-PhD group its heading already says what an "MD-PhD (MSTP)" qualifier would.
                            let qualifier = (!(s.program == "PHD" && rules::phd_only(s.qualifier.as_deref())))
                                .then(|| rules::qualifier_note(s.qualifier.as_deref()))
                                .flatten();
                            view! {
                                <div class="medapp-fig" data-kind=s.kind.clone()>
                                    <dt>{kind_label(&s.kind)}</dt>
                                    <dd class="medapp-fig__value">{s.value.clone()}</dd>
                                    {qualifier.map(|q| view! { <dd class="medapp-fig__note">{q}</dd> })}
                                </div>
                            }
                        })
                        .collect_view()}
                </dl>
            }
        });
        let others = (!others.is_empty()).then(|| {
            view! {
                <dl class="medapp-defs medapp-defs--facts medapp-profile__other">
                    {others
                        .into_iter()
                        .map(|s| {
                            view! {
                                <div>
                                    <dt>{first_upper(s.qualifier.as_deref().unwrap_or_default())}</dt>
                                    <dd>
                                        <span class="medapp-srcrow medapp-profile__othervalue">
                                            <span>{s.value.clone()}</span>
                                            {self.source(class, &[s])}
                                        </span>
                                    </dd>
                                </div>
                            }
                        })
                        .collect_view()}
                </dl>
            }
        });
        view! {
            {tiles}
            {others}
        }
        .into_any()
    }

    fn figures(&self, class: &Class) -> AnyView {
        let t = self.t;
        let line = match class.entering_year {
            None => t.s("profile-class-undated", "{{label}} · Year not stated").replace("{{label}}", &class.label),
            Some(year) => t.s("profile-class-entered", "Entered {{year}}").replace("{{year}}", &year.to_string()),
        };
        let reg: Vec<&Stat> = class.stats.iter().filter(|s| s.program == "REG").collect();
        let phd: Vec<&Stat> = class.stats.iter().filter(|s| s.program == "PHD").collect();
        let reg_tiles = tiles(&reg);
        let phd_block = (!phd.is_empty()).then(|| {
            let phd_tiles = tiles(&phd);
            let heading = if self.degree == "DO" {
                t.s("profile-phd-heading-do", "DO-PhD program")
            } else {
                t.s("profile-phd-heading", "MD-PhD program")
            };
            view! {
                <div class="medapp-profile__phd">
                    <div class="medapp-srcrow">
                        <h3 class="medapp-h3">{heading}</h3>
                        {(!phd_tiles.is_empty()).then(|| self.source(class, &phd_tiles))}
                    </div>
                    {self.group(class, &phd)}
                </div>
            }
        });
        view! {
            <div class="medapp-profile__class">
                <div class="medapp-srcrow">
                    <p class="medapp-profile__label">{line}</p>
                    {(!reg_tiles.is_empty()).then(|| self.source(class, &reg_tiles))}
                </div>
                {self.group(class, &reg)}
                {phd_block}
            </div>
        }
        .into_any()
    }
}

fn tiles<'a>(stats: &[&'a Stat]) -> Vec<&'a Stat> {
    let rank = |s: &Stat| TILE_ORDER.iter().position(|k| *k == s.kind);
    let mut tiles: Vec<&Stat> = stats.iter().copied().filter(|s| rank(s).is_some()).collect();
    tiles.sort_by_key(|s| rank(s));
    tiles
}

/// The page's words as a row label: only the first letter raised.
fn first_upper(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// Nothing for a school with no profile.
pub fn entering_class(classes: &[Class], school: &str, degree: &str) -> Option<AnyView> {
    let newest = classes.first()?;
    let page = Page { school, degree, t: use_t("medschools") };
    let t = page.t;
    let as_published = t.s("profile-as-published", "Figures as the school publishes them.");
    let previous = classes.get(1).map(|class| {
        view! {
            <details class="medapp-disclosure medapp-profile__prev">
                <summary>{t.s("profile-previous", "Previous class")}</summary>
                {page.figures(class)}
            </details>
        }
    });
    Some(
        view! {
            <section
                class="medapp-section medapp-section--panel medapp-profile"
                aria-labelledby="school-profile-heading"
            >
                <h2 id="school-profile-heading" class="medapp-h2">
                    <span class="medapp-headicon">
                        {icon(Icon::Users, "size-5")} {t.s("profile-heading", "Entering class")}
                    </span>
                </h2>
                {page.figures(newest)}
                {previous}
                <p class="medapp-source">{page.source_line(newest)} ". " {as_published}</p>
            </section>
        }
        .into_any(),
    )
}
