//! The chapter passing the middle of the window owns the side panel's chart.

use web_sys::Element;

use super::{all, set_attr, watch};

pub fn attach(root: &Element) {
    let chapters: Vec<Element> = all(root, ".su-chapter");
    if chapters.is_empty() {
        return;
    }
    let charts: Vec<Element> = all(root, ".su-panel .su-chart");
    watch(&chapters, "-40% 0px -55% 0px", 0.0, move |chapter, showing, _| {
        let Some(n) = chapter.get_attribute("data-chapter").and_then(|n| n.parse::<usize>().ok()) else { return };
        if showing {
            for (i, chart) in charts.iter().enumerate() {
                set_attr(chart, "data-active", Some(if i + 1 == n { "true" } else { "false" }));
            }
        }
    });
}
