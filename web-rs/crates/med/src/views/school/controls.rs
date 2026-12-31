//! The school page's chip groups (`CategoryToggles`, `ProgramToggles`, `OptionGroup`), its source links
//! (`SourceLinks`) and its loading state.

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::icons::{Icon, icon};

use super::chart::swatch;
use super::charts::category_style;
use super::data::SourceLink;
use crate::ui::labels;

/// The order the chart, the toggles and the table use.
pub const CATEGORY_ORDER: [&str; 5] = ["SECONDARY", "INTERVIEW", "WAITLIST", "REJECTION", "ACCEPTANCE"];
/// The order the category picker and the URL's lists use (`CHARTED_TYPES`).
pub const CHARTED: [&str; 5] = ["INTERVIEW", "SECONDARY", "WAITLIST", "REJECTION", "ACCEPTANCE"];

/// Press one category. Canonical order; the last one that is on cannot be turned off.
pub fn toggle_category(value: &[String], kind: &str) -> Vec<String> {
    let on = |c: &&str| value.iter().any(|v| v == c);
    let count = CATEGORY_ORDER.iter().filter(|c| on(c)).count();
    CATEGORY_ORDER
        .iter()
        .filter(|c| if **c == kind { !on(c) || count <= 1 } else { on(c) })
        .map(|c| (*c).to_owned())
        .collect()
}

/// A press redraws the chart the button sits in: give the new button the focus the old one had.
fn refocus(id: String) {
    crate::web::later(0, move || {
        #[cfg(feature = "hydrate")]
        {
            use wasm_bindgen::JsCast;
            let element = leptos::prelude::document().get_element_by_id(&id);
            if let Some(element) = element.and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) {
                let _ = element.focus();
            }
        }
        #[cfg(not(feature = "hydrate"))]
        let _ = id;
    });
}

/// The category legend and the toggle row in one. `scope` keeps the ids of two of them apart.
pub fn category_toggles(
    scope: &'static str,
    value: Vec<String>,
    on_change: Callback<Vec<String>>,
    label: &'static str,
    bars: bool,
) -> AnyView {
    let on_count = CATEGORY_ORDER.iter().filter(|c| value.iter().any(|v| v == *c)).count();
    let buttons = CATEGORY_ORDER
        .iter()
        .map(|kind| {
            let pressed = value.iter().any(|v| v == kind);
            let (color, dash) = category_style(kind);
            let value = value.clone();
            let id = format!("med-cat-{scope}-{kind}");
            let again = id.clone();
            view! {
                <button
                    id=id
                    type="button"
                    class="medapp-chip"
                    aria-pressed=pressed.to_string()
                    aria-disabled=(pressed && on_count <= 1).then_some("true")
                    on:click=move |_| {
                        on_change.run(toggle_category(&value, kind));
                        refocus(again.clone());
                    }
                >
                    {if bars {
                        swatch(color, None, 6.0, !pressed)
                    } else {
                        swatch(color, dash, 2.0, !pressed)
                    }}
                    {labels::event(kind)}
                </button>
            }
        })
        .collect_view();
    view! {
        <div role="group" aria-label=label class="medapp-chips medapp-chips--wrap">
            {buttons}
        </div>
    }
    .into_any()
}

/// The school's own two programs, a multi-select: both on is `ALL`; at least one stays on.
pub fn program_toggles(degree: &str, value: &str, on_change: Callback<&'static str>) -> AnyView {
    let (reg, phd) = (value != "PHD", value != "REG");
    let count = usize::from(reg) + usize::from(phd);
    let button = |which: &'static str, pressed: bool| {
        let next = match (which, reg, phd) {
            ("REG", _, false) | ("PHD", false, _) => None,
            ("REG", true, true) => Some("PHD"),
            ("PHD", true, true) => Some("REG"),
            _ => Some("ALL"),
        };
        let id = format!("med-program-{which}");
        let again = id.clone();
        view! {
            <button
                id=id
                type="button"
                class="medapp-chip"
                aria-pressed=pressed.to_string()
                aria-disabled=(pressed && count <= 1).then_some("true")
                on:click=move |_| {
                    if let Some(next) = next {
                        on_change.run(next);
                        refocus(again.clone());
                    }
                }
            >
                {labels::program(which, Some(degree))}
            </button>
        }
    };
    view! {
        <div role="group" aria-label=use_t("medschools").s("program-toggles-label", "Programs") class="medapp-chips">
            {button("REG", reg)}
            {button("PHD", phd)}
        </div>
    }
    .into_any()
}

/// The option an arrow key lands on: previous or next, wrapping. Left and right swap in a right-to-left row.
pub fn next_option(key: &str, index: usize, count: usize, rtl: bool) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let (forward, back) = if rtl { ("ArrowLeft", "ArrowRight") } else { ("ArrowRight", "ArrowLeft") };
    match key {
        k if k == forward || k == "ArrowDown" => Some((index + 1) % count),
        k if k == back || k == "ArrowUp" => Some((index + count - 1) % count),
        "Home" => Some(0),
        "End" => Some(count - 1),
        _ => None,
    }
}

/// A single choice: a radio group of chips with one tab stop. `id` names its buttons.
pub fn option_group(
    id: &'static str,
    label: &'static str,
    value: &str,
    options: Vec<(String, &'static str)>,
    on_change: Callback<String>,
) -> AnyView {
    let selected = options.iter().position(|o| o.0 == value).unwrap_or(0);
    let values: Vec<String> = options.iter().map(|o| o.0.clone()).collect();
    let rtl = site_ui::i18n::Locale::current().dir() == "rtl";
    let keys = move |e: leptos::ev::KeyboardEvent| {
        let Some(next) = next_option(&e.key(), selected, values.len(), rtl) else { return };
        e.prevent_default();
        on_change.run(values[next].clone());
        refocus(format!("{id}-{}", values[next]));
    };
    let buttons = options
        .into_iter()
        .enumerate()
        .map(|(i, (value, name))| {
            let checked = i == selected;
            let at = format!("{id}-{value}");
            let again = at.clone();
            view! {
                <button
                    id=at
                    type="button"
                    role="radio"
                    aria-checked=checked.to_string()
                    tabindex=if checked { "0" } else { "-1" }
                    class="medapp-chip"
                    on:click=move |_| {
                        on_change.run(value.clone());
                        refocus(again.clone());
                    }
                >
                    {name}
                </button>
            }
        })
        .collect_view();
    view! {
        <div role="radiogroup" aria-label=label class="medapp-chips" on:keydown=keys>
            {buttons}
        </div>
    }
    .into_any()
}

/// "Sources" and a short link to the school's page or thread on each. `cycle` keeps that cycle's and the cycle-less
/// ones.
pub fn source_links<'a>(links: impl Iterator<Item = &'a SourceLink>) -> Option<AnyView> {
    let t = use_t("medschools");
    let shown: Vec<AnyView> = links
        .map(|l| {
            let name = labels::source(&l.source);
            let year = l.cycle_year.map(|y| y.to_string());
            let (full, short) = if l.scope == "summary" {
                (
                    t.s("source-line-summary", "Source: {{name}}, interview feedback").replace("{{name}}", name),
                    t.s("source-short-summary", "{{name}} feedback").replace("{{name}}", name),
                )
            } else if let Some(year) = &year {
                (
                    t.s("source-line-cycle", "Source: {{name}}, {{year}} cycle")
                        .replace("{{name}}", name)
                        .replace("{{year}}", year),
                    t.s("source-short-cycle", "{{name}} {{year}}").replace("{{name}}", name).replace("{{year}}", year),
                )
            } else {
                (t.s("source-line", "Source: {{name}}").replace("{{name}}", name), name.to_owned())
            };
            view! {
                <a
                    href=l.href.clone()
                    target="_blank"
                    rel="noopener noreferrer"
                    class="medapp-sourcelink"
                    aria-label=full.clone()
                    title=full
                >
                    {icon(Icon::BookOpen, "size-3.5")}
                    {short}
                </a>
            }
            .into_any()
        })
        .collect();
    (!shown.is_empty()).then(|| {
        view! {
            <p class="medapp-sourcelinks">
                <span>{t.s("sources-label", "Sources")}</span>
                {shown}
            </p>
        }
        .into_any()
    })
}

/// A chart-shaped placeholder.
pub fn chart_skeleton() -> impl IntoView {
    view! {
        <figure aria-hidden="true" class="medapp-chart">
            <span class="medapp-chart__title">
                <span class="medapp-skeleton h-4 w-48 max-w-full"></span>
            </span>
            <span class="medapp-chart__plot medapp-skeleton block w-full h-56"></span>
        </figure>
    }
}

/// The status region while a tab's answer is on its way.
pub fn loading(label: &'static str, skeleton: impl IntoView + 'static) -> AnyView {
    view! {
        <div class="medapp-swap" role="status" aria-busy="true">
            {skeleton}
            <span class="sr-only">{label}</span>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_category_stays_on() {
        let one = vec!["INTERVIEW".to_owned()];
        assert_eq!(toggle_category(&one, "INTERVIEW"), one);
        assert_eq!(toggle_category(&one, "SECONDARY"), ["SECONDARY", "INTERVIEW"]);
        assert_eq!(next_option("ArrowLeft", 0, 3, false), Some(2));
        assert_eq!(next_option("ArrowLeft", 0, 3, true), Some(1));
    }
}
