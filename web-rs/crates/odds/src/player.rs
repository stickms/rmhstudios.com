//! `components/replays/GameReplayPlayer.tsx`'s stage, as html: the server draws the first move, the browser the rest.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Deserialize, Serialize, Clone)]
pub struct Shape {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub rows: usize,
    #[serde(default)]
    pub cols: usize,
    #[serde(default)]
    pub size: usize,
    #[serde(default)]
    pub mask: Vec<Vec<bool>>,
}

impl Shape {
    /// `isActiveCell`.
    fn active(&self, r: usize, c: usize) -> bool {
        match self.kind.as_str() {
            "custom" => self.mask.get(r).and_then(|row| row.get(c)).copied().unwrap_or(false),
            "rect" => r < self.rows && c < self.cols,
            _ => r < self.size && c <= r,
        }
    }
}

/// The board a Lights Out seed gives. The app builds it (`/api/replays/$id/view`).
#[derive(Deserialize, Serialize, Clone)]
pub struct Board {
    pub grid: Vec<Vec<bool>>,
    pub shape: Shape,
}

/// `toggleCellInGrid`.
fn toggle(grid: &mut [Vec<bool>], r: i64, c: i64, shape: &Shape) {
    let mut flip = |r: i64, c: i64| {
        let (Ok(r), Ok(c)) = (usize::try_from(r), usize::try_from(c)) else { return };
        if let Some(cell) = grid.get_mut(r).and_then(|row| row.get_mut(c)) {
            *cell = !*cell;
        }
    };
    if shape.kind == "triangle" {
        let size = i64::try_from(shape.size).unwrap_or(0);
        flip(r, c);
        if r > 0 && c > 0 {
            flip(r - 1, c - 1);
        }
        if r > 0 && c < r {
            flip(r - 1, c);
        }
        if c > 0 {
            flip(r, c - 1);
        }
        if c < r {
            flip(r, c + 1);
        }
        if r + 1 < size {
            flip(r + 1, c);
            if c < r + 1 {
                flip(r + 1, c + 1);
            }
        }
        return;
    }
    for (dr, dc) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
        let (r, c) = (r + dr, c + dc);
        let on_board = usize::try_from(r).ok().zip(usize::try_from(c).ok()).is_some_and(|(r, c)| shape.active(r, c));
        if on_board {
            flip(r, c);
        }
    }
}

fn pair(input: &Value) -> Option<(i64, i64)> {
    Some((input.get(0)?.as_i64()?, input.get(1)?.as_i64()?))
}

/// The board after `step` moves.
pub fn after(board: &Board, inputs: &[Value], step: usize) -> Vec<Vec<bool>> {
    let mut grid = board.grid.clone();
    for (r, c) in inputs.iter().take(step).filter_map(pair) {
        toggle(&mut grid, r, c, &board.shape);
    }
    grid
}

/// The stage's words.
pub struct Words {
    pub empty: String,
    pub unrenderable: String,
    pub board: String,
    pub timeline: String,
}

fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A value as JavaScript's `String` writes it.
fn said(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(list) => list.iter().map(said).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_owned(),
        other => other.to_string(),
    }
}

fn describe(event: &Value) -> String {
    match event {
        Value::Array(list) => ["[", &list.iter().map(said).collect::<Vec<_>>().join(", "), "]"].concat(),
        Value::Object(_) => event.to_string().chars().take(60).collect(),
        Value::Null => "null".to_owned(),
        other => said(other),
    }
}

/// What the stage holds at `step`. `rendered` is the game drawing its own board (Lights Out on its current version).
pub fn stage(inputs: &[Value], rendered: bool, board: Option<&Board>, step: usize, words: &Words) -> String {
    if inputs.is_empty() {
        return format!(r#"<p class="text-sm text-site-text-muted">{}</p>"#, esc(&words.empty));
    }
    if rendered {
        let Some(board) = board else {
            return format!(r#"<p class="text-sm text-site-text-muted">{}</p>"#, esc(&words.unrenderable));
        };
        let current = (step > 0 && step <= inputs.len()).then(|| pair(&inputs[step - 1])).flatten();
        let mut html = format!(
            r#"<div class="flex flex-col items-center gap-1.5" data-jelly-zone="playfield" aria-label="{}">"#,
            esc(&words.board)
        );
        for (r, row) in after(board, inputs, step).iter().enumerate() {
            html.push_str(r#"<div class="flex gap-1.5">"#);
            for (c, on) in row.iter().enumerate() {
                if !board.shape.active(r, c) {
                    html.push_str(r#"<div class="h-9 w-9" aria-hidden="true"></div>"#);
                    continue;
                }
                let here = current == Some((r as i64, c as i64));
                html.push_str(r#"<div class="h-9 w-9 rounded-site-sm border transition-colors "#);
                html.push_str(if *on {
                    "border-site-accent bg-site-accent/80 shadow-[0_0_10px_var(--site-accent)]"
                } else {
                    "border-site-border bg-site-bg"
                });
                if here {
                    html.push_str(" ring-2 ring-site-accent ring-offset-2 ring-offset-site-surface");
                }
                html.push_str(r#""></div>"#);
            }
            html.push_str("</div>");
        }
        html.push_str("</div>");
        return html;
    }
    let start = step.saturating_sub(6).min(inputs.len());
    let end = inputs.len().min(start + 12);
    let mut html = format!(
        r#"<div class="flex w-full max-w-md flex-col gap-2"><p class="text-center text-xs uppercase tracking-wide text-site-text-muted">{}</p><ol class="flex flex-col gap-1">"#,
        esc(&words.timeline)
    );
    for (index, event) in inputs.iter().enumerate().take(end).skip(start) {
        let look = if index + 1 == step {
            "border-site-accent bg-site-accent/10 text-site-text"
        } else if index < step {
            "text-site-text-muted"
        } else {
            "border-site-border/50 bg-transparent text-site-text-muted"
        };
        let number = index + 1;
        let described = esc(&describe(event));
        html.push_str(&format!(
            r#"<li class="flex items-center gap-2 px-3 py-1.5 font-mono text-xs {look}"><span class="w-8 shrink-0 text-site-text-muted">#{number}</span><span class="truncate">{described}</span></li>"#
        ));
    }
    html.push_str("</ol></div>");
    html
}

/// `baseCadence`: the run spread over its length, neither a blur nor a slideshow.
#[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
pub fn cadence(duration_ms: i64, total: usize) -> f64 {
    if duration_ms > 0 && total > 0 {
        ((duration_ms as f64 / total as f64) + 0.5).floor().clamp(120.0, 1500.0)
    } else {
        500.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_toggles_what_the_game_toggles() {
        let rect = Board {
            grid: vec![vec![false; 3]; 3],
            shape: Shape { kind: "rect".into(), rows: 3, cols: 3, size: 0, mask: vec![] },
        };
        let lit = after(&rect, &[serde_json::json!([0, 1])], 1);
        assert_eq!(lit, vec![vec![true, true, true], vec![false, true, false], vec![false; 3]]);
        let triangle = Board {
            grid: (1..=3).map(|n| vec![false; n]).collect(),
            shape: Shape { kind: "triangle".into(), rows: 0, cols: 0, size: 3, mask: vec![] },
        };
        let lit = after(&triangle, &[serde_json::json!([1, 0])], 1);
        assert_eq!(lit, vec![vec![true], vec![true, true], vec![true, true, false]]);
        assert_eq!((cadence(60_000, 10), cadence(100, 10), cadence(0, 10)), (1500.0, 120.0, 500.0));
    }
}
