//! /rmh-research/r-index (`RIndexPage.tsx`): what the r-index counts, its rules and one worked example.

use leptos::prelude::*;

use super::{Sheet, frame, kit, words};
use crate::address::Address;
use crate::calc::research::rindex::{CARRIED_WEIGHT, GRACE_YEARS, Kind, example};
use crate::i18n::Locale;
use crate::pages::{Answers, Drawn, drawn};

/// "C3 and C6", "C1, C2, and C3".
fn list(items: &[&str]) -> String {
    let code = Locale::current().code;
    let lang = code.split('-').next().unwrap_or_default();
    let (between, last, pair) = match lang {
        "zh" => ("、", "和", "和"),
        "ja" => ("、", "、", "、"),
        "ar" => (" و", " و", " و"),
        "hi" => (", ", " और ", " और "),
        "es" => (", ", " y ", " y "),
        "fr" => (", ", " et ", " et "),
        "pt" => (", ", " e ", " e "),
        "ru" => (", ", " и ", " и "),
        _ => (", ", ", and ", " and "),
    };
    match items {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first, second] => [first, pair, second].concat(),
        [head @ .., tail] => [&head.join(between), last, tail].concat(),
    }
}

/// The researcher field: a combobox over the type-ahead, people only. Without script, a search for researchers.
fn measure() -> impl IntoView {
    let t = words();
    view! {
        <form class="pp-ri-measure" role="search" action="/rmh-research/search" method="get" data-rr-people="">
            <input type="hidden" name="kind" value="authors" />
            <div class="pp-ask-line pp-ri-line">
                <div class="pp-field">
                    <label class="pp-field-label" for="pp-rx-q">{t.s("pp-rx-measure", "Measure a researcher")}</label>
                    <input
                        type="text"
                        id="pp-rx-q"
                        class="pp-field-input"
                        name="q"
                        dir="auto"
                        maxlength="300"
                        autocomplete="off"
                        spellcheck="false"
                        role="combobox"
                        aria-expanded="false"
                        aria-controls="pp-rx-list"
                        aria-autocomplete="list"
                    />
                </div>
                <ul
                    id="pp-rx-list"
                    role="listbox"
                    class="pp-ask-list"
                    hidden
                    aria-label=t.s("rr-suggestions", "Suggestions")
                    data-person=t.s("rr-find-k-person", "Researcher")
                ></ul>
            </div>
            <button type="submit" class="pp-vh">{t.s("rr-nav-search", "Search")}</button>
        </form>
    }
}

fn numbered(items: Vec<String>) -> impl IntoView {
    view! { <ol class="pp-rx-list">{items.into_iter().map(|i| view! { <li>{i}</li> }).collect_view()}</ol> }
}

pub fn draw(_: &Address, _: &Answers) -> Option<Drawn> {
    let t = words();
    let ex = example();
    let w = kit::fig(CARRIED_WEIGHT);
    let g = kit::fig(GRACE_YEARS);
    let p = "P0";
    // One author, one paper: r is 1 when its resonance is at least 1.
    let r = i64::from(ex.score >= 1);
    let field = |f: &str| match f {
        "biology" => t.s("rr-rx-f-bio", "Biology"),
        "physics" => t.s("rr-rx-f-phys", "Physics"),
        _ => t.s("rr-rx-f-econ", "Economics"),
    };
    let verdict = |k: Kind| match k {
        Kind::SelfCitation => t.s("pp-rx-v-self", "Not counted: shares an author").to_owned(),
        Kind::Dead => t.s("pp-rx-v-dead", "Not counted: never built on").to_owned(),
        Kind::Live => t.s("pp-rx-v-live", "Live, counts once").to_owned(),
        Kind::Carried => t.with("pp-rx-v-carried", "Carried, counts {{w}} times", &[("w", &w)]).into_owned(),
    };
    let defs: Vec<String> = [
        t.s("rr-rx-def1", "A citation of a paper is a work that lists it among its references."),
        t.s("rr-rx-def2", "A citation is independent when the citing work shares no author with the cited one."),
        t.s(
            "rr-rx-def3",
            "An independent citation is live when the citing work has itself been independently cited at least once.",
        ),
        t.s("rr-rx-def4", "A live citation is carried when the citing work belongs to another field."),
        t.s(
            "pp-rx-def5",
            "A paper’s resonance is its number of live citations, each carried one counted at its worth.",
        ),
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let all: Vec<&str> = ex.rows.iter().map(|x| x.0.id).collect();
    let steps: Vec<String> = [
        t.with("pp-rx-step1", "{{p}} is cited by {{n}} works, {{ids}}.", &[("p", &p), ("n", &kit::fig(ex.raw)), ("ids", &list(&all))]),
        t.with("pp-rx-step2", "{{ids}} share an author with {{p}}, so {{n}} citations are independent.", &[("ids", &list(&ex.ids(Kind::SelfCitation))), ("p", &p), ("n", &kit::fig(ex.independent))]),
        t.with("pp-rx-step3", "{{ids}} were never independently cited and are older than {{g}} years, so they are not live.", &[("ids", &list(&ex.ids(Kind::Dead))), ("g", &g)]),
        t.with("pp-rx-step4", "{{ids}} is from the last {{g}} years of the record, so it counts as live. That leaves {{n}} live citations.", &[("ids", &list(&ex.graced)), ("g", &g), ("n", &kit::fig(ex.live))]),
        t.with("pp-rx-step5", "{{ids}} comes from another field, so it is carried and counts {{w}} times.", &[("ids", &list(&ex.ids(Kind::Carried))), ("w", &w)]),
        t.with(
            "pp-rx-step6", "So the resonance of {{p}} is {{live}} live citations with {{carried}} counted {{w}} times, {{score}} in all. A researcher whose only paper is {{p}} has an r-index of {{r}}.",
            &[("p", &p), ("live", &kit::fig(ex.live)), ("carried", &kit::fig(ex.carried)), ("w", &w), ("score", &kit::fig(ex.score)), ("r", &kit::fig(r))],
        ),
    ]
    .into_iter()
    .map(std::borrow::Cow::into_owned)
    .collect();
    let placard = kit::record(kit::Record {
        kind: t.s("pp-rx-kind", "Method").to_owned(),
        title: t.s("rr-rx-h1", "The r-index").to_owned(),
        lines: vec![
            t.s(
                "pp-rx-line",
                "It counts the citations that were independent, were built on, and crossed into another field.",
            )
            .into_any(),
        ],
        ..kit::Record::default()
    });
    let rules = vec![
        t.with("rr-rx-ax1", "Work from the last {{g}} years of the record counts as live.", &[("g", &g)]).into_owned(),
        t.with("rr-rx-ax2", "A carried citation is worth {{w}}.", &[("w", &w)]).into_owned(),
    ];
    let columns = [
        t.s("pp-rx-col-work", "Work"),
        t.s("rr-wk-time-year", "Year"),
        t.s("pp-fields-col-field", "Field"),
        t.s("pp-rx-col-counts", "Counts as"),
    ];
    let rows = ex
        .rows
        .iter()
        .map(|(paper, kind)| {
            vec![
                paper.id.into_any(),
                paper.year.to_string().into_any(),
                field(paper.field).into_any(),
                verdict(*kind).into_any(),
            ]
        })
        .collect();
    let caption =
        t.with("rr-rx-demo-fig", "The works that cite {{p}}, and what each is worth", &[("p", &p)]).into_owned();
    let bar = |label: &'static str, value: i64| (label.to_owned(), value, None);
    let values = vec![
        bar(t.s("pp-rx-bar-all", "All citations"), ex.raw),
        bar(t.s("pp-rx-bar-independent", "Independent"), ex.independent),
        bar(t.s("pp-rx-bar-live", "Live"), ex.live),
        bar(t.s("pp-rx-bar-carried", "Carried"), ex.carried),
        bar(t.s("pp-rx-bar-score", "Resonance"), ex.score),
    ];
    let bars = kit::bars(
        false,
        vec![kit::Series { name: t.with("rr-rx-demo-all", "Citations of {{p}}", &[("p", &p)]).into_owned(), values }],
        t.s("rr-unit-citations", "citations"),
        &t.with("pp-rx-bars-caption", "Citations of {{p}}, sieved by the definitions. Each bar is a count of works, and resonance counts each carried one {{w}} times.", &[("p", &p), ("w", &w)]),
        "pp-rx-bars",
        Some(t.s("pp-ri-col-kind", "Kind")),
    );
    let worked = view! {
        <div class="pp-prose">
            <p>{t.with("rr-rx-demo-lede", "One paper, {{p}}, and the works that cite it. Labels only, no one real.", &[("p", &p)]).into_owned()}</p>
            {numbered(steps)}
        </div>
        {kit::table(&caption, &columns, &[false, true, false, false], rows)}
        {bars}
    };
    let practice = view! {
        <div class="pp-prose">
            <p>{t.s("rr-rx-scholium", "Over h it buys three things. Citing yourself, or a ring of friends citing each other, adds nothing. A pile of citations from work nobody built on adds nothing. Reaching another field counts more.")}</p>
            <p>{t.s("rr-rx-live-1", "For each paper, OpenAlex counts the citing papers that share none of its authors, split by the citing paper’s field. It adds two counts, citing papers that have themselves been cited and recent ones still in their grace years. Papers are read most cited first, and the run stops when no remaining paper could raise r.")}</p>
            <p>{t.s("rr-rx-live-2", "One rule is looser than in the example. A citing paper counts as built on when anyone has cited it, since OpenAlex cannot cheaply tell whether that later citation was independent too. Results are kept for 30 days.")}</p>
        </div>
        <p>{kit::act("/rmh-research/authors".to_owned(), t.s("rr-rx-register", "Everyone measured so far"), false)}</p>
    };
    drawn(frame(
        Sheet::new("rindex"),
        kit::body((
            placard,
            view! { <div class="pp-rx-find">{measure()}</div> },
            kit::part(
                t.s("rr-rx-defs-title", "Definitions"),
                "definitions",
                false,
                view! { <ol class="pp-rx-list pp-prose">{defs.into_iter().map(|d| view! { <li>{d}</li> }).collect_view()}</ol> },
            ),
            kit::part(
                t.s("pp-rx-rules", "Rules"),
                "rules",
                false,
                view! { <div class="pp-prose">{numbered(rules)}<p>{t.s("rr-rx-prop", "A researcher’s r-index is the largest r such that r of their papers each have resonance at least r.")}</p></div> },
            ),
            kit::part(t.s("pp-rx-example", "An example"), "example", true, worked),
            kit::part(t.s("pp-rx-practice", "In practice"), "practice", false, practice),
        )),
    ))
}
