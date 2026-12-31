//! What the marathon's windows share: the Windows 7 group (`AeroWindow` inside a window), the progress bar, the
//! segmented control, plan days written out (`format.ts`) and an entry's name (`useEntryLabel`).

use kit::{Html, T};
use maud::html;

use crate::engine::date;
use crate::engine::schedule::PlanEntry;
use crate::engine::state::Entry;
use crate::ui::app::Ctx;
use crate::ui::dom;
use crate::ui::msg::Msg as Desktop;

pub type Format = &'static [(&'static str, &'static str)];

pub const LONG: Format = &[("weekday", "long"), ("month", "long"), ("day", "numeric")];
pub const SHORT: Format = &[("weekday", "short"), ("month", "short"), ("day", "numeric")];

/// `fmtDay`: the day as written in UTC, so that it is the same day everywhere.
pub fn fmt_day(day: &str, format: Format) -> String {
    let mut all = vec![("timeZone", "UTC")];
    all.extend_from_slice(format);
    dom::date_text(date::parse(day) as f64 * 86_400_000.0, &all)
}

pub fn group(
    id: &str,
    title: &str,
    icon: Option<Html>,
    extra: Option<Html>,
    class: &str,
    style: Option<&str>,
    body: Html,
) -> Html {
    html! {
        section class="ds-group7" aria-labelledby=(id) {
            div class="ds-group7-head" {
                @if let Some(icon) = icon { (icon) }
                h2 id=(id) { (title) }
                @if let Some(extra) = extra { (extra) }
            }
            div class={ "ds-group7-body " (class) } style=[style] { (body) }
        }
    }
}

/// `Win7Progress`. `tone` is `""`, `paused` or `error`; no `label` for a bar that only decorates.
pub fn progress(value: f64, label: Option<&str>, tone: &str, shine: bool, class: &str) -> Html {
    let pct = crate::engine::round(value.clamp(0.0, 1.0) * 100.0) as u32;
    let shine = if shine && pct > 0 && pct < 100 { "animate " } else { "" };
    html! {
        span class={ "win7 ds-w7-progress " (class) } aria-hidden=[label.is_none().then_some("true")] {
            span role="progressbar" aria-label=[label] aria-valuemin="0" aria-valuemax="100" aria-valuenow=(pct)
                class={ (shine) (tone) } {
                span style={ "width:" (pct) "%" } {}
            }
        }
    }
}

pub struct Choice {
    pub label: String,
    pub on: bool,
    /// The message of a press, and of an arrow key on it (with `"$key"`).
    pub press: String,
    pub arrow: String,
}

/// A `radiogroup`. `name` is what `data-seg` says, to put the keyboard back on the one that is on.
pub fn segmented(label: &str, name: &str, wrap: bool, choices: &[Choice]) -> Html {
    html! {
        div role="radiogroup" aria-label=(label) data-seg=(name) class=(if wrap { "ds-seg ds-seg--wrap" } else { "ds-seg" }) {
            @for c in choices {
                button type="button" role="radio" aria-checked=(if c.on { "true" } else { "false" })
                    tabindex=(if c.on { "0" } else { "-1" }) data-do=(c.press)
                    data-listen="arrowright arrowdown arrowleft arrowup" data-keydown=(c.arrow) { (c.label) }
            }
        }
    }
}

/// The choice an arrow key goes to.
pub fn step(at: usize, len: usize, key: &str) -> usize {
    let by = if key == "arrowright" || key == "arrowdown" { 1 } else { len.saturating_sub(1) };
    (at + by) % len.max(1)
}

pub fn find<'a>(titles: &'a [Entry], id: &str) -> Option<&'a Entry> {
    titles.iter().find(|x| x.id == id)
}

pub fn label(t: T, titles: &[Entry], entry: &PlanEntry) -> String {
    let title = find(titles, &entry.title_id).map_or(entry.title_id.as_str(), |x| x.title.as_str());
    if let Some([a, b]) = entry.episodes {
        return if a == b {
            t.with("entry-ep", "{{title}} · Ep {{a}}", &[("title", &title), ("a", &a)]).into_owned()
        } else {
            t.with("entry-eps", "{{title}} · Ep {{a}}–{{b}}", &[("title", &title), ("a", &a), ("b", &b)]).into_owned()
        };
    }
    match entry.part {
        Some([a, b]) => t
            .with("entry-part", "{{title}} · Part {{a}} of {{b}}", &[("title", &title), ("a", &a), ("b", &b)])
            .into_owned(),
        None => title.to_owned(),
    }
}

/// A balloon by the clock, where the React page has a toast.
pub fn toast<M: 'static>(ctx: &mut Ctx<M>, text: &str) {
    ctx.notify("Dunesday".to_owned(), text.to_owned());
}

/// Onto the clipboard, and the app hears whether it got there.
pub fn copy_then<M: 'static>(ctx: &mut Ctx<M>, text: &str, then: impl FnOnce(bool) -> M + 'static) {
    let (win, wrap) = (ctx.win, ctx.wrap);
    ctx.cx.copy_then(text, move |done| Desktop::App(win, wrap(then(done))));
}
