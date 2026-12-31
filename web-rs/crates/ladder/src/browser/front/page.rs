use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use site_ui::browser::dom::{self, on};
use site_ui::browser::{motion, visible};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    Element, Event, HtmlDetailsElement, HtmlElement, IntersectionObserver, IntersectionObserverEntry,
    IntersectionObserverInit, KeyboardEvent, SvgGeometryElement,
};

pub(super) fn attach() {
    let Some(page) = document().document_element() else { return };
    if let Some(next) = dom::find::<Element>(&page, ".lxb-next[data-next]") {
        countdown(next);
    }
    if let Some(board) = dom::find::<Element>(&page, "[data-board]") {
        board_flip(board);
    }
    if let Some(record) = dom::find::<Element>(&page, "[data-specimen]") {
        specimen(&page, record);
    }
    if let Some(topo) = dom::find::<Element>(&page, "[data-topo]") {
        climb(topo);
    }
    if let Some(exam) = dom::find::<Element>(&page, "[data-exam]") {
        exam_paper(exam);
    }
}

fn frame(run: impl FnOnce(f64) + 'static) {
    let run = Closure::once_into_js(run);
    let _ = window().request_animation_frame(run.unchecked_ref());
}

fn now_ms() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

/// Calls `run` with every entry that has come into view.
fn watch(
    margin: &str,
    threshold: f64,
    targets: &[Element],
    mut run: impl FnMut(Element, &IntersectionObserver) + 'static,
) {
    let seen = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        move |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    run(entry.target(), &observer);
                }
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin(margin);
    options.set_threshold(&threshold.into());
    let Ok(observer) = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    for target in targets {
        observer.observe(target);
    }
}

// The countdown: whole hours and minutes to 11:00 or 23:00 UTC, rounded up (`next-run.ts`).

fn until_next_run(now: f64) -> (u32, u32) {
    let day = 86_400_000.0;
    let midnight = (now / day).floor() * day;
    let next = [11.0, 23.0, 35.0]
        .into_iter()
        .map(|hour| midnight + hour * 3_600_000.0)
        .find(|at| *at > now)
        .unwrap_or(midnight + day);
    let minutes = ((next - now) / 60_000.0).ceil().max(0.0) as u32;
    (minutes / 60, minutes % 60)
}

fn countdown(place: Element) {
    let ticks = Rc::new(Cell::new(0_u32));
    let timer = Rc::new(Cell::new(None::<TimeoutHandle>));
    tick(place.clone(), ticks.clone(), timer.clone());
    std::mem::forget(on(&document(), "visibilitychange", move |_: Event| {
        if let Some(timer) = timer.take() {
            timer.clear();
        }
        if visible() {
            tick(place.clone(), ticks.clone(), timer.clone());
        }
    }));
}

fn tick(place: Element, ticks: Rc<Cell<u32>>, timer: Rc<Cell<Option<TimeoutHandle>>>) {
    let now = js_sys::Date::now();
    let (hours, minutes) = until_next_run(now);
    let text = format!("{hours:02}:{minutes:02}");
    ticks.set(ticks.get() + 1);
    let animate = ticks.get() > 1 && !motion::motion_still();
    if let Some(tiles) = dom::find::<Element>(&place, ".lxb-next__tiles") {
        let before: Vec<String> =
            dom::all::<Element>(&tiles, "span").iter().map(|s| s.text_content().unwrap_or_default()).collect();
        let html: String = text
            .chars()
            .enumerate()
            .map(|(i, c)| {
                let changed = before.get(i).is_none_or(|b| b.as_str() != c.to_string());
                let class = if c == ':' { "lxb-colon" } else { "lxb-fl lxb-fl--xl" };
                let mark = if animate && changed && c != ':' { r#" data-in="""# } else { "" };
                format!(r#"<span class="{class}"{mark}>{c}</span>"#)
            })
            .collect();
        tiles.set_inner_html(&html);
    }
    if let Some(said) = dom::find::<Element>(&place, ".sr-only") {
        let label = place.get_attribute("data-next").unwrap_or_default();
        said.set_text_content(Some(&format!("{label}: {hours:02} hours {minutes:02} minutes")));
    }
    let wait = 60_000.0 - (now % 60_000.0) + 50.0;
    let again = timer.clone();
    let next = set_timeout_with_handle(move || tick(place, ticks, again), Duration::from_millis(wait as u64));
    timer.set(next.ok());
}

// The board shuffles once, the first time it is in view (`flap.tsx`).

struct Turn {
    tile: Element,
    last: String,
    start: f64,
    ticks: Option<u32>,
    pool: &'static [u8],
}

const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";

fn board_flip(board: Element) {
    if motion::motion_still() {
        return;
    }
    let root = board.clone();
    watch("0px", 0.15, &[board], move |_, observer| {
        observer.disconnect();
        let mut plan = Vec::new();
        for (r, row) in dom::all::<Element>(&root, "[data-flip-row]").iter().enumerate() {
            for (k, tile) in dom::all::<Element>(row, ".lxb-fl:not([data-blank])").into_iter().enumerate() {
                let last = tile.text_content().unwrap_or_default();
                if !last.chars().any(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
                    continue;
                }
                let pool = if last.chars().any(|c| c.is_ascii_digit()) { DIGITS } else { LETTERS };
                plan.push(Turn {
                    tile,
                    last,
                    start: (r * 40 + k * 12) as f64,
                    ticks: Some(3 + ((r + k) % 4) as u32),
                    pool,
                });
            }
        }
        shuffle(plan, now_ms());
    });
}

fn shuffle(mut plan: Vec<Turn>, began: f64) {
    frame(move |now| {
        let t = now - began;
        let mut left = 0;
        for turn in &mut plan {
            let Some(ticks) = turn.ticks else { continue };
            left += 1;
            if t < turn.start {
                continue;
            }
            let step = ((t - turn.start) / 55.0).floor() as u32;
            if step >= ticks {
                turn.tile.set_text_content(Some(&turn.last));
                let _ = turn.tile.remove_attribute("data-turn");
                turn.ticks = None;
                left -= 1;
            } else {
                let at = (js_sys::Math::random() * turn.pool.len() as f64) as usize;
                let glyph = char::from(turn.pool[at.min(turn.pool.len() - 1)]);
                turn.tile.set_text_content(Some(&glyph.to_string()));
                let _ = turn.tile.set_attribute("data-turn", if step.is_multiple_of(2) { "0" } else { "1" });
            }
        }
        if left > 0 && visible() {
            shuffle(plan, began);
        } else {
            for turn in &plan {
                if turn.ticks.is_some() {
                    turn.tile.set_text_content(Some(&turn.last));
                }
            }
        }
    });
}

// The specimen follows the observation nearest the middle of the screen (`Specimen.tsx`).

fn specimen(page: &Element, record: Element) {
    let items = dom::all::<Element>(page, "[data-ob]");
    let shown = Rc::new(Cell::new(100.0_f64));
    let run = Rc::new(Cell::new(0_u32));
    let apply = {
        let items = items.clone();
        let record = record.clone();
        move |step: usize| examine(&record, &items, step, &shown, &run)
    };
    apply(1);
    watch("-38% 0px -57% 0px", 0.0, &items, move |item, _| {
        if let Some(step) = item.get_attribute("data-ob").and_then(|s| s.parse().ok()) {
            apply(step);
        }
    });
}

fn examine(record: &Element, items: &[Element], step: usize, shown: &Rc<Cell<f64>>, run: &Rc<Cell<u32>>) {
    let step = step.clamp(1, 7);
    let _ = record.set_attribute("data-step", &step.to_string());
    let _ = record.set_attribute("data-live", "");
    for (i, item) in items.iter().enumerate() {
        dom::set_attr(item, "data-active", (i + 1 == step).then_some(""));
    }
    let pane = match step {
        1..=3 => "gauge",
        4 => "rank",
        5 => "stamps",
        _ => "alert",
    };
    if let Some(n) = dom::find::<Element>(record, ".lxh-step__n") {
        n.set_text_content(Some(&format!("{step}/7")));
    }
    let names = dom::find::<web_sys::HtmlTemplateElement>(record, "template[data-names]");
    let name = names.and_then(|t| t.content().children().item(step as u32 - 1)).and_then(|n| n.text_content());
    if let Some(place) = dom::find::<Element>(record, ".lxh-step__name") {
        place.set_text_content(name.as_deref());
    }
    if let Some(score) = dom::find::<Element>(record, ".lxh-score") {
        let _ = score.set_attribute("aria-hidden", if pane == "gauge" || pane == "rank" { "false" } else { "true" });
    }
    if let Some(panes) = dom::find::<Element>(record, ".lxh-panes") {
        let _ = panes.set_attribute("data-pane", pane);
    }
    for name in ["gauge", "rank", "stamps", "alert"] {
        if let Some(part) = dom::find::<Element>(record, &format!(".lxh-pane--{name}")) {
            let _ = part.set_attribute("aria-hidden", if name == pane { "false" } else { "true" });
        }
    }
    for list in [".lxh-pane--gauge .lxh-seg", ".lxh-pane--gauge .lxh-legend li"] {
        for (i, mark) in dom::all::<Element>(record, list).iter().enumerate() {
            let level = if step >= 3 {
                "2"
            } else if i == 0 {
                "1"
            } else {
                "0"
            };
            let _ = mark.set_attribute("data-mark", level);
        }
    }
    let slip = if step == 6 { "alert" } else { "review" };
    let template = dom::find::<web_sys::HtmlTemplateElement>(record, &format!("template[data-slip={slip}]"));
    if let (Some(template), Some(place)) = (template, dom::find::<Element>(record, ".lxh-pane--alert")) {
        place.set_inner_html(&template.inner_html());
    }
    count_to(record.clone(), if step <= 2 { 40.0 } else { 100.0 }, shown.clone(), run.clone());
}

fn say_score(record: &Element, value: f64) {
    if let Some(score) = dom::find::<Element>(record, ".lxh-score b") {
        score.set_text_content(Some(&dom::number(value)));
    }
    if let Some(verdict) = dom::find::<Element>(record, ".lxh-verdict span") {
        dom::set_attr(&verdict, "data-on", (value >= 85.0).then_some(""));
    }
}

fn count_to(record: Element, target: f64, shown: Rc<Cell<f64>>, run: Rc<Cell<u32>>) {
    run.set(run.get() + 1);
    if motion::motion_still() {
        shown.set(target);
        say_score(&record, target);
        return;
    }
    count_frame(record, shown.get(), target, now_ms(), shown, run.clone(), run.get());
}

fn count_frame(
    record: Element,
    from: f64,
    target: f64,
    began: f64,
    shown: Rc<Cell<f64>>,
    run: Rc<Cell<u32>>,
    mine: u32,
) {
    frame(move |now| {
        if run.get() != mine {
            return;
        }
        let k = ((now - began) / 700.0).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - k).powi(3);
        let done = k >= 1.0 || !visible();
        let value = if done { target } else { (from + (target - from) * eased + 0.5).floor() };
        shown.set(value);
        say_score(&record, value);
        if !done {
            count_frame(record, from, target, began, shown, run, mine);
        }
    });
}

// The topo: the marker stands on the pitch crossing the middle of the screen (`RungsPage.tsx`).

struct Climb {
    topo: Element,
    at: Cell<f64>,
    run: Cell<u32>,
}

fn climb(topo: Element) {
    let pitches = dom::all::<Element>(&topo, "[data-pitch]");
    let climb = Rc::new(Climb { topo: topo.clone(), at: Cell::new(0.0), run: Cell::new(0) });
    let held = climb.clone();
    watch("-45% 0px -45% 0px", 0.0, &pitches, move |pitch, _| {
        if let Some(active) = pitch.get_attribute("data-pitch").and_then(|p| p.parse().ok()) {
            stand(&held, active);
        }
    });
    // Arrow keys step between the pitches' tool links.
    let root = topo.clone();
    std::mem::forget(on(&topo, "keydown", move |event: Event| {
        let key: KeyboardEvent = event.clone().unchecked_into();
        let by: isize = match key.key().as_str() {
            "ArrowDown" => 1,
            "ArrowUp" => -1,
            _ => return,
        };
        let links = dom::all::<Element>(&root, "[data-tool]");
        let focused = document().active_element();
        let Some(at) = links.iter().position(|l| Some(l) == focused.as_ref()) else { return };
        let Some(next) = at.checked_add_signed(by).and_then(|i| links.get(i)) else { return };
        event.prevent_default();
        dom::focus(next);
    }));
}

fn stand(climb: &Rc<Climb>, active: usize) {
    let topo = &climb.topo;
    for (i, pitch) in dom::all::<Element>(topo, "[data-pitch]").iter().enumerate() {
        dom::set_attr(pitch, "data-active", (i == active).then_some(""));
    }
    for (i, rope) in dom::all::<Element>(topo, "[data-rope]").iter().enumerate() {
        dom::set_attr(rope, "data-done", (i < active).then_some(""));
    }
    let state = |i: usize| {
        if i < active {
            "done"
        } else if i == active {
            "here"
        } else {
            "ahead"
        }
    };
    for list in [".lxr-station", ".lxr-strip__dots li"] {
        for (i, item) in dom::all::<Element>(topo, list).iter().enumerate() {
            let _ = item.set_attribute("data-state", state(i));
        }
    }
    if let Some(n) = dom::find::<Element>(topo, ".lxr-strip__n") {
        n.set_text_content(Some(&(active + 1).to_string()));
    }
    let name = dom::all::<Element>(topo, ".lxr-strip__dots li").get(active).and_then(|d| d.get_attribute("data-name"));
    if let Some(place) = dom::find::<Element>(topo, ".lxr-strip__name") {
        place.set_text_content(name.as_deref());
    }
    climb.run.set(climb.run.get() + 1);
    let target = active as f64;
    if motion::motion_still() {
        climb.at.set(target);
        place_marker(topo, target);
        return;
    }
    ride(climb.clone(), climb.at.get(), target, now_ms(), climb.run.get());
}

fn ride(climb: Rc<Climb>, from: f64, target: f64, began: f64, mine: u32) {
    frame(move |now| {
        if climb.run.get() != mine {
            return;
        }
        let k = ((now - began) / 600.0).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - k).powi(4);
        let done = k >= 1.0 || !visible();
        let at = if done { target } else { from + (target - from) * eased };
        climb.at.set(at);
        place_marker(&climb.topo, at);
        if !done {
            ride(climb, from, target, began, mine);
        }
    });
}

fn place_marker(topo: &Element, at: f64) {
    let ropes = dom::all::<SvgGeometryElement>(topo, ".lxr-rope");
    let i = (at.floor().max(0.0) as usize).min(ropes.len().saturating_sub(1));
    let (Some(rope), Some(marker)) = (ropes.get(i), dom::find::<Element>(topo, ".lxr-marker")) else { return };
    let along = (at - i as f64).clamp(0.0, 1.0) as f32;
    let Ok(point) = rope.get_point_at_length(rope.get_total_length() * along) else { return };
    let spot = format!(
        "translate({} {})",
        dom::number((f64::from(point.x()) * 10.0).round() / 10.0),
        dom::number((f64::from(point.y()) * 10.0).round() / 10.0)
    );
    let _ = marker.set_attribute("transform", &spot);
}

// The exam: what has been opened is read, and printing opens every answer (`FaqPage.tsx`).

fn exam_paper(exam: Element) {
    let read: Rc<RefCell<HashSet<String>>> = Rc::default();
    for question in dom::all::<HtmlDetailsElement>(&exam, "details") {
        let (held, read, own) = (exam.clone(), read.clone(), question.clone());
        std::mem::forget(on(&question, "toggle", move |_: Event| {
            if own.open() && read.borrow_mut().insert(own.id()) {
                tally(&held, &read.borrow());
            }
        }));
    }
    let printed: Rc<RefCell<Vec<HtmlDetailsElement>>> = Rc::default();
    let (held, opened) = (exam.clone(), printed.clone());
    let _ = window_event_listener_untyped("beforeprint", move |_| {
        for question in dom::all::<HtmlDetailsElement>(&held, "details:not([open])") {
            question.set_open(true);
            opened.borrow_mut().push(question);
        }
    });
    let _ = window_event_listener_untyped("afterprint", move |_| {
        for question in printed.borrow_mut().drain(..) {
            question.set_open(false);
        }
    });
}

fn tally(exam: &Element, read: &HashSet<String>) {
    let done: Vec<usize> = dom::all::<HtmlElement>(exam, ".lxq-paper")
        .iter()
        .map(|paper| dom::all::<Element>(paper, "details").iter().filter(|q| read.contains(&q.id())).count())
        .collect();
    let fill = |place: &Element, done: usize| {
        let total = place.get_attribute("data-total").unwrap_or_default();
        let template = place.get_attribute("data-tpl").unwrap_or_default();
        place.set_text_content(Some(&template.replace("{{done}}", &done.to_string()).replace("{{total}}", &total)));
    };
    for (place, done) in dom::all::<Element>(exam, ".lxq-tally").iter().zip(&done) {
        fill(place, *done);
    }
    for (place, done) in dom::all::<Element>(exam, ".lxq-slip__n").iter().zip(&done) {
        let total = place.get_attribute("data-total").unwrap_or_default();
        place.set_text_content(Some(&format!("{done}/{total}")));
    }
    if let Some(foot) = dom::find::<Element>(exam, ".lxq-slip__foot") {
        fill(&foot, read.len());
    }
}
