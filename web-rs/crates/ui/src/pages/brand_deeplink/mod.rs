//! Deeplink: its own frame and look, on the sheets its React routes link (`Page::bare`).
//!
//! The pages are drawn once, at build time, by the React components themselves (`scripts/web-rs/deeplink.ts`), so the
//! markup, the equations (MathML), the computed figures and the words have one source: a change to a component changes
//! this page too. What the build leaves is put in the reader's language here (`words.rs`); the walk's headlines and the
//! glossary, whose markup follows the language, are drawn here (`words.rs`, `glossary.rs`). `browser/brand_deeplink/`
//! works them.

mod glossary;
mod terms;
mod words;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Kept, PAGE, Page, drawn};
use crate::address::Address;
use crate::i18n::{Locale, use_t};
use words::{Words, expand};

#[derive(Deserialize)]
struct Data {
    title: String,
    description: String,
    html: String,
    words: Words,
    /// Arabic writes some numbers with its own digits.
    arabic: Option<Variant>,
    /// Where the walk's rooms rest along its route, in metres.
    stations: Option<Vec<f64>>,
}

#[derive(Deserialize)]
struct Variant {
    html: String,
    words: Words,
}

/// The words the behaviour of a page writes after it was drawn, with their places still open.
fn said(page: &str, stations: Option<Vec<f64>>) -> serde_json::Value {
    let t = use_t("c-deeplink");
    match page {
        "clinic" => serde_json::json!({ "stations": stations }),
        "caps" => serde_json::json!({
            "live": t.s("caps.active-live", "{{name}}: active"),
            "active": t.s("caps.active", "Active"),
            "count": t.s("caps.count", "{{n}} of {{total}}"),
        }),
        "index" => serde_json::json!({
            "spread": t.s("home.dec-spread", "Across twelve other simulated sessions the same decoder scores {{lo}} to {{hi}}."),
            "seed": t.s("home.figs-1b", "A Kalman filter, fitted on three minutes of 32 simulated units and tested on the next minute. Seed {{seed}}. The truth is planted, so the error can be scored."),
        }),
        "bib" => serde_json::json!({
            "readout": t.s("bib.readout", "{{n}} of {{total}} works"),
            "years": t.s("bib.readout-years", ", {{years}}"),
            "topic": t.s("bib.readout-topic", ", {{topic}}"),
            "clear": t.s("bib.clear-2", "Clear"),
            "empty": t.s("bib.empty", "No work matches. Widen the years or clear the search."),
        }),
        "ethics" => serde_json::json!({
            "offered": t.s("eth.offer", "Offered"),
            "withheld": t.s("eth.withhold", "Not offered"),
            "notAsked": t.s("eth.not-asked", "Not requested. Nothing to rule on."),
            "tally": t.s("eth.tally", "Ruling: {{a}} accepted, {{r}} refused."),
            "sealed": t.s("eth.seal-sealed", "Sealed"),
            "broken": t.s("eth.seal-withheld", "Withheld"),
            "live": t.s("eth.seal-live", "Seal: {{state}}"),
        }),
        "instrument" => serde_json::json!({
            "itr": t.s("inst.itr.title", "Information transfer rate"),
            "nyq": t.s("inst.nyq.title", "Sampling and aliasing"),
            "noise": t.s("inst.noise.title", "Thermal noise floor"),
            "chance": t.s("inst.chance.title", "Chance level for a finite test set"),
            "dec": t.s("inst.explorer.title", "Decoder explorer"),
            "units": t.s("inst.units-unit", "units"),
            "onScreen": t.s("inst.on-screen", "On screen"),
            "show": t.s("inst.show", "Show on screen"),
            "itrWarn": t.s("inst.itr.warn", "WARN: at or below chance, no information."),
            "nyqWarn": t.s("inst.nyq.warn", "WARN: the signal folds back."),
            "yes": t.s("inst.yes", "Yes"),
            "no": t.s("inst.no", "No"),
            "axes": t.s("inst.axes-2", "x: {{x}} · y: {{y}}"),
            "caption": t.s("fig.kalman.caption", "{{units}} cosine-tuned units with Poisson counts in 100 ms bins. The decoder was fitted by least squares on 3 minutes and tested on the next minute: R² = {{r2}} for velocity, averaged over both axes. Shown: 24 s of the test minute, x-velocity only."),
        }),
        _ => serde_json::Value::Null,
    }
}

/// The value of `name="…"` in the root element's own tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    tag.split_once(&[name, "=\""].concat())?.1.split_once('"').map(|(value, _)| value)
}

/// `?view=` of the atlas and the capabilities: which of the two is pressed, and said on the page's block.
fn viewed(html: String, view: &str) -> String {
    let (first, second) = match view {
        "list" => (false, true),
        _ => (true, false),
    };
    let html = html.replacen("data-mode=\"auto\"", &["data-mode=\"", view, "\""].concat(), 1);
    if first {
        return html;
    }
    html.replacen("aria-pressed=\"true\"", "aria-pressed=\"\u{1}\"", 1)
        .replacen("aria-pressed=\"false\"", &format!("aria-pressed=\"{second}\""), 1)
        .replacen("aria-pressed=\"\u{1}\"", &format!("aria-pressed=\"{first}\""), 1)
}

fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let data: Data = answers.found(0)?;
    let t = use_t("c-deeplink");
    let (html, words) = match data.arabic {
        Some(arabic) if Locale::current().code == "ar" => (arabic.html, arabic.words),
        _ => (data.html, data.words),
    };
    let mut html = expand(&html, &words, t);
    if html.contains(glossary::MARK) {
        html = html.replacen(glossary::MARK, &glossary::html(), 1);
    }

    // The root element is Leptos's, so that nothing stands around it.
    let (tag, rest) = html.split_once('>')?;
    let key = attribute(tag, "data-dl-page")?.to_owned();
    let mut inner = rest.strip_suffix("</div>")?.to_owned();
    match (key.as_str(), address.query("view")) {
        ("atlas", Some(view @ ("list" | "chart"))) => inner = viewed(inner, view),
        ("caps", Some(view @ ("list" | "cabinet"))) => inner = viewed(inner, view),
        _ => {}
    }
    let mut say = said(&key, data.stations);
    if inner.contains("dl-figure-title") {
        say["scroll"] = t.s("figure.scroll", "{{title}}: the chart scrolls sideways").into();
    }
    if !say.is_null() {
        inner.push_str("<span id=\"dl-words\" hidden data-words=\"");
        inner.push_str(&crate::calc::html::esc(&say.to_string()));
        inner.push_str("\"></span>");
    }

    let head =
        Head { title: data.title, description: data.description, path: address.path.to_string(), ..Head::default() };
    drawn(view! { <div class="dl-root" data-dl-page=key data-dl-scheme="clinic" inner_html=inner></div> })
        .map(|drawn| drawn.with_head(head))
}

const fn page(path: &'static str, route: &'static str, data: &'static str) -> Page {
    Page { path, route, bare: true, kept: Kept::Shortly, script: true, data: Some(data), draw, ..PAGE }
}

/// A page whose address's `?view=` changes it: no drawing of it is kept for another.
const fn chosen(path: &'static str, route: &'static str, data: &'static str) -> Page {
    Page { kept: Kept::No, asks: Some(|_| Vec::new()), ..page(path, route, data) }
}

pub const HOME: Page = page("/deeplink", "/deeplink/", "dl");
pub const OVERVIEW: Page = page("/deeplink/overview", "/deeplink/overview", "dl/overview");
pub const CO_SCIENTIST: Page = page("/deeplink/co-scientist", "/deeplink/co-scientist", "dl/co-scientist");
pub const INSTRUMENT: Page = page("/deeplink/instrument", "/deeplink/instrument", "dl/instrument");
pub const METHODS: Page = page("/deeplink/methods", "/deeplink/methods", "dl/methods");
pub const GLOSSARY: Page = page("/deeplink/glossary", "/deeplink/glossary", "dl/glossary");
pub const BIBLIOGRAPHY: Page = page("/deeplink/bibliography", "/deeplink/bibliography", "dl/bibliography");
pub const OPEN_PROBLEMS: Page = page("/deeplink/open-problems", "/deeplink/open-problems", "dl/open-problems");
pub const ETHICS: Page = page("/deeplink/ethics", "/deeplink/ethics", "dl/ethics");
pub const CHARTER: Page = page("/deeplink/charter", "/deeplink/charter", "dl/charter");
pub const DECODER_DESIGN: Page =
    page("/deeplink/capabilities/decoder-design", "/deeplink/capabilities/$id", "dl/capabilities/decoder-design");
pub const CALIBRATION_DRIFT: Page =
    page("/deeplink/capabilities/calibration-drift", "/deeplink/capabilities/$id", "dl/capabilities/calibration-drift");
pub const CLOSED_LOOP_SIMULATION: Page = page(
    "/deeplink/capabilities/closed-loop-simulation",
    "/deeplink/capabilities/$id",
    "dl/capabilities/closed-loop-simulation",
);
pub const SIGNAL_QUALITY: Page =
    page("/deeplink/capabilities/signal-quality", "/deeplink/capabilities/$id", "dl/capabilities/signal-quality");
pub const DATASET_AUDIT: Page =
    page("/deeplink/capabilities/dataset-audit", "/deeplink/capabilities/$id", "dl/capabilities/dataset-audit");
pub const WRITE_UP: Page =
    page("/deeplink/capabilities/write-up", "/deeplink/capabilities/$id", "dl/capabilities/write-up");
pub const PREFRONTAL: Page = page("/deeplink/atlas/prefrontal", "/deeplink/atlas/$region", "dl/atlas/prefrontal");
pub const MOTOR: Page = page("/deeplink/atlas/motor", "/deeplink/atlas/$region", "dl/atlas/motor");
pub const SOMATOSENSORY: Page =
    page("/deeplink/atlas/somatosensory", "/deeplink/atlas/$region", "dl/atlas/somatosensory");
pub const VISUAL: Page = page("/deeplink/atlas/visual", "/deeplink/atlas/$region", "dl/atlas/visual");
pub const TEMPORAL: Page = page("/deeplink/atlas/temporal", "/deeplink/atlas/$region", "dl/atlas/temporal");
pub const HIPPOCAMPUS: Page = page("/deeplink/atlas/hippocampus", "/deeplink/atlas/$region", "dl/atlas/hippocampus");
pub const THALAMUS: Page = page("/deeplink/atlas/thalamus", "/deeplink/atlas/$region", "dl/atlas/thalamus");
pub const CEREBELLUM: Page = page("/deeplink/atlas/cerebellum", "/deeplink/atlas/$region", "dl/atlas/cerebellum");
pub const CAPABILITIES: Page = chosen("/deeplink/capabilities", "/deeplink/capabilities/", "dl/capabilities");
pub const ATLAS: Page = chosen("/deeplink/atlas", "/deeplink/atlas/", "dl/atlas");

/// Where a retired address of the old site leads, for good (`LEGACY_REDIRECTS` in `lib/deeplink/site.ts`).
pub(super) fn moved(path: &str) -> Option<&'static str> {
    Some(match path.strip_prefix("/deeplink/")? {
        "foundation-models" => "/deeplink/co-scientist",
        "ai-for-science" => "/deeplink/co-scientist",
        "agents-rl" => "/deeplink/capabilities/closed-loop-simulation",
        "mathematics" => "/deeplink/methods",
        "safety-alignment" => "/deeplink/ethics",
        "frontier-safety" => "/deeplink/ethics",
        "alignment" => "/deeplink/ethics",
        "life-sciences" => "/deeplink",
        "energy-climate" => "/deeplink",
        "clinic" => "/deeplink",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_view_presses_the_other_button() {
        let html = r#"<div data-mode="auto"><button aria-pressed="true">a</button><button aria-pressed="false">b</button></div>"#;
        let listed = viewed(html.to_owned(), "list");
        assert_eq!(
            listed,
            r#"<div data-mode="list"><button aria-pressed="false">a</button><button aria-pressed="true">b</button></div>"#
        );
    }
}
