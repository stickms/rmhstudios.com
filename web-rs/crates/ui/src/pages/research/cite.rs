//! Citations (`CitePanel.tsx`, `find-cite.tsx`): the panel is drawn here with the papers as the API gave them, and
//! `components/rmh-research/rust-cite.ts` (a widget of the island build, `data: "rr-cite"`) formats them in the browser
//! with React's own modules.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::{kit, words};

/// The widget's address, from the page's `data`. Empty on a build without its islands: the panels are then left out.
#[derive(Clone, Default)]
pub struct Widget(pub String);

#[derive(Deserialize, Default)]
pub struct Source {
    src: Option<String>,
}

pub fn provide(source: Option<Source>) {
    provide_context(Widget(source.and_then(|s| s.src).unwrap_or_default()));
}

const STYLES: [(&str, &str); 5] =
    [("apa", "APA"), ("mla", "MLA"), ("chicago", "Chicago"), ("harvard", "Harvard"), ("vancouver", "Vancouver")];
const FORMATS: [(&str, &str); 3] = [("bibtex", "BibTeX"), ("ris", "RIS"), ("csl-json", "CSL-JSON")];

/// Whether the build has the widget.
pub fn available() -> bool {
    use_context::<Widget>().is_some_and(|w| !w.0.is_empty())
}

fn panel(one: bool, works: Vec<Value>) -> AnyView {
    let Some(Widget(src)) = use_context::<Widget>().filter(|w| !w.0.is_empty()) else { return ().into_any() };
    let t = words();
    let count = works.iter().filter(|w| w["title"].as_str().is_some_and(|t| !t.is_empty())).count();
    if count == 0 {
        return ().into_any();
    }
    let data = Value::Array(works).to_string().replace('<', "\\u003c");
    let id = if one { "rr-cite" } else { "rr-cite-these" };
    let style_label = if one { t.s("rr-cite-style", "Citation style") } else { t.s("pp-sr-cite-style", "Style") };
    let styles = view! {
        <fieldset class="pp-choice" data-layout="row">
            <legend class="pp-choice-legend">{style_label}</legend>
            <div class="pp-choice-items" role="radiogroup" aria-label=style_label>
                {STYLES
                    .iter()
                    .map(|(value, name)| view! {
                        <label class="pp-choice-item">
                            <input type="radio" name=[id, "-style"].concat() value=*value checked=*value == "apa" />
                            <span class="pp-choice-mark" aria-hidden="true"></span>
                            <span class="pp-choice-text">{*name}</span>
                        </label>
                    })
                    .collect_view()}
            </div>
        </fieldset>
    };
    let what = if one { t.s("pp-cite-what", "citation") } else { t.s("pp-sr-cite-what", "the citations") };
    let copy = view! {
        <button type="button" class="pp-act" data-cite-copy="" aria-label=t.with("pp-copy-what", "Copy {{what}}", &[("what", &what)]).into_owned()>
            {t.s("pp-copy", "Copy")}
        </button>
    };
    let files = view! {
        <span style="display:flex;flex-wrap:wrap;column-gap:28px" role="group" aria-label=t.s("rr-cite-files", "Download for a reference manager")>
            {FORMATS.iter().map(|(value, name)| view! { <button type="button" class="pp-act" data-cite-save=*value>{*name}</button> }).collect_view()}
        </span>
    };
    let said = view! { <p class="pp-sr-note" role="status" aria-live="polite" data-cite-said=""></p> };
    let inside = if one {
        view! {
            <div data-cite-body="" style="display:grid;row-gap:12px;min-inline-size:0">
                <div data-cite-focus="">{styles}</div>
                <p data-cite-out="" dir="auto" aria-live="polite" style="padding:16px;background:var(--pp-shade);color:var(--pp-ink);font:var(--pp-t-body);overflow-wrap:anywhere;max-inline-size:var(--pp-measure)"></p>
                <div style="display:flex;flex-wrap:wrap;align-items:center;column-gap:28px">{copy}{files}</div>
                {said}
            </div>
        }
        .into_any()
    } else {
        view! {
            <button type="button" class="pp-act" data-cite-open="" aria-expanded="false" aria-controls=id>
                {t.with("rr-ct-title", "Cite these {{n}}", &[("n", &kit::fig(count as i64))]).into_owned()}
            </button>
            <div id=id class="pp-sr-cite-body" data-cite-body="" hidden>
                {styles}
                <ol class="pp-sr-cite-list" data-cite-out=""></ol>
                <div class="pp-sr-cite-acts">{copy}{files}</div>
                {said}
            </div>
        }
        .into_any()
    };
    view! {
        <div
            class=(!one).then_some("pp-sr-cite")
            data-rr-cite=if one { "work" } else { "summary" }
            data-src=src
            data-saved=t.s("rr-cite-saved", "Saved {{name}}.")
            data-copied=t.s("pp-copied", "Copied")
            data-failed=t.s("pp-copy-failed", "Not copied. Select the text.")
        >
            <script type="application/json" inner_html=data></script>
            {inside}
        </div>
    }
    .into_any()
}

/// "Cite these N", for the rows of a result list (each a `WorkSummary`).
pub fn these(works: Vec<Value>) -> AnyView {
    panel(false, works)
}

/// Cite one paper (a `Work`).
pub fn one(work: Value) -> AnyView {
    panel(true, vec![work])
}
