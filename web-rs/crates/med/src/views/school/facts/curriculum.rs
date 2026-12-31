//! Curriculum (`Curriculum.tsx`): grading, shelf exams, MSPE, attendance, AOA and home hospitals as Admit.org lists
//! them, with one source line and the word to confirm with the school.

use leptos::prelude::*;
use site_ui::dates::Day;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use super::source_ref::SourceRef;
use super::{Fact, fmt};

fn value(fact: &Fact) -> Option<AnyView> {
    let t = use_t("medschools");
    let code = fact.value.as_deref().unwrap_or_default();
    let printed = fact.printed.clone();
    let words = |text: &str| Some(text.to_owned().into_any());
    match fact.kind.as_str() {
        "CURRICULUM_PRECLINICAL_GRADING" | "CURRICULUM_CLERKSHIP_GRADING" => {
            let gloss = match code {
                "PASS_FAIL" | "P_F" => Some(t.s("curriculum-pass-fail", "Pass / fail")),
                "TIERED" => Some(t.s("curriculum-tiered", "Tiered grades")),
                "H_P_F" => Some(t.s("curriculum-h-p-f", "Honors, pass, fail")),
                "H_HP_P_F" => Some(t.s("curriculum-h-hp-p-f", "Honors, high pass, pass, fail")),
                _ => None,
            };
            match gloss {
                Some(gloss) => Some(
                    view! {
                        {gloss}
                        {printed.map(|p| view! { <span class="medapp-meta">" · " {p}</span> })}
                    }
                    .into_any(),
                ),
                None => printed.filter(|p| !p.is_empty()).map(IntoAny::into_any),
            }
        }
        "CURRICULUM_PRECLINICAL_LENGTH" => match fact.num {
            None => printed.filter(|p| !p.is_empty()).map(IntoAny::into_any),
            Some(1.0) => words(t.s("curriculum-one-year", "1 year")),
            Some(n) => words(&t.s("curriculum-years", "{{years}} years").replace("{{years}}", &fmt::number(n))),
        },
        "CURRICULUM_SHELF_EXAMS" => match code {
            "NBME" => words(t.s("curriculum-shelf-nbme", "NBME shelf exams")),
            "IN_HOUSE" => words(t.s("curriculum-shelf-in-house", "In-house exams")),
            "BOTH" => words(t.s("curriculum-shelf-both", "NBME and in-house exams")),
            _ => printed.filter(|p| !p.is_empty()).map(IntoAny::into_any),
        },
        "CURRICULUM_MSPE" | "AOA_CHAPTER" => match code {
            "YES" => words(t.s("curriculum-yes", "Yes")),
            "NO" => words(t.s("curriculum-no", "No")),
            _ => None,
        },
        "CURRICULUM_LECTURE_ATTENDANCE" => match code {
            "YES" => words(t.s("curriculum-attendance-required", "Required")),
            "NO" => words(t.s("curriculum-attendance-not-required", "Not required")),
            _ => None,
        },
        "HOME_HOSPITALS" => {
            let text = printed.filter(|p| !p.is_empty())?;
            let items: Vec<String> = text.split("; ").filter(|x| !x.is_empty()).map(str::to_owned).collect();
            if items.len() < 2 {
                return words(&text);
            }
            Some(
                view! {
                    <ul class="medapp-plain-list">
                        {items.into_iter().map(|h| view! { <li>{h}</li> }).collect_view()}
                    </ul>
                }
                .into_any(),
            )
        }
        _ => None,
    }
}

pub fn curriculum(facts: &[Fact], admit: Option<String>) -> AnyView {
    let t = use_t("medschools");
    let rows = [
        ("CURRICULUM_PRECLINICAL_GRADING", t.s("curriculum-preclinical-grading", "Preclinical grading")),
        ("CURRICULUM_PRECLINICAL_LENGTH", t.s("curriculum-preclinical-length", "Preclinical length")),
        ("CURRICULUM_CLERKSHIP_GRADING", t.s("curriculum-clerkship-grading", "Clerkship grading")),
        ("CURRICULUM_SHELF_EXAMS", t.s("curriculum-shelf-exams", "Shelf exams")),
        ("CURRICULUM_MSPE", t.s("curriculum-mspe", "MSPE")),
        ("CURRICULUM_LECTURE_ATTENDANCE", t.s("curriculum-lecture-attendance", "Lecture attendance")),
        ("AOA_CHAPTER", t.s("curriculum-aoa", "AOA chapter")),
        ("HOME_HOSPITALS", t.s("curriculum-home-hospitals", "Home hospitals")),
    ];
    let shown: Vec<(&str, &Fact, AnyView)> = rows
        .into_iter()
        .filter_map(|(kind, label)| {
            let fact = facts.iter().rev().find(|f| f.kind == kind)?;
            Some((label, fact, value(fact)?))
        })
        .collect();
    let Some((_, first, _)) = shown.first() else {
        return view! {
            <crate::ui::MedEmpty
                title=t.s("curriculum-empty", "No curriculum details for this school yet.")
                description=t.s("curriculum-empty-body", "Admit.org does not list a curriculum for every school.")
            />
        }
        .into_any();
    };
    // The newest day any row was read: the weekly refresh moves them together.
    let checked = shown.iter().map(|(_, f, _)| f.checked_on.as_str()).max().unwrap_or_default();
    let checked = fmt::day(checked, Day::Long);
    let source_line = t
        .s("curriculum-source", "Source: {{source}}, checked {{date}}")
        .replace("{{source}}", &first.source_label)
        .replace("{{date}}", &checked);
    let confirm = t.s("curriculum-confirm", "Compiled by Admit.org; confirm with the school.");
    let name = first.source_label.clone();
    let href = admit.unwrap_or_else(|| first.source_url.clone());
    view! {
        <section class="medapp-section medapp-section--panel" aria-labelledby="school-curriculum-heading">
            <div class="medapp-srcrow">
                <h2 id="school-curriculum-heading" class="medapp-h2">
                    <span class="medapp-headicon">
                        {icon(Icon::GraduationCap, "size-5")} {t.s("curriculum-heading", "Curriculum")}
                    </span>
                </h2>
                <SourceRef
                    name=name
                    detail=Some(t.s("curriculum-source-detail", "Checked {{date}}").replace("{{date}}", &checked))
                    note=Some(confirm.to_owned())
                    href=href
                    attribution=format!("{source_line}. {confirm}")
                />
            </div>
            <dl class="medapp-defs medapp-defs--facts">
                {shown
                    .into_iter()
                    .map(|(label, fact, value)| {
                        view! {
                            <div class=(fact.kind == "HOME_HOSPITALS").then_some("is-stack")>
                                <dt>{label}</dt>
                                <dd>{value}</dd>
                            </div>
                        }
                    })
                    .collect_view()}
            </dl>
        </section>
    }
    .into_any()
}
