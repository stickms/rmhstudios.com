//! What the AAMC MSAR reports say about an MD school (`AdmissionsFacts.tsx`): one block per report on rules, its source
//! the icon at the end of the heading row. It states what a report prints and draws no conclusion.

use leptos::prelude::*;
use site_ui::dates::Day;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use super::source_ref::SourceRef;
use super::{Fact, fmt, rules};

struct Row {
    label: &'static str,
    value: AnyView,
    stack: bool,
    note: Option<String>,
}

struct Block<'a> {
    id: &'static str,
    title: &'static str,
    /// The whole block as one line: "Deposit · Not required".
    line: Option<&'static str>,
    text: Option<String>,
    rows: Vec<Row>,
    source: &'a Fact,
}

fn answer(fact: Option<&Fact>) -> Option<AnyView> {
    let code = fact?.value.as_deref().filter(|v| !v.is_empty())?;
    let t = use_t("medschools");
    let (mark, word) = match code {
        "YES" => (Icon::Check, t.s("facts-yes", "Yes")),
        "NO" => (Icon::X, t.s("facts-no", "No")),
        _ => (Icon::Scale, t.s("facts-case-by-case", "Case by case")),
    };
    Some(view! { <span class="medapp-answer">{icon(mark, "size-4")} {word}</span> }.into_any())
}

fn usd(fact: Option<&Fact>) -> Option<String> {
    Some(fmt::usd(fact?.num?))
}

fn date(fact: Option<&Fact>) -> Option<String> {
    let d = fact?.value.as_deref().filter(|v| !v.is_empty())?;
    Some(fmt::day(d, if d.len() == 7 { Day::Month } else { Day::Long }))
}

fn printed(fact: Option<&Fact>) -> Option<String> {
    let fact = fact?;
    fact.printed.clone().or_else(|| fact.value.clone()).filter(|v| !v.is_empty())
}

/// "In-state $69,123 · Out-of-state $74,690", or the one that is given.
fn in_out(a: Option<&Fact>, b: Option<&Fact>) -> Option<String> {
    let t = use_t("medschools");
    match (usd(a), usd(b)) {
        (Some(i), Some(o)) if i == o => Some(i),
        (Some(i), Some(o)) => Some(
            t.s("facts-in-out", "In-state {{inState}} · Out-of-state {{outState}}")
                .replace("{{inState}}", &i)
                .replace("{{outState}}", &o),
        ),
        (Some(i), None) => Some(t.s("facts-in-only", "In-state {{amount}}").replace("{{amount}}", &i)),
        (None, Some(o)) => Some(t.s("facts-out-only", "Out-of-state {{amount}}").replace("{{amount}}", &o)),
        (None, None) => None,
    }
}

/// A sentence is stacked under its label.
fn text_row(label: &'static str, value: Option<String>) -> Option<Row> {
    value.map(|v| Row { label, stack: v.chars().count() > 40, value: v.into_any(), note: None })
}

fn view_row(label: &'static str, value: Option<AnyView>) -> Option<Row> {
    value.map(|value| Row { label, value, stack: false, note: None })
}

pub fn admissions(facts: &[Fact]) -> AnyView {
    let t = use_t("medschools");
    let get = |kind: &str| facts.iter().rev().find(|f| f.kind == kind);
    let mut blocks: Vec<Block> = Vec::new();
    let mut push = |id, title, line: Option<&'static str>, text: Option<String>, rows: Vec<Row>, kinds: &[&str]| {
        let Some(source) = kinds.iter().find_map(|k| get(k)) else { return };
        if rows.is_empty() && line.is_none() && text.is_none() {
            return;
        }
        blocks.push(Block { id, title, line, text, rows, source });
    };

    let who = [
        ("ACCEPTS_OUT_OF_STATE", t.s("facts-who-out-of-state", "Out of state")),
        ("ACCEPTS_INTERNATIONAL", t.s("facts-who-international", "International")),
        ("ACCEPTS_CANADIAN", t.s("facts-who-canadian", "Canadian")),
        ("ACCEPTS_DACA", t.s("facts-who-daca", "DACA")),
    ];
    let rows = who
        .iter()
        .filter_map(|(k, label)| {
            let fact = get(k);
            let mut row = view_row(label, answer(fact))?;
            row.note = fact.and_then(|f| f.note.clone()).filter(|n| !n.is_empty());
            Some(row)
        })
        .collect();
    push("who", t.s("facts-who-title", "Who can apply"), None, None, rows, &who.map(|(k, _)| k));

    // The DACA report often repeats the sentence beside "DACA" above: show it once.
    let squash = |v: &str| v.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let daca = printed(get("DACA_DETAILS"))
        .filter(|d| squash(d) != squash(get("ACCEPTS_DACA").and_then(|f| f.note.as_deref()).unwrap_or_default()));
    push("daca", t.s("facts-daca-title", "DACA"), None, daca, Vec::new(), &["DACA_DETAILS"]);
    push(
        "preview",
        t.s("facts-preview-title", "PREview"),
        None,
        printed(get("PREVIEW_POLICY")),
        Vec::new(),
        &["PREVIEW_POLICY"],
    );

    let rows = [
        text_row(t.s("facts-mcat-latest-short", "Latest"), date(get("MCAT_LATEST"))),
        text_row(t.s("facts-mcat-oldest-short", "Oldest"), date(get("MCAT_OLDEST"))),
    ];
    push(
        "mcat",
        t.s("facts-mcat-title", "MCAT dates considered"),
        None,
        None,
        rows.into_iter().flatten().collect(),
        &["MCAT_LATEST", "MCAT_OLDEST"],
    );

    let rows = [
        text_row(t.s("facts-interview-format", "Format"), printed(get("INTERVIEW_FORMAT"))),
        text_row(t.s("facts-interview-invitations", "Invitations sent"), printed(get("INTERVIEW_INVITATIONS"))),
        text_row(t.s("facts-interview-regional-short", "Regional"), printed(get("INTERVIEW_REGIONAL"))),
        text_row(t.s("facts-interview-video-short", "Video"), printed(get("INTERVIEW_VIDEO"))),
    ];
    push(
        "interviews",
        t.s("facts-interviews-title", "Interviews"),
        None,
        None,
        rows.into_iter().flatten().collect(),
        &["INTERVIEW_FORMAT", "INTERVIEW_INVITATIONS", "INTERVIEW_REGIONAL", "INTERVIEW_VIDEO"],
    );

    let rows = [
        text_row(t.s("facts-secondary-fee", "Fee"), usd(get("SECONDARY_FEE"))),
        view_row(t.s("facts-secondary-waiver-short", "Fee waiver"), answer(get("SECONDARY_FEE_WAIVER"))),
        text_row(t.s("facts-secondary-deadline", "Deadline"), printed(get("SECONDARY_DEADLINE"))),
    ];
    push(
        "secondary",
        t.s("facts-secondary-title", "Secondary application"),
        None,
        None,
        rows.into_iter().flatten().collect(),
        &["SECONDARY_FEE", "SECONDARY_FEE_WAIVER", "SECONDARY_DEADLINE"],
    );

    // Deposit: "not required" is the whole answer; a required one is its amount, due date and refund terms.
    let required = get("DEPOSIT_REQUIRED").and_then(|f| f.value.as_deref());
    let refund_by = date(get("DEPOSIT_REFUNDABLE_BY"));
    let refundable = get("DEPOSIT_REFUNDABLE").and_then(|f| f.value.as_deref());
    let rows: Vec<Row> = if required == Some("NO") {
        Vec::new()
    } else {
        let refundable_row = match refund_by {
            Some(by) if refundable != Some("NO") => text_row(
                t.s("facts-deposit-refundable", "Refundable"),
                Some(t.s("facts-until", "Until {{date}}").replace("{{date}}", &by)),
            ),
            _ => view_row(t.s("facts-deposit-refundable", "Refundable"), answer(get("DEPOSIT_REFUNDABLE"))),
        };
        [
            text_row(t.s("facts-amount", "Amount"), in_out(get("DEPOSIT_IN_STATE"), get("DEPOSIT_OUT_OF_STATE"))),
            text_row(t.s("facts-deposit-due", "Due"), date(get("DEPOSIT_DUE"))),
            refundable_row,
            view_row(t.s("facts-deposit-applied", "Applied to tuition"), answer(get("DEPOSIT_APPLIED_TO_TUITION"))),
        ]
        .into_iter()
        .flatten()
        .collect()
    };
    let line = match required {
        Some("NO") => Some(t.s("facts-deposit-not-required", "Not required")),
        Some("YES") if rows.is_empty() => Some(t.s("facts-deposit-is-required", "Required")),
        _ => None,
    };
    push(
        "deposit",
        t.s("facts-deposit-title", "Deposit"),
        line,
        None,
        rows,
        &[
            "DEPOSIT_REQUIRED",
            "DEPOSIT_DUE",
            "DEPOSIT_REFUNDABLE_BY",
            "DEPOSIT_IN_STATE",
            "DEPOSIT_OUT_OF_STATE",
            "DEPOSIT_REFUNDABLE",
            "DEPOSIT_APPLIED_TO_TUITION",
        ],
    );

    let rows = [
        text_row(t.s("facts-total", "Total"), in_out(get("COA_IN_STATE"), get("COA_OUT_OF_STATE"))),
        text_row(
            t.s("facts-tuition", "Tuition and fees"),
            in_out(get("TUITION_IN_STATE"), get("TUITION_OUT_OF_STATE")),
        ),
    ];
    push(
        "cost",
        t.s("facts-cost-title", "Cost of attendance"),
        None,
        None,
        rows.into_iter().flatten().collect(),
        &["COA_IN_STATE", "COA_OUT_OF_STATE", "TUITION_IN_STATE", "TUITION_OUT_OF_STATE"],
    );

    if blocks.is_empty() {
        return view! {
            <crate::ui::MedEmpty
                title=t.s("facts-empty", "No admissions facts for this school yet.")
                description=t
                    .s(
                        "facts-empty-body",
                        "The AAMC reports list MD schools only, and not every school answers every question.",
                    )
            />
        }
        .into_any();
    }

    view! {
        <section class="medapp-section medapp-section--panel" aria-labelledby="school-facts-heading">
            <h2 id="school-facts-heading" class="medapp-h2">
                <span class="medapp-headicon">
                    {icon(Icon::ClipboardList, "size-5")} {t.s("facts-heading", "Admissions facts")}
                </span>
            </h2>
            {blocks
                .into_iter()
                .map(|b| {
                    let f = b.source;
                    view! {
                        <div class="medapp-group" data-block=b.id>
                            <div class="medapp-srcrow">
                                <h3 class="medapp-h3">{b.title}</h3>
                                {b.line.map(|line| view! { <span class="medapp-factline">{line}</span> })}
                                <SourceRef
                                    name=t
                                        .s("facts-source-name", "AAMC MSAR report · {{report}}")
                                        .replace("{{report}}", &f.report)
                                    detail=Some(
                                        t
                                            .s("facts-source-detail", "{{year}} entering class · checked {{date}}")
                                            .replace("{{year}}", &f.cycle_year.to_string())
                                            .replace("{{date}}", &fmt::day(&f.checked_on, Day::Long)),
                                    )
                                    href=rules::pdf_page_url(&f.source_url, f.page)
                                    attribution=t
                                        .s("facts-source", "Source: {{label}}")
                                        .replace("{{label}}", &f.source_label)
                                />
                            </div>
                            {b.text.map(|text| view! { <p class="medapp-text medapp-text--sm">{text}</p> })}
                            {(!b.rows.is_empty())
                                .then(|| {
                                    view! {
                                        <dl class="medapp-defs medapp-defs--facts">
                                            {b
                                                .rows
                                                .into_iter()
                                                .map(|r| {
                                                    view! {
                                                        <div class=r.stack.then_some("is-stack")>
                                                            <dt>{r.label}</dt>
                                                            <dd>{r.value}</dd>
                                                            {r
                                                                .note
                                                                .map(|n| view! { <dd class="medapp-defs__note">{n}</dd> })}
                                                        </div>
                                                    }
                                                })
                                                .collect_view()}
                                        </dl>
                                    }
                                })}
                        </div>
                    }
                })
                .collect_view()}
        </section>
    }
    .into_any()
}
