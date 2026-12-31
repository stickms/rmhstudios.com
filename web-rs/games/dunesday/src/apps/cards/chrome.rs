//! The Windows 7 menu under a menu bar, and how much room a window leaves for a table.

use kit::Html;
use maud::html;

use crate::engine::os::{Snap, Win};
use crate::ui::desk::Desk;

/// A line of a menu; `then` None is a separator.
#[derive(Default)]
pub struct Line {
    pub label: String,
    /// The message, as `At::act` writes it.
    pub then: Option<String>,
    pub hint: &'static str,
    pub checked: Option<bool>,
    pub disabled: bool,
    pub bold: bool,
}

impl Line {
    pub fn new(label: &str, then: String) -> Self {
        Self { label: label.to_owned(), then: Some(then), ..Self::default() }
    }
    pub fn separator() -> Self {
        Self::default()
    }
}

/// The next line the keyboard may stand on.
pub fn step(lines: &[Line], at: usize, key: &str) -> usize {
    let all: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].then.is_some() && !lines[i].disabled).collect();
    let Some(&first) = all.first() else { return 0 };
    let here = all.iter().position(|&i| i == at).unwrap_or(0);
    match key {
        "arrowdown" => all[(here + 1) % all.len()],
        "arrowup" => all[(here + all.len() - 1) % all.len()],
        "end" => all[all.len() - 1],
        _ => first,
    }
}

/// Under its button, which stands with it in a box of `position:relative`. `keys` is the message for its keys, with
/// `"$key"`.
pub fn menu(label: &str, lines: &[Line], at: usize, keys: String) -> Html {
    html! {
        div class="ds ds-menu7" data-key="menu" role="menu" aria-label=(label)
            style="position:absolute;left:0;top:100%;z-index:2600;white-space:nowrap"
            data-listen="escape tab arrowup arrowdown home end" data-keydown=(keys) {
            @for (i, line) in lines.iter().enumerate() {
                @if let Some(then) = &line.then {
                    button type="button" role=(if line.checked.is_some() { "menuitemcheckbox" } else { "menuitem" })
                        aria-checked=[line.checked.map(|c| if c { "true" } else { "false" })]
                        aria-disabled=[line.disabled.then_some("true")]
                        tabindex=(if i == at { "0" } else { "-1" })
                        class={ (if line.bold { "ds-menu7-item ds-menu7-item--bold" } else { "ds-menu7-item" }) }
                        data-do=(then) {
                        span class="ds-menu7-icon" aria-hidden="true" { @if line.checked == Some(true) { "✓" } }
                        span class="ds-menu7-label" { (line.label) }
                        @if !line.hint.is_empty() { span class="ds-menu7-hint" { (line.hint) } }
                    }
                } @else {
                    div role="separator" class="ds-menu7-sep" {}
                }
            }
        }
    }
}

/// What lies behind an open menu: a press on it closes the menu.
pub fn backdrop(close: String) -> Html {
    html! { div data-key="backdrop" aria-hidden="true" style="position:fixed;inset:0;z-index:2500" data-do=(close) {} }
}

/// The room for what fills an app between its bars. It is reckoned from the window's size, and set right by what the
/// browser says once the table is on the page.
#[derive(Default)]
pub struct Room {
    off: (f64, f64),
}

/// The inside of a window's body, from `os.css`: the frame, the title bar and the body's border.
fn body(desk: &Desk, win: &Win) -> (f64, f64) {
    let head = if desk.compact() { 42.0 } else { 30.0 };
    let tall = desk.desk_height();
    if desk.compact() || win.max || win.snap == Some(Snap::Max) {
        return (desk.width, tall - head - 1.0);
    }
    match win.snap {
        Some(_) => (desk.width / 2.0 - 16.0, tall - 39.0),
        None => (win.rect.w - 16.0, win.rect.h - 39.0),
    }
}

impl Room {
    /// `bars` is the height of what is above and below.
    pub fn size(&self, desk: &Desk, win: &Win, bars: f64) -> (f64, f64) {
        let (w, h) = body(desk, win);
        ((w + self.off.0).max(0.0), (h - bars + self.off.1).max(0.0))
    }

    /// Takes the true size of `part` of the window, where there is a browser to ask.
    pub fn measure(&mut self, desk: &Desk, id: u32, bars: f64, part: &str) {
        let (Some(win), Some((w, h))) = (desk.os.win(id), size_of(id, part)) else { return };
        let (bw, bh) = body(desk, win);
        self.off = (w - bw, h - (bh - bars));
    }
}

fn size_of(window: u32, part: &str) -> Option<(f64, f64)> {
    #[cfg(target_arch = "wasm32")]
    {
        let selector = format!("[data-key=\"w{window}\"] {part}");
        let found = kit::browser::document().query_selector(&selector).ok()??;
        let (w, h) = (found.client_width(), found.client_height());
        (w > 0 && h > 0).then(|| (w.into(), h.into()))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (window, part);
        None
    }
}
