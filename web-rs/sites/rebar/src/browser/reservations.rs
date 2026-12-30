//! The reservation book, opened (`BookingLedger.tsx`): the open month's nights with seats left, the entry form, the
//! booking and its refusals, and a signed-in guest's own tables with their release. It speaks to the Node endpoint
//! React speaks to (`booking.contract.ts`) with the same requests; the server decides everything. Words come from the
//! `data-` attributes `pages/reservations.rs` writes; everything from an answer goes in as text.

#[allow(dead_code)]
#[path = "../data/hours.rs"]
mod hours;

#[allow(dead_code)]
#[path = "../data/booking.rs"]
mod booking;

#[allow(dead_code)]
#[path = "../data/reservations_almanac.rs"]
mod almanac;

#[allow(dead_code)]
#[path = "../data/reservations_namnsdag.rs"]
mod namnsdag;

use std::cell::{Cell, RefCell};

use brand::{document, later, on, set_attr};
use serde_json::{Value, json};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AbortSignal, Element, HtmlInputElement, HtmlSelectElement, RequestCredentials, RequestInit, Response};

use crate::organic::{
    Jitter, Splat, Star, Wobble, jitter_polygon_css, num, rng, splat_css, starburst_css, wobble_line,
};

const PATH: &str = "/api/services/rebar-reservations";
const CONFETTI: u32 = 16;

// ── the requests ───────────────────────────────────────────────────

/// A refused or lost request.
struct Failed {
    /// The answer's status, 0 when there was none.
    status: u16,
    /// `detail.reason` of the answer's body.
    reason: Option<String>,
    retry_after: Option<f64>,
}

/// `defaultTimeoutMs` of `lib/http.ts`, by what the browser says of its connection.
fn timeout_ms() -> u32 {
    let navigator = js_sys::Reflect::get(&brand::window(), &"navigator".into()).unwrap_or_default();
    let connection = js_sys::Reflect::get(&navigator, &"connection".into()).unwrap_or_default();
    let kind = js_sys::Reflect::get(&connection, &"effectiveType".into()).ok().and_then(|v| v.as_string());
    match kind.as_deref() {
        Some("slow-2g" | "2g") => 45_000,
        Some("3g") => 25_000,
        _ => 15_000,
    }
}

async fn once(method: &str, body: Option<&str>) -> Result<Value, Failed> {
    let lost = |_: JsValue| Failed { status: 0, reason: None, retry_after: None };
    let request = RequestInit::new();
    request.set_method(method);
    request.set_credentials(RequestCredentials::Include);
    request.set_signal(Some(&AbortSignal::timeout_with_u32(timeout_ms())));
    if let Some(body) = body {
        let headers = web_sys::Headers::new().map_err(lost)?;
        headers.set("Content-Type", "application/json").map_err(lost)?;
        request.set_headers(&headers);
        request.set_body(&body.into());
    }
    let answer = JsFuture::from(brand::window().fetch_with_str_and_init(PATH, &request)).await.map_err(lost)?;
    let answer: Response = answer.unchecked_into();
    let text = match answer.text() {
        Ok(text) => JsFuture::from(text).await.ok().and_then(|text| text.as_string()),
        Err(_) => None,
    };
    let said = text.and_then(|text| serde_json::from_str::<Value>(&text).ok());
    if !answer.ok() {
        let reason = said.as_ref().and_then(|v| v["detail"]["reason"].as_str()).map(str::to_owned);
        let retry_after = answer.headers().get("Retry-After").ok().flatten().and_then(|v| v.parse().ok());
        return Err(Failed { status: answer.status(), reason, retry_after });
    }
    said.ok_or_else(|| lost(JsValue::NULL))
}

async fn sleep(ms: i32) {
    let promise = js_sys::Promise::new(&mut |done, _| {
        let _ = brand::window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
    });
    let _ = JsFuture::from(promise).await;
}

/// The book: asked once more if the first try could plausibly succeed again. Writes are never repeated.
async fn read_book() -> Result<Value, Failed> {
    match once("GET", None).await {
        Err(failed) if matches!(failed.status, 0 | 408 | 425 | 429) || failed.status >= 500 => {
            let ms = match failed.retry_after {
                Some(secs) => secs.clamp(0.0, 60.0) * 1000.0,
                None => 500.0 + js_sys::Math::random() * 500.0,
            };
            sleep(ms as i32).await;
            once("GET", None).await
        }
        answer => answer,
    }
}

// ── what it holds ──────────────────────────────────────────────────

#[derive(Clone)]
struct Table {
    id: String,
    date: String,
    seating: String,
    party: i64,
}

impl Table {
    fn read(value: &Value) -> Option<Table> {
        Some(Table {
            id: value["id"].as_str()?.to_owned(),
            date: value["serviceDate"].as_str()?.to_owned(),
            seating: value["seating"].as_str()?.to_owned(),
            party: value["partySize"].as_i64()?,
        })
    }
}

struct Night {
    date: String,
    /// (seating, seats left)
    seatings: Vec<(String, i64)>,
    li: Element,
    main: Element,
    cells: Vec<Element>,
    pen: Option<Element>,
}

struct Form {
    night: usize,
    element: Element,
    title: Element,
    submit: Element,
    face: Element,
    alert: Option<Element>,
    name: HtmlInputElement,
    email: HtmlInputElement,
    note: HtmlInputElement,
}

struct Ledger {
    root: Element,
    lang: String,
    /// The month the book has open, once it has answered.
    month: Option<String>,
    nights: Vec<Night>,
    mine: Vec<Table>,
    guests: i64,
    /// (night, seating)
    pick: Option<(usize, usize)>,
    name: String,
    email: String,
    note: String,
    sending: bool,
    booked: Option<Table>,
    error: Option<String>,
    cancelling: Vec<String>,
    form: Option<Form>,
    cols: Option<Element>,
    full_note: Option<Element>,
    alert: Option<Element>,
    tables: Option<Element>,
    done: Option<Element>,
    /// The confetti in the air: its seed and element.
    burst: Option<(u32, Element)>,
}

thread_local! {
    static LEDGER: RefCell<Option<Ledger>> = const { RefCell::new(None) };
    /// Counts the bursts thrown, so an old one's timer leaves a newer one alone.
    static THROWN: Cell<u32> = const { Cell::new(0) };
}

/// Changes the ledger, then draws what changed.
fn act(change: impl FnOnce(&mut Ledger)) {
    LEDGER.with(|cell| {
        if let Ok(mut held) = cell.try_borrow_mut()
            && let Some(ledger) = held.as_mut()
        {
            change(ledger);
            ledger.draw();
        }
    });
}

// ── elements ───────────────────────────────────────────────────────

fn el(tag: &str, class: &str) -> Element {
    let element = document().create_element(tag).expect("a known tag");
    if !class.is_empty() {
        let _ = element.set_attribute("class", class);
    }
    element
}

fn put(parent: &Element, child: &Element) {
    let _ = parent.append_child(child);
}

fn add(parent: &Element, tag: &str, class: &str) -> Element {
    let child = el(tag, class);
    put(parent, &child);
    child
}

fn text(element: &Element, value: &str) {
    if element.text_content().as_deref() != Some(value) {
        element.set_text_content(Some(value));
    }
}

fn say(parent: &Element, tag: &str, class: &str, value: &str) -> Element {
    let child = add(parent, tag, class);
    text(&child, value);
    child
}

fn hidden(element: &Element) {
    set_attr(element, "aria-hidden", Some("true"));
}

/// A shape laid under words.
fn shape(parent: &Element, class: &str, clip: &str) {
    let span = add(parent, "span", class);
    hidden(&span);
    set_attr(&span, "style", Some(&format!("clip-path:{clip}")));
}

fn torn(seed: u32, tear: f64, per_side: usize) -> String {
    jitter_polygon_css(Jitter { seed, tear, per_side, t: 0.0 })
}

fn svg(parent: &Element, tag: &str, attrs: &[(&str, &str)]) -> Element {
    let element = document().create_element_ns(Some("http://www.w3.org/2000/svg"), tag).expect("a known tag");
    for (name, value) in attrs {
        set_attr(&element, name, Some(value));
    }
    put(parent, &element);
    element
}

fn button(parent: &Element, class: &str) -> Element {
    let button = add(parent, "button", class);
    set_attr(&button, "type", Some("button"));
    button
}

/// A torn-frame button: the button and the face that holds its words.
fn framed_button(parent: &Element, class: &str, seed: u32) -> (Element, Element) {
    let b = button(parent, class);
    shape(&b, "rs-frame", &torn(seed, 2.2, 14));
    let face = add(&b, "span", "rs-btn-face");
    (b, face)
}

fn warning(value: &str) -> Element {
    let p = el("p", "rs-alert");
    set_attr(&p, "role", Some("alert"));
    let mark = say(&p, "span", "", "✕ ");
    hidden(&mark);
    say(&p, "span", "", value);
    p
}

/// Keeps `slot` as the alert that says `error`, in `parent` before `next`. A new sentence is a new element.
fn alert_at(slot: &mut Option<Element>, parent: &Element, next: Option<&Element>, error: Option<&str>) {
    let shown = slot.as_ref().and_then(|p| p.last_element_child()).and_then(|s| s.text_content());
    if shown.as_deref() == error {
        return;
    }
    if let Some(old) = slot.take() {
        old.remove();
    }
    if let Some(error) = error {
        let p = warning(error);
        let _ = parent.insert_before(&p, next.map(|n| n.as_ref()));
        *slot = Some(p);
    }
}

fn fill(template: &str, vars: &[(&str, &str)]) -> String {
    let mut parts = template.split("{{");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let known = part
            .split_once("}}")
            .and_then(|(name, rest)| vars.iter().find(|(var, _)| *var == name.trim()).map(|(_, v)| (v, rest)));
        match known {
            Some((value, rest)) => {
                out.push_str(value);
                out.push_str(rest);
            }
            None => {
                out.push_str("{{");
                out.push_str(part);
            }
        }
    }
    out
}

/// `YYYY-MM-DD`.
fn read_date(iso: &str) -> Option<hours::Ymd> {
    let mut parts = iso.split('-');
    let y = parts.next()?.parse().ok()?;
    let m = parts.next()?.parse().ok().filter(|m| (1..=12).contains(m))?;
    let d = parts.next()?.parse().ok().filter(|d| (1..=31).contains(d))?;
    Some(hours::Ymd { y, m, d })
}

impl Ledger {
    fn word(&self, name: &str) -> String {
        self.root.get_attribute(&format!("data-{name}")).unwrap_or_default()
    }

    fn one(&self, selector: &str) -> Option<Element> {
        self.root.query_selector(selector).ok().flatten()
    }

    /// `toLocaleDateString` of noon UTC on a day.
    fn date(&self, iso: &str, parts: &[(&str, &str)]) -> String {
        let options = js_sys::Object::new();
        for (key, value) in parts.iter().chain(&[("timeZone", "UTC")]) {
            let _ = js_sys::Reflect::set(&options, &(*key).into(), &(*value).into());
        }
        let at = js_sys::Date::new(&format!("{iso}T12:00:00Z").into());
        at.to_locale_date_string(&self.lang, &options).into()
    }

    fn long_date(&self, iso: &str) -> String {
        self.date(iso, &[("weekday", "long"), ("day", "numeric"), ("month", "long")])
    }

    fn line(&self, table: &Table) -> String {
        fill(
            &self.word("done-line"),
            &[("party", &table.party.to_string()), ("date", &self.long_date(&table.date)), ("seating", &table.seating)],
        )
    }

    // ── answers ────────────────────────────────────────────────────

    fn open(&mut self, book: &Value) {
        let availability = &book["availability"];
        let (Some(month), Some(nights)) = (availability["month"].as_str(), availability["nights"].as_array()) else {
            self.error = Some(self.word("form-error"));
            return;
        };
        self.month = Some(month.to_owned());
        self.mine = book["mine"].as_array().into_iter().flatten().filter_map(Table::read).collect();
        let Some(list) = self.one(".rs-nights") else { return };
        for night in nights {
            let Some(iso) = night["date"].as_str() else { continue };
            let seatings: Vec<(String, i64)> = night["seatings"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| Some((s["seating"].as_str()?.to_owned(), s["seatsLeft"].as_i64()?)))
                .collect();
            let night = self.night(self.nights.len(), iso, seatings);
            put(&list, &night.li);
            self.nights.push(night);
        }
    }

    fn night(&self, ni: usize, iso: &str, seatings: Vec<(String, i64)>) -> Night {
        let li = el("li", "rs-night");
        let n = ni as i64;
        let tilt = ((n * 37) % 7) - 3;
        set_attr(&li, "data-paper", Some(&(ni % 4).to_string()));
        set_attr(&li, "data-open", Some("false"));
        set_attr(&li, "style", Some(&format!("--tilt:{}deg;--nudge:{}px", tilt as f64 * 0.45, ((n * 53) % 5) - 2)));
        shape(&li, "rs-ticket", &torn(100 + ni as u32, 1.8, 22));
        let main = add(&li, "div", "rs-night-main");
        let date = add(&main, "p", "rs-date");
        say(&date, "span", "rs-date-n", &self.date(iso, &[("day", "numeric")]));
        say(&date, "span", "rs-date-w", &self.date(iso, &[("weekday", "short")]));

        let day = read_date(iso);
        let about = add(&main, "p", "rs-night-alm");
        if let Some(day) = day {
            let moon = almanac::night_moon(day);
            let (disc, light) = almanac::moon_shape(moon.lit, moon.waxing, 300 + ni as u32, 12.0);
            let drawing =
                svg(&about, "svg", &[("class", "rs-moon "), ("viewBox", "0 0 24 24"), ("aria-hidden", "true")]);
            svg(&drawing, "path", &[("d", &disc), ("fill", "var(--rs-ink)")]);
            if !light.is_empty() {
                svg(&drawing, "path", &[("d", &light), ("fill", "var(--rs-gold)")]);
            }
            let phase = self.word("moons").split('|').nth(moon.phase).unwrap_or_default().to_owned();
            say(&about, "span", "rs-phase", &phase);
            let names = namnsdag::name_day(day.y, day.m, day.d);
            if !names.names.is_empty() {
                let span = say(&about, "span", "rs-names", &names.names.join(" · "));
                set_attr(&span, "lang", Some("sv"));
            }
            if let Some(feast) = names.feast {
                let span = say(&about, "span", "rs-feast", feast);
                set_attr(&span, "lang", Some("sv"));
            }
        }

        let long = self.long_date(iso);
        let mut cells = Vec::new();
        for (si, (seating, left)) in seatings.iter().enumerate() {
            let full = *left == 0;
            let cell = button(&main, "rs-cell");
            set_attr(&cell, "data-full", Some(if full { "true" } else { "false" }));
            set_attr(&cell, "aria-pressed", Some("false"));
            let n = left.to_string();
            let label = fill(
                &self.word(if full { "cell-full" } else { "cell-label" }),
                &[("date", &long), ("seating", seating), ("n", &n)],
            );
            set_attr(&cell, "aria-label", Some(&label));
            shape(&cell, "rs-cell-shape", &torn(200 + (ni * 2 + si) as u32, 2.4, 12));
            hidden(&say(&cell, "span", "rs-cell-time", seating));
            let (line, marks) = booking::tally_paths(booking::COVERS_PER_SEATING - left, (ni * 2 + si + 1) as u32);
            let tally = svg(
                &cell,
                "svg",
                &[
                    ("class", "rs-tally"),
                    ("viewBox", "0 0 168 22"),
                    ("aria-hidden", "true"),
                    ("preserveAspectRatio", "xMinYMid meet"),
                ],
            );
            svg(
                &tally,
                "path",
                &[
                    ("d", &line),
                    ("stroke", "currentColor"),
                    ("stroke-opacity", "0.45"),
                    ("stroke-width", "1"),
                    ("fill", "none"),
                ],
            );
            svg(
                &tally,
                "path",
                &[
                    ("d", &marks),
                    ("fill", "none"),
                    ("stroke", "currentColor"),
                    ("stroke-width", "1.7"),
                    ("stroke-linecap", "round"),
                    ("stroke-linejoin", "round"),
                ],
            );
            let span = add(&cell, "span", "rs-cell-left");
            hidden(&span);
            if full {
                say(&span, "s", "", &self.word("full"));
            } else {
                text(&span, &fill(&self.word("left"), &[("n", &n)]));
            }
            on(&cell, "click", move |_| choose(ni, si));
            cells.push(cell);
        }
        Night { date: iso.to_owned(), seatings, li, main, cells, pen: None }
    }

    // ── drawing ────────────────────────────────────────────────────

    fn draw(&mut self) {
        if self.booked.is_some() {
            self.draw_done();
            return;
        }
        if let Some(line) = self.one(".rs-month") {
            match &self.month {
                Some(month) => {
                    let name = self.date(&format!("{month}-01"), &[("month", "long"), ("year", "numeric")]);
                    text(&line, &fill(&self.word("form-month"), &[("month", &name)]));
                }
                None if self.error.is_some() => text(&line, ""),
                None => {}
            }
        }
        let Some(sheet) = self.one(".rs-sheet") else { return };
        let list = self.one(".rs-nights");
        let key = self.one(".rs-tally-key");

        if self.cols.is_none() && !self.nights.is_empty() {
            let cols = el("div", "rs-cols");
            hidden(&cols);
            say(&cols, "span", "", &self.word("col-night"));
            for seating in booking::SEATINGS {
                say(&cols, "span", "", seating);
            }
            let _ = sheet.insert_before(&cols, list.as_ref().map(|l| l.as_ref()));
            self.cols = Some(cols);
        }

        for (ni, night) in self.nights.iter_mut().enumerate() {
            let chosen = self.pick.filter(|p| p.0 == ni).map(|p| p.1);
            let open = chosen.is_some();
            set_attr(&night.li, "data-open", Some(if open { "true" } else { "false" }));
            let tilt = if open { 0 } else { ((ni as i64 * 37) % 7) - 3 };
            let style = format!("--tilt:{}deg;--nudge:{}px", tilt as f64 * 0.45, ((ni as i64 * 53) % 5) - 2);
            set_attr(&night.li, "style", Some(&style));
            for (si, (cell, (_, left))) in night.cells.iter().zip(&night.seatings).enumerate() {
                set_attr(cell, "aria-pressed", Some(if chosen == Some(si) { "true" } else { "false" }));
                set_attr(cell, "disabled", (*left == 0 || *left < self.guests).then_some(""));
            }
            if open && night.pen.is_none() {
                let pen = svg(
                    &night.main,
                    "svg",
                    &[
                        ("class", "rs-pen"),
                        ("viewBox", "0 0 200 6"),
                        ("preserveAspectRatio", "none"),
                        ("aria-hidden", "true"),
                    ],
                );
                let d = wobble_line(Wobble {
                    seed: 77 + ni as u32,
                    x1: 0.0,
                    y1: 3.0,
                    x2: 200.0,
                    y2: 3.0,
                    amp: Some(1.6),
                    step: Some(8.0),
                    t: 0.0,
                });
                svg(
                    &pen,
                    "path",
                    &[
                        ("d", &d),
                        ("fill", "none"),
                        ("stroke", "var(--rs-scarlet)"),
                        ("stroke-width", "2"),
                        ("pathLength", "1"),
                    ],
                );
                night.pen = Some(pen);
            } else if !open && let Some(pen) = night.pen.take() {
                pen.remove();
            }
        }

        self.draw_form();

        let filled =
            self.month.is_some() && self.nights.iter().all(|n| n.seatings.iter().all(|(_, left)| *left < self.guests));
        if filled && self.full_note.is_none() {
            let note = el("p", "rs-note");
            text(&note, &self.word("night-full"));
            let _ = sheet.insert_before(&note, key.as_ref().map(|k| k.as_ref()));
            self.full_note = Some(note);
        } else if !filled && let Some(note) = self.full_note.take() {
            note.remove();
        }
        let error = self.error.clone().filter(|_| self.pick.is_none());
        alert_at(&mut self.alert, &sheet, key.as_ref(), error.as_deref());

        let root = self.root.clone();
        let next = self.one(".rs-next");
        self.draw_tables(&root, next.as_ref());
    }

    fn draw_form(&mut self) {
        let night = self.pick.map(|p| p.0);
        if self.form.as_ref().is_some_and(|f| Some(f.night) != night)
            && let Some(form) = self.form.take()
        {
            form.element.remove();
        }
        let Some((ni, si)) = self.pick else { return };
        if self.form.is_none() {
            let form = self.form_for(ni);
            put(&self.nights[ni].li, &form.element);
            self.form = Some(form);
        }
        let night = &self.nights[ni];
        let title = fill(
            &self.word("entry-title"),
            &[
                ("date", &self.long_date(&night.date)),
                ("seating", &night.seatings[si].0),
                ("party", &self.guests.to_string()),
            ],
        );
        let face = self.word(if self.sending { "sending" } else { "submit" });
        let error = self.error.clone();
        let Some(form) = self.form.as_mut() else { return };
        text(&form.title, &title);
        set_attr(&form.submit, "disabled", self.sending.then_some(""));
        text(&form.face, &face);
        let element = form.element.clone();
        let actions = form.submit.parent_element();
        alert_at(&mut form.alert, &element, actions.as_ref(), error.as_deref());
    }

    fn form_for(&self, ni: usize) -> Form {
        let element = el("form", "rs-entry rs-calm");
        shape(&element, "rs-paper rs-paper-cream", &torn(400 + ni as u32, 1.4, 20));
        let title = add(&element, "p", "rs-entry-title");
        let field = |class: &str, label: &str, seed: u32, value: &str, attrs: &[(&str, &str)]| {
            let wrap = add(&element, "label", class);
            say(&wrap, "span", "rs-label", &self.word(label));
            let control = add(&wrap, "span", "rs-control");
            shape(&control, "rs-frame", &torn(seed, 2.2, 14));
            let input: HtmlInputElement = add(&control, "input", "").unchecked_into();
            for (name, value) in attrs {
                set_attr(&input, name, Some(value));
            }
            input.set_value(value);
            input
        };
        let name = field(
            "rs-field",
            "name",
            51,
            &self.name,
            &[("required", ""), ("maxlength", "80"), ("autocomplete", "name")],
        );
        let email = field(
            "rs-field",
            "email",
            52,
            &self.email,
            &[("type", "email"), ("required", ""), ("maxlength", "160"), ("autocomplete", "email")],
        );
        let note = field("rs-field rs-field-wide", "note", 53, &self.note, &[("maxlength", "500")]);
        for (input, keep) in [(&name, 0), (&email, 1), (&note, 2)] {
            let from = input.clone();
            on(input, "input", move |_| {
                let value = from.value();
                act(|l| match keep {
                    0 => l.name = value,
                    1 => l.email = value,
                    _ => l.note = value,
                });
            });
        }
        let actions = add(&element, "div", "rs-entry-actions");
        let (submit, face) = framed_button(&actions, "rs-btn rs-btn-solid", 54);
        set_attr(&submit, "type", Some("submit"));
        let rub = button(&actions, "rs-linkbtn");
        text(&rub, &self.word("entry-cancel"));
        on(&rub, "click", |_| act(|l| l.pick = None));
        on(&element, "submit", |event| {
            event.prevent_default();
            send();
        });
        Form { night: ni, element, title, submit, face, alert: None, name, email, note }
    }

    /// The guest's own tables, in `parent` before `next`.
    fn draw_tables(&mut self, parent: &Element, next: Option<&Element>) {
        if let Some(old) = &self.tables {
            // Kept while the same tables are listed, so focus stays where it is.
            let listed: Vec<String> =
                brand::within(old, "li").iter().filter_map(|li| li.get_attribute("data-id")).collect();
            if !listed.iter().eq(self.mine.iter().map(|t| &t.id)) {
                old.remove();
                self.tables = None;
            }
        }
        if self.mine.is_empty() {
            return;
        }
        if self.tables.is_none() {
            let section = el("section", "rs-mine");
            set_attr(&section, "aria-labelledby", Some("rp-mine"));
            shape(&section, "rs-paper rs-paper-gold", &torn(611, 2.0, 18));
            let title = say(&section, "h3", "rs-kick", &self.word("mine-title"));
            set_attr(&title, "id", Some("rp-mine"));
            let list = add(&section, "ul", "");
            for (i, table) in self.mine.iter().enumerate() {
                let li = add(&list, "li", "");
                set_attr(&li, "data-id", Some(&table.id));
                let stamp = say(&li, "span", "rs-stamp", &self.word("stamp"));
                set_attr(&stamp, "style", Some(&format!("rotate:{}deg", -6 + (i as i64 % 3) * 5)));
                say(&li, "span", "rs-mine-line", &self.line(table));
                let (release_button, _) = framed_button(&li, "rs-btn", 700 + i as u32);
                let id = table.id.clone();
                on(&release_button, "click", move |_| release(id.clone()));
            }
            let _ = parent.insert_before(&section, next.map(|n| n.as_ref()));
            self.tables = Some(section);
        }
        let Some(section) = &self.tables else { return };
        for (li, table) in brand::within(section, "li").iter().zip(&self.mine) {
            let busy = self.cancelling.contains(&table.id);
            if let Ok(Some(b)) = li.query_selector("button") {
                set_attr(&b, "disabled", busy.then_some(""));
                if let Ok(Some(face)) = b.query_selector(".rs-btn-face") {
                    text(&face, &self.word(if busy { "cancelling" } else { "cancel" }));
                }
            }
        }
    }

    fn draw_done(&mut self) {
        let Some(booked) = self.booked.clone() else { return };
        if self.done.is_none() {
            let done = el("div", "rs-done rs-calm");
            set_attr(&done, "role", Some("status"));
            shape(&done, "rs-paper rs-paper-cream", &torn(601, 1.6, 18));
            say(&done, "p", "rs-stamp rs-stamp-big", &self.word("done"));
            say(&done, "p", "rs-done-line", &self.line(&booked));
            say(&done, "p", "", &self.word("done-note"));
            let _ = self.root.replace_with_with_node_1(&done);
            self.done = Some(done);
            self.tables = None;
            self.form = None;
        }
        if let Some(done) = self.done.clone() {
            self.draw_tables(&done, None);
        }
    }
}

// ── what a guest does ──────────────────────────────────────────────

fn choose(ni: usize, si: usize) {
    act(|l| {
        let fits = l.nights.get(ni).and_then(|n| n.seatings.get(si)).is_some_and(|s| s.1 > 0 && s.1 >= l.guests);
        if !fits {
            return;
        }
        l.error = None;
        l.pick = Some((ni, si));
        if !brand::still() {
            throw(l, ni, 900 + (ni * 7 + si) as u32);
        }
    });
}

/// Cut-out confetti from the chosen night, gone in about a second.
fn throw(l: &mut Ledger, ni: usize, seed: u32) {
    let same = l.burst.as_ref().is_some_and(|b| b.0 == seed);
    if !same {
        if let Some((_, old)) = l.burst.take() {
            old.remove();
        }
        let cloud = el("span", "rs-confetti");
        hidden(&cloud);
        let mut r = rng(seed);
        let r1 = |n: f64| num(n, 10.0);
        for i in 0..CONFETTI {
            let a = f64::from(i) / f64::from(CONFETTI) * std::f64::consts::TAU + r.next() * 0.4;
            let dist = 70.0 + r.next() * 110.0;
            let cx = r1(a.cos() * dist);
            let cy = r1(a.sin() * dist - 40.0);
            let cr = num((r.next() - 0.5) * 720.0, 1.0);
            let cs = r1(0.7 + r.next() * 0.8);
            let clip = if i % 2 == 1 {
                splat_css(Splat { seed: seed + i, fingers: 5, ..Default::default() })
            } else {
                starburst_css(Star { seed: seed + i, rays: 7, inner: 0.45, ..Default::default() })
            };
            let bit = add(&cloud, "span", &format!("rs-bit rs-bit-{}", i % 6));
            let style = format!("--cx:{cx}px;--cy:{cy}px;--cr:{cr}deg;--cs:{cs};clip-path:{clip}");
            set_attr(&bit, "style", Some(&style));
        }
        let Some(night) = l.nights.get(ni) else { return };
        put(&night.main, &cloud);
        l.burst = Some((seed, cloud));
    }
    let thrown = THROWN.get().wrapping_add(1);
    THROWN.set(thrown);
    later(1400, move || {
        if THROWN.get() == thrown {
            act(|l| {
                if let Some((_, cloud)) = l.burst.take() {
                    cloud.remove();
                }
            });
        }
    });
}

/// Takes the table. One request at a time, never repeated.
fn send() {
    let mut body = None;
    act(|l| {
        if l.sending {
            return;
        }
        let (Some((ni, si)), Some(form)) = (l.pick, &l.form) else { return };
        let Some(night) = l.nights.get(ni) else { return };
        (l.name, l.email, l.note) = (form.name.value(), form.email.value(), form.note.value());
        let mut said = json!({
            "serviceDate": night.date,
            "seating": night.seatings[si].0,
            "partySize": l.guests,
            "name": l.name,
            "email": l.email,
        });
        if !l.note.is_empty() {
            said["note"] = l.note.clone().into();
        }
        body = Some(said.to_string());
        l.sending = true;
        l.error = None;
    });
    let Some(body) = body else { return };
    spawn_local(async move {
        let answer = once("POST", Some(&body)).await;
        act(|l| {
            l.sending = false;
            match answer {
                Ok(said) => match Table::read(&said) {
                    Some(table) => l.booked = Some(table),
                    None => l.error = Some(l.word("form-error")),
                },
                Err(failed) => {
                    let word = match failed.reason.as_deref() {
                        Some("already-booked") => "form-duplicate",
                        Some("full") => "form-full",
                        _ => "form-error",
                    };
                    l.error = Some(l.word(word));
                }
            }
        });
    });
}

/// Releases one of the guest's own tables. The server checks whose it is.
fn release(id: String) {
    let mut ask = false;
    act(|l| {
        if !l.cancelling.contains(&id) {
            l.cancelling.push(id.clone());
            ask = true;
        }
    });
    if !ask {
        return;
    }
    spawn_local(async move {
        let answer = once("DELETE", Some(&json!({ "id": id }).to_string())).await;
        act(|l| {
            l.cancelling.retain(|held| *held != id);
            match answer {
                Ok(said) => {
                    if said["cancelled"].as_bool() == Some(true) {
                        l.mine.retain(|t| t.id != id);
                    }
                }
                Err(_) => l.error = Some(l.word("cancel-error")),
            }
        });
    });
}

pub fn attach() {
    let Some(root) = brand::one("[data-rs-ledger]") else { return };
    let lang = root.get_attribute("data-lang").unwrap_or_else(|| "en".to_owned());
    let select: Option<HtmlSelectElement> =
        root.query_selector("select").ok().flatten().and_then(|s| s.dyn_into().ok());

    // The countdown, which only the reader's clock can say.
    let now = js_sys::Date::now() as i64;
    let (days, hours_left) = booking::until_parts(now, booking::next_window(now).opens_at);
    if let (Some(line), Some(template)) =
        (root.query_selector(".rs-window-text").ok().flatten(), root.get_attribute("data-next-window"))
    {
        text(&line, &fill(&template, &[("days", &days.to_string()), ("hours", &hours_left.to_string())]));
    }

    let ledger = Ledger {
        root,
        lang,
        month: None,
        nights: Vec::new(),
        mine: Vec::new(),
        guests: select.as_ref().and_then(|s| s.value().parse().ok()).unwrap_or(2),
        pick: None,
        name: String::new(),
        email: String::new(),
        note: String::new(),
        sending: false,
        booked: None,
        error: None,
        cancelling: Vec::new(),
        form: None,
        cols: None,
        full_note: None,
        alert: None,
        tables: None,
        done: None,
        burst: None,
    };
    LEDGER.set(Some(ledger));

    if let Some(select) = select {
        let from = select.clone();
        on(&select, "change", move |_| {
            let Ok(guests) = from.value().parse::<i64>() else { return };
            act(|l| {
                l.guests = guests;
                // A seating that fitted two may not fit six.
                if let Some((ni, si)) = l.pick
                    && l.nights.get(ni).and_then(|n| n.seatings.get(si)).is_none_or(|s| s.1 < guests)
                {
                    l.pick = None;
                }
            });
        });
    }

    spawn_local(async {
        let answer = read_book().await;
        act(|l| match answer {
            Ok(book) => l.open(&book),
            // Refused or unreachable, the guest is told so and given the email.
            Err(_) => l.error = Some(l.word("form-error")),
        });
    });
}
