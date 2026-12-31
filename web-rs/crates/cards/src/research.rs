//! The RMH Research cards (`lib/og/research-card.server.tsx`): the head of a paper in the microsite's notation.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;

use crate::chrome::fit_text;
use crate::draw::family;
use crate::html::{div, esc, span};
use crate::theme::{card_text, truncate};
use crate::{Env, Size, Undrawn};

const W: f64 = 1200.0;
const H: f64 = 630.0;
const GROUND: &str = "#f5f4ee";
const INK: &str = "#131311";
const INK2: &str = "#4d4d47";
const INK3: &str = "#66665f";
const HAIR: &str = "#d8d5cb";
const PAD_X: f64 = 72.0;
const PAD_Y: f64 = 56.0;
const RULE: f64 = 2.0;
/// The longest a measured stroke is drawn.
const MEASURE_MAX: f64 = 420.0;
const KEEP: Duration = Duration::from_secs(24 * 60 * 60);

/// A count, drawn as a measured stroke. `ratio` is it over the largest.
pub struct Measure {
    pub value: String,
    pub label: String,
    pub ratio: Option<f64>,
}

#[derive(Default)]
pub struct Model {
    /// Identity of what is drawn.
    pub key: String,
    /// "Paper", "Researcher", "Field".
    pub kind_words: String,
    pub detail: Option<String>,
    pub title: String,
    pub lines: Vec<String>,
    /// The researcher's measured r-index.
    pub r_index: Option<String>,
    pub measure: Option<Measure>,
    /// Footer path, without the origin.
    pub path: Option<String>,
}

fn html(m: &Model) -> String {
    let mut title = truncate(&card_text(&m.title), 150);
    if title.is_empty() {
        title = "RMH Research".to_owned();
    }
    let lines: Vec<String> =
        m.lines.iter().map(|line| truncate(&card_text(line), 140)).filter(|line| !line.is_empty()).collect();
    let has_rows = !lines.is_empty() || m.r_index.is_some() || m.measure.is_some();
    let height = if has_rows { 214.0 } else { 270.0 };
    let size = fit_text(&title, W - PAD_X * 2.0, height, &[76.0, 66.0, 58.0, 50.0, 44.0, 38.0], 1.1, 0.49);
    let footer = format!("rmhstudios.com{}", m.path.as_deref().unwrap_or(""));

    let kind = match m.detail.as_deref().filter(|detail| !detail.is_empty()) {
        Some(detail) => format!("{} · {}", m.kind_words, truncate(&card_text(detail), 60)),
        None => m.kind_words.clone(),
    };
    let mut middle = span(&format!("display:flex;font-size:24px;color:{INK2};margin-bottom:14px"), &kind);
    middle += &div(&format!("display:flex;height:{RULE}px;background:{INK}"), "");
    middle += &div(
        "display:flex;padding-top:22px;padding-bottom:6px",
        &span(&format!("display:flex;font-size:{size}px;font-weight:600;line-height:1.1;letter-spacing:-1px"), &title),
    );
    for (i, line) in lines.iter().enumerate() {
        middle += &div(
            &format!("display:flex;margin-top:{}px", if i == 0 { 8 } else { 2 }),
            &span(&format!("display:flex;font-size:26px;line-height:1.35;color:{INK2}"), line),
        );
    }
    if let Some(value) = &m.r_index {
        let row = span(&format!("display:flex;color:{INK2}"), "r-index")
            + &span("display:flex;margin-left:12px;font-weight:600", value);
        middle += &div(
            "display:flex;margin-top:14px",
            &format!("<span style=\"display:flex;align-items:baseline;font-size:34px;color:{INK}\">{row}</span>"),
        );
    }
    if let Some(measure) = &m.measure {
        let mut row = String::new();
        if let Some(ratio) = measure.ratio {
            let length = (MEASURE_MAX * ratio.clamp(0.0, 1.0)).round().max(6.0);
            row += &div(&format!("display:flex;width:{length}px;height:6px;background:{INK};margin-right:22px"), "");
        }
        row += &span("display:flex;font-size:40px;font-weight:600;letter-spacing:-0.5px", &measure.value);
        row += &span(&format!("display:flex;margin-left:12px;font-size:24px;color:{INK2}"), &measure.label);
        middle += &div("display:flex;align-items:center;margin-top:28px", &row);
    }
    let children = span("display:flex;font-size:28px;font-weight:600;letter-spacing:-0.3px", "RMH Research")
        + &div("display:flex;flex-direction:column;flex-grow:1;justify-content:center", &middle)
        + &div(
            &format!("display:flex;border-top:1px solid {HAIR};padding-top:16px"),
            &format!("<span style=\"display:flex;font-size:20px;color:{INK3}\">{}</span>", esc(&truncate(&footer, 90))),
        );
    div(
        &format!(
            "display:flex;flex-direction:column;width:{W}px;height:{H}px;background:{GROUND};color:{INK};font-family:{}, {};padding:{PAD_Y}px {PAD_X}px",
            family::LITERATA,
            family::OTHERS
        ),
        &children,
    )
}

/// Draws a card, at most once at a time and once a day.
pub async fn draw(env: &Arc<Env>, m: Model) -> Result<Bytes, Undrawn> {
    let key = format!("research:rr-2:{}", m.key);
    env.kept(key, KEEP, async { env.draw(html(&m), Size::new(W as u32, H as u32)).await }).await
}

pub async fn card(
    env: &Arc<Env>,
    key: &str,
    kind_words: &str,
    title: &str,
    lines: &[String],
    path: &str,
) -> Result<Bytes, Undrawn> {
    let model = Model {
        key: key.to_owned(),
        kind_words: kind_words.to_owned(),
        title: title.to_owned(),
        lines: lines.to_vec(),
        path: Some(path.to_owned()),
        ..Model::default()
    };
    draw(env, model).await
}
