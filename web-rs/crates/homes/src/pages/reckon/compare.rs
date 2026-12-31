//! Comparing saved homes: `lib/homes/{compare,compare-sheet,affordability,distance}.ts` and the markup of
//! `CompareTable.tsx` and the route, drawn by the server and again by the browser with what only it keeps (the place
//! distances are measured to, the unit, the income).

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use site_ui::calc::html::esc;
use site_ui::icons::{Icon, markup};

use super::say::{Words, list, money, number, percent};

pub const MAX_COMPARE: usize = 4;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Listing {
    pub id: String,
    pub title: String,
    pub status: String,
    pub listing_type: String,
    pub property_type: String,
    pub price: f64,
    pub beds: f64,
    pub baths: f64,
    pub sqft: Option<f64>,
    pub city: String,
    pub state: String,
    pub lat: f64,
    pub lng: f64,
    pub pets_allowed: bool,
    pub available_from: Option<String>,
    pub images: Vec<String>,
    pub amenities: Vec<String>,
    pub note: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub old_price: f64,
    pub new_price: f64,
    pub percent: f64,
    pub changed_at: String,
}

/// What `/api/homes/compare` answers.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub listings: Vec<Listing>,
    pub notes: HashMap<String, Option<String>>,
    pub changes: HashMap<String, Option<Change>>,
    pub missing: usize,
}

/// The distinct, well-formed ids of `?ids=a,b,c` (`parseCompareIds`).
pub fn parse_ids(raw: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for part in raw.split(',') {
        let id = part.trim();
        let shaped =
            !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if shaped && !ids.iter().any(|seen| seen == id) {
            ids.push(id.to_owned());
        }
    }
    ids
}

#[derive(Clone)]
pub struct Place {
    pub label: String,
    pub lat: f64,
    pub lng: f64,
}

/// The device's income profile (`IncomeProfile`).
#[derive(Clone, Copy)]
pub struct Income {
    pub annual: f64,
    pub debts: f64,
    pub ratio: f64,
    pub down: f64,
    pub rate: f64,
    pub years: f64,
    pub tax: f64,
    pub insurance: f64,
    pub hoa: f64,
}

impl Default for Income {
    fn default() -> Self {
        Self {
            annual: 0.0,
            debts: 0.0,
            ratio: 0.3,
            down: 0.0,
            rate: 6.5,
            years: 30.0,
            tax: 1.1,
            insurance: 1800.0,
            hoa: 0.0,
        }
    }
}

impl Income {
    /// `parseIncomeProfile`.
    pub fn parse(raw: &str) -> Self {
        let d = Self::default();
        let Ok(value) = serde_json::from_str::<Value>(raw) else { return d };
        let num = |key: &str, fallback: f64| value[key].as_f64().filter(|n| n.is_finite()).unwrap_or(fallback).max(0.0);
        Self {
            annual: num("annualIncome", d.annual),
            debts: num("monthlyDebts", d.debts),
            ratio: num("housingRatio", d.ratio).clamp(0.1, 0.6),
            down: num("downPayment", d.down),
            rate: num("interestRate", d.rate),
            years: num("termYears", d.years),
            tax: num("propertyTaxRate", d.tax),
            insurance: num("annualInsurance", d.insurance),
            hoa: num("monthlyHoa", d.hoa),
        }
    }

    fn purchase(&self, price: f64) -> f64 {
        let loan = (price - price.min(self.down)).max(0.0);
        let n = (self.years * 12.0).round();
        let r = self.rate / 100.0 / 12.0;
        let payment = if loan <= 0.0 {
            0.0
        } else if n <= 0.0 {
            loan
        } else if r <= 0.0 {
            loan / n
        } else {
            loan * r / (1.0 - (1.0 + r).powf(-n))
        };
        payment + price * (self.tax / 100.0) / 12.0 + self.insurance / 12.0 + self.hoa
    }

    /// Within budget, the monthly cost and how far over (`assessListing`); none without an income or a price.
    pub fn assess(&self, price: f64, sale: bool) -> Option<(bool, f64, f64)> {
        if self.annual <= 0.0 || price <= 0.0 || !price.is_finite() {
            return None;
        }
        let budget = (self.annual / 12.0 * self.ratio - self.debts).max(0.0);
        let cost = if sale { self.purchase(price) } else { price };
        Some((cost <= budget, cost, (cost - budget).max(0.0)))
    }
}

/// Straight-line kilometres.
pub fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    let rad = |d: f64| d * std::f64::consts::PI / 180.0;
    let (lat, lng) = (rad(b.0 - a.0), rad(b.1 - a.1));
    let h = (lat / 2.0).sin().powi(2) + rad(a.0).cos() * rad(b.0).cos() * (lng / 2.0).sin().powi(2);
    2.0 * 6371.0 * h.sqrt().min(1.0).asin()
}

pub fn format_distance(km: f64, mi: bool) -> String {
    let unit = if mi { "mi" } else { "km" };
    if !km.is_finite() || km < 0.0 {
        return "—".into();
    }
    let value = if mi { km / 1.609344 } else { km };
    if value < 0.1 {
        return format!("< 0.1 {unit}");
    }
    let shown = if value < 10.0 { super::say::fixed1(value) } else { value.round().to_string() };
    format!("{shown} {unit}")
}

pub enum Cell {
    None,
    Money(f64),
    Number(f64),
    Type(String),
    YesNo(bool),
    Date(String),
    Change(Change),
    Distance(f64),
    Afford { affordable: bool, cost: f64, over: f64 },
    Text(String),
}

pub struct Row {
    /// React's row key, which names its word `row-…`.
    pub key: &'static str,
    pub cells: Vec<Cell>,
}

pub struct Comparison<'a> {
    pub columns: &'a [Listing],
    pub rows: Vec<Row>,
    pub amenities: Vec<(String, Vec<bool>)>,
}

/// `buildComparison`.
pub fn build<'a>(data: &'a Data, place: Option<&Place>, income: Income) -> Comparison<'a> {
    let listings = &data.listings[..data.listings.len().min(MAX_COMPARE)];
    let each = |cell: &dyn Fn(&Listing) -> Cell| listings.iter().map(cell).collect::<Vec<_>>();
    let mut rows = Vec::new();
    let mut row = |key, cells| rows.push(Row { key, cells });
    row("price", each(&|l| Cell::Money(l.price)));
    let per = each(&|l| match l.sqft {
        Some(sqft) if sqft > 0.0 && l.price > 0.0 => Cell::Money((l.price / sqft * 100.0).round() / 100.0),
        _ => Cell::None,
    });
    if per.iter().any(|c| !matches!(c, Cell::None)) {
        row("perSqft", per);
    }
    row("lastChange", each(&|l| data.changes.get(&l.id).cloned().flatten().map_or(Cell::None, Cell::Change)));
    row("beds", each(&|l| Cell::Number(l.beds)));
    row("baths", each(&|l| Cell::Number(l.baths)));
    row("sqft", each(&|l| l.sqft.filter(|s| *s > 0.0).map_or(Cell::None, Cell::Number)));
    row("type", each(&|l| Cell::Type(l.property_type.clone())));
    row("pets", each(&|l| Cell::YesNo(l.pets_allowed)));
    row("available", each(&|l| l.available_from.clone().map_or(Cell::None, Cell::Date)));
    if let Some(place) = place {
        row("distance", each(&|l| Cell::Distance(distance((place.lat, place.lng), (l.lat, l.lng)))));
    }
    if income.annual > 0.0 {
        row(
            "afford",
            each(&|l| {
                income
                    .assess(l.price, l.listing_type == "SALE")
                    .map_or(Cell::None, |(affordable, cost, over)| Cell::Afford { affordable, cost, over })
            }),
        );
    }
    row(
        "note",
        each(&|l| {
            let note = data.notes.get(&l.id).cloned().flatten().or_else(|| l.note.clone());
            note.filter(|n| !n.is_empty()).map_or(Cell::None, Cell::Text)
        }),
    );
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for name in listings.iter().flat_map(|l| &l.amenities).map(|a| a.trim()).filter(|a| !a.is_empty()) {
        names.entry(name.to_lowercase()).or_insert_with(|| name.to_owned());
    }
    let amenities = names
        .into_iter()
        .map(|(key, name)| {
            (name, listings.iter().map(|l| l.amenities.iter().any(|a| a.trim().to_lowercase() == key)).collect())
        })
        .collect();
    Comparison { columns: listings, rows, amenities }
}

pub struct Tape {
    pub low: bool,
    pub pct: Vec<Option<f64>>,
    pub best: Vec<bool>,
}

/// The bars of a numeric row (`tapeFor`).
pub fn tape(row: &Row) -> Option<Tape> {
    let low = match row.key {
        "price" | "perSqft" | "distance" | "afford" => true,
        "beds" | "baths" | "sqft" => false,
        _ => return None,
    };
    let values: Vec<Option<f64>> = row
        .cells
        .iter()
        .map(|c| match c {
            Cell::Money(v) | Cell::Number(v) | Cell::Distance(v) | Cell::Afford { cost: v, .. } => {
                Some(*v).filter(|v| v.is_finite())
            }
            _ => None,
        })
        .collect();
    let present: Vec<f64> = values.iter().flatten().copied().collect();
    let min = present.iter().copied().fold(f64::INFINITY, f64::min);
    let max = present.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let flat = present.len() < 2 || max == min;
    let pct =
        values.iter().map(|v| v.map(|v| if flat { 100.0 } else { 12.0 + (v - min) / (max - min) * 88.0 })).collect();
    let target = if low { min } else { max };
    let best = values.iter().map(|v| !flat && *v == Some(target)).collect();
    Some(Tape { low, pct, best })
}

/// The headline made from who wins what, when two or more homes are compared.
pub fn summary(w: &Words, lang: &str, model: &Comparison, place: Option<&Place>) -> Option<String> {
    if model.columns.len() < 2 {
        return None;
    }
    let mut wins: Vec<Vec<String>> = vec![Vec::new(); model.columns.len()];
    for row in &model.rows {
        let word = match row.key {
            "price" => w.get("trait-cheapest").to_owned(),
            "perSqft" => w.get("trait-per-sqft").to_owned(),
            "sqft" => w.get("trait-largest").to_owned(),
            "distance" => match place {
                Some(place) => w.fill("trait-nearest-to", &[("place", &place.label)]),
                None => w.get("trait-nearest").to_owned(),
            },
            _ => continue,
        };
        if let Some(tape) = tape(row) {
            for (i, best) in tape.best.iter().enumerate() {
                if *best {
                    wins[i].push(word.clone());
                }
            }
        }
    }
    let lines: Vec<String> = wins
        .iter()
        .enumerate()
        .filter(|(_, traits)| !traits.is_empty())
        .map(|(i, traits)| {
            let traits: Vec<&str> = traits.iter().map(String::as_str).collect();
            w.fill("win-line", &[("n", &(i + 1).to_string()), ("traits", &list(lang, &traits))])
        })
        .collect();
    (!lines.is_empty()).then(|| format!("{}.", lines.join("; ")))
}

fn type_name<'a>(w: &'a Words, kind: &str) -> &'a str {
    w.get(match kind {
        "APARTMENT" => "type-apartment",
        "HOUSE" => "type-house",
        "CONDO" => "type-condo",
        "TOWNHOUSE" => "type-townhouse",
        "ROOM" => "type-room",
        _ => "type-other",
    })
}

/// The letter and fill of a lot (`LOT_CODES`), and the fill's colour.
fn lot(kind: &str) -> (char, &'static str, &'static str) {
    match kind {
        "APARTMENT" => ('A', "brick", "#e9a79a"),
        "HOUSE" => ('H', "frame", "#ecd472"),
        "CONDO" => ('C', "stone", "#a9c4d6"),
        "TOWNHOUSE" => ('T', "stone", "#a9c4d6"),
        _ => ('R', "fire", "#c9c5bd"),
    }
}

/// The lot as a line drawing, where there is no photo to show (`FilmRoll.tsx`).
pub fn elevation(kind: &str) -> String {
    let fill = lot(kind).2;
    let line = r#"stroke="currentColor" stroke-width="2" fill="none" stroke-linejoin="round""#;
    let solid = format!(r#"fill="{fill}" stroke="currentColor" stroke-width="2""#);
    let rect =
        |x: u32, y: u32, w: u32, h: u32| format!(r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" {line}></rect>"#);
    let body = match kind {
        "APARTMENT" => {
            let windows: String = (0..9).map(|i| rect(98 + (i % 3) * 48, 42 + (i / 3) * 28, 26, 16)).collect();
            format!(r#"<path d="M80 132V30H240V132Z" {solid}></path>{windows}{}"#, rect(148, 108, 24, 24))
        }
        "CONDO" => {
            let windows: String = (0..4).map(|c| rect(78 + c * 46, 66, 28, 22)).collect();
            format!(r#"<path d="M60 132V50H260V132Z" {solid}></path>{windows}{}"#, rect(146, 102, 28, 30))
        }
        "TOWNHOUSE" => (0..3)
            .map(|k| {
                let x = k * 74;
                format!(
                    r#"<g><path d="M{} 132V70L{} 40L{} 70V132Z" {solid} stroke-linejoin="round"></path>{}{}{}</g>"#,
                    50 + x,
                    87 + x,
                    124 + x,
                    rect(77 + x, 98, 20, 34),
                    rect(65 + x, 72, 14, 14),
                    rect(95 + x, 72, 14, 14)
                )
            })
            .collect(),
        "ROOM" => format!(
            r#"<path d="M70 132V32H250V132Z" {solid}></path>{}<path d="M160 56V104M132 80H188" stroke="currentColor" stroke-width="1.5"></path>"#,
            rect(132, 56, 56, 48)
        ),
        _ => format!(
            r#"<path d="M70 132V62L160 18L250 62V132Z" {solid} stroke-linejoin="round"></path><path d="M214 40V24H228V52" {line}></path>{}{}{}"#,
            rect(143, 92, 34, 40),
            rect(94, 74, 30, 26),
            rect(196, 74, 30, 26)
        ),
    };
    format!(
        r#"<div class="lp-img-fail" aria-hidden="true"><svg viewBox="0 0 320 150" aria-hidden="true" focusable="false" class="lp-elev-svg"><path d="M0 132H320" stroke="currentColor" stroke-width="1"></path>{body}</svg></div>"#
    )
}

const TAB: &str = "min-h-9 items-center gap-1.5 py-2.5 text-sm font-medium transition-colors duration-(--m8) ease-(--m4-curve) pointer-coarse:min-h-11 disabled:cursor-not-allowed disabled:opacity-40 in-[.site-shell]:min-w-11 in-[.site-shell]:justify-center in-[.site-shell]:px-4";
const TAB_MARK: &str = "relative flex shrink-0 whitespace-nowrap after:pointer-events-none after:absolute after:inset-x-0 after:-bottom-px after:h-0.5 after:bg-site-text after:content-['']";

pub fn tab_class(on: bool) -> String {
    let (ink, shown) = if on {
        ("text-site-text", "after:opacity-100")
    } else {
        ("text-site-text-muted hover:text-site-text", "after:opacity-0")
    };
    format!("{TAB} {ink} {TAB_MARK} {shown}")
}

/// `ui/tabs.tsx`, small and ruled: a strip of two buttons.
pub fn tabs(name: &str, label: &str, items: [(&str, &str); 2], value: &str) -> String {
    let at = usize::from(items[1].0 == value);
    let buttons: String = items
        .iter()
        .map(|(id, text)| {
            let on = *id == value;
            format!(
                r#"<button id="reckon-{name}-{id}" type="button" role="tab" aria-selected="{on}" tabindex="{}" data-tab-active="{on}" data-{name}="{id}" class="{}"><span class="liquid-tabs__label relative z-1">{}</span></button>"#,
                if on { 0 } else { -1 },
                esc(&tab_class(on)),
                esc(text)
            )
        })
        .collect();
    format!(
        r#"<div role="tablist" aria-label="{}" data-slot="liquid-tabs" data-tab-size="sm" data-tab-fit="content" data-tab-appearance="rule" data-fade-start="false" data-fade-end="false" class="relative w-full min-w-0" style="--tab-i:{at};--tab-n:2"><span aria-hidden="true" data-tab-indicator=""><span data-tab-indicator-slice="start"></span><span data-tab-indicator-slice="mid"></span><span data-tab-indicator-slice="end"></span></span>{buttons}</div>"#,
        esc(label)
    )
}

/// How one reading of the sheet is drawn.
pub struct Look<'a> {
    pub words: &'a Words,
    pub lang: &'a str,
    pub miles: bool,
    pub place: Option<&'a str>,
    /// A date as the reader writes one.
    pub day: &'a dyn Fn(&str) -> String,
}

impl Look<'_> {
    fn row_name(&self, key: &str) -> String {
        let w = self.words;
        match key {
            "distance" => match self.place {
                Some(place) => w.fill("row-distance-to", &[("place", place)]),
                None => w.get("row-distance").to_owned(),
            },
            "perSqft" => w.get("row-per-sqft").to_owned(),
            "lastChange" => w.get("row-last-change").to_owned(),
            _ => w.get(&format!("row-{key}")).to_owned(),
        }
    }

    fn name_and_note(&self, key: &str, tape: Option<&Tape>) -> String {
        let note = tape.map_or_else(String::new, |t| {
            format!("<small>{}</small>", self.words.e(if t.low { "note-low" } else { "note-high" }))
        });
        format!("{}{note}", esc(&self.row_name(key)))
    }

    fn cell(&self, key: &str, cell: &Cell, listing: &Listing) -> String {
        let (w, lang) = (self.words, self.lang);
        let dash = |said: &str| format!(r#"<span aria-hidden="true">—</span><span class="sr-only">{said}</span>"#);
        match cell {
            Cell::None => dash(&w.e("cell-none")),
            Cell::Money(value) => {
                let per = key == "perSqft";
                let mut out =
                    format!(r#"<span class="cs-nw">{}</span>"#, esc(&money(lang, *value, if per { 2 } else { 0 })));
                if !per && listing.listing_type == "RENT" {
                    out.push_str(&format!(
                        r#"<span class="t-meta ms-1 whitespace-nowrap">{}</span>"#,
                        w.e("cell-per-month")
                    ));
                }
                out
            }
            Cell::Number(value) => format!(r#"<span class="whitespace-nowrap">{}</span>"#, esc(&number(lang, *value))),
            Cell::Type(kind) => format!("<span>{}</span>", esc(type_name(w, kind))),
            Cell::YesNo(yes) => format!("<span>{}</span>", w.e(if *yes { "cell-yes" } else { "cell-no" })),
            Cell::Date(iso) => format!(r#"<time datetime="{}">{}</time>"#, esc(iso), esc(&(self.day)(iso))),
            Cell::Change(change) => format!(
                r#"<span class="whitespace-nowrap">{} → {}</span> <span class="t-meta whitespace-nowrap">{}</span><br><time class="t-meta" datetime="{}">{}</time>"#,
                esc(&money(lang, change.old_price, 0)),
                esc(&money(lang, change.new_price, 0)),
                esc(&percent(lang, change.percent)),
                esc(&change.changed_at),
                esc(&(self.day)(&change.changed_at))
            ),
            Cell::Distance(km) => {
                format!(r#"<span class="whitespace-nowrap">{}</span>"#, esc(&format_distance(*km, self.miles)))
            }
            Cell::Afford { affordable, cost, over } => {
                let first = if *affordable {
                    w.get("cell-within-budget").to_owned()
                } else {
                    w.fill("cell-over-budget", &[("amount", &money(lang, *over, 0))])
                };
                let cost = w.fill("cell-monthly-cost", &[("amount", &money(lang, *cost, 0))]);
                format!(r#"<span>{}</span><br><span class="t-meta">{}</span>"#, esc(&first), esc(&cost))
            }
            Cell::Text(text) => format!(r#"<p dir="auto" class="whitespace-pre-wrap break-words">{}</p>"#, esc(text)),
        }
    }

    fn bar(&self, tape: Option<&Tape>, i: usize) -> String {
        let Some(pct) = tape.and_then(|t| t.pct.get(i).copied().flatten()) else { return String::new() };
        let best = tape.is_some_and(|t| t.best[i]);
        let mut out = format!(
            r#"<span class="cs-bar{}" style="--v:{pct};--c:{i}" aria-hidden="true"><i></i></span>"#,
            if best { " is-best" } else { "" }
        );
        if best {
            out.push_str(&format!(
                r#"<span class="cs-best" aria-hidden="true"></span><span class="sr-only">{}</span>"#,
                self.words.e("best-in-row")
            ));
        }
        out
    }

    fn home(&self, i: usize) -> String {
        self.words.fill("home-n", &[("n", &(i + 1).to_string())])
    }

    /// `.cs`: the sheet itself. `view` is the strip's choice on a narrow screen, and none where there is no strip.
    pub fn table(&self, model: &Comparison, view: Option<bool>) -> String {
        let w = self.words;
        let mut out = format!(r#"<div class="cs" style="--n:{}">"#, model.columns.len());
        if let Some(by_row) = view {
            out.push_str(&format!(
                r#"<div class="cs-view">{}</div>"#,
                tabs(
                    "view",
                    w.get("view-label"),
                    [("columns", w.get("view-columns")), ("rows", w.get("view-rows"))],
                    if by_row { "rows" } else { "columns" }
                )
            ));
        }
        if view == Some(true) {
            self.by_row(model, &mut out);
        } else {
            self.by_column(model, &mut out);
        }
        out.push_str("</div>");
        out
    }

    fn by_row(&self, model: &Comparison, out: &mut String) {
        out.push_str(r#"<div class="cs-rows">"#);
        for row in &model.rows {
            let tape = tape(row);
            out.push_str(&format!(
                r#"<section class="cs-block" aria-labelledby="cs-r-{key}"><h3 id="cs-r-{key}" class="cs-rowname">{}</h3><ul>"#,
                self.name_and_note(row.key, tape.as_ref()),
                key = row.key
            ));
            for (i, (cell, listing)) in row.cells.iter().zip(model.columns).enumerate() {
                out.push_str(&format!(
                    r#"<li><span class="cs-who"><b>{}</b> <span dir="auto">{}</span></span><span class="cs-val">{}</span>{}</li>"#,
                    esc(&self.home(i)),
                    esc(&listing.title),
                    self.cell(row.key, cell, listing),
                    self.bar(tape.as_ref(), i)
                ));
            }
            out.push_str("</ul></section>");
        }
        if !model.amenities.is_empty() {
            out.push_str(&format!(
                r#"<section class="cs-block" aria-labelledby="cs-r-amen"><h3 id="cs-r-amen" class="cs-rowname">{}</h3>"#,
                self.words.e("amenities")
            ));
            for (name, has) in &model.amenities {
                let homes: Vec<String> =
                    has.iter().enumerate().filter(|(_, has)| **has).map(|(i, _)| self.home(i)).collect();
                let homes = if homes.is_empty() { "—".to_owned() } else { homes.join(", ") };
                out.push_str(&format!(
                    r#"<div class="cs-amen"><span dir="auto">{}</span><span>{}</span></div>"#,
                    esc(name),
                    esc(&homes)
                ));
            }
            out.push_str("</section>");
        }
        out.push_str("</div>");
    }

    fn by_column(&self, model: &Comparison, out: &mut String) {
        let w = self.words;
        out.push_str(&format!(
            r#"<div role="region" tabindex="0" aria-label="{}" class="cs-scroll overflow-x-auto"><table class="cs-table"><caption class="sr-only">{}</caption><thead><tr><th scope="col" class="cs-corner sticky start-0"><span class="sr-only">{}</span></th>"#,
            w.e("table-region"),
            w.e("table-caption"),
            w.e("col-fact")
        ));
        for (i, listing) in model.columns.iter().enumerate() {
            let (letter, fill, _) = lot(&listing.property_type);
            let photo = match listing.images.first() {
                Some(src) => format!(
                    r#"<img src="{}" alt="" loading="eager" decoding="async" data-type="{}">"#,
                    esc(src),
                    esc(&listing.property_type)
                ),
                None => elevation(&listing.property_type),
            };
            let remove = w.fill("remove-column", &[("title", &listing.title)]);
            let city: Vec<&str> =
                [listing.city.as_str(), &listing.state].into_iter().filter(|s| !s.is_empty()).collect();
            let gone = if listing.status == "ACTIVE" {
                String::new()
            } else {
                format!(r#"<p class="cs-gone">{}</p>"#, w.e("no-longer-listed"))
            };
            out.push_str(&format!(
                r#"<th scope="col" class="cs-head hm-lot-{fill}"><div class="cs-type"><span>{}</span><span class="cs-lot"><i class="cs-chip" aria-hidden="true">{letter}</i>{}</span></div><div class="cs-photo">{photo}</div><div class="cs-title"><a href="/homes/listing/{id}"><span dir="auto">{}</span></a><button type="button" class="{REMOVE}" data-slot="button" data-remove="{id}" aria-label="{}">{}</button></div><p class="cs-city" dir="auto">{}</p>{gone}</th>"#,
                esc(&self.home(i)),
                esc(type_name(w, &listing.property_type)),
                esc(&listing.title),
                esc(&remove),
                markup(Icon::X, ""),
                esc(&city.join(", ")),
                id = esc(&listing.id),
            ));
        }
        out.push_str("</tr></thead><tbody>");
        for row in &model.rows {
            let tape = tape(row);
            out.push_str(&format!(
                r#"<tr><th scope="row" class="cs-label sticky start-0">{}</th>"#,
                self.name_and_note(row.key, tape.as_ref())
            ));
            for (i, (cell, listing)) in row.cells.iter().zip(model.columns).enumerate() {
                let win = if tape.as_ref().is_some_and(|t| t.best[i]) { r#" class="cs-win""# } else { "" };
                out.push_str(&format!(
                    r#"<td{win}><span class="cs-val">{}</span>{}</td>"#,
                    self.cell(row.key, cell, listing),
                    self.bar(tape.as_ref(), i)
                ));
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody>");
        if !model.amenities.is_empty() {
            out.push_str(&format!(
                r#"<tbody><tr><th scope="colgroup" colspan="{}" class="cs-group sticky start-0">{}</th></tr>"#,
                model.columns.len() + 1,
                w.e("amenities")
            ));
            for (name, has) in &model.amenities {
                out.push_str(&format!(
                    r#"<tr><th scope="row" class="cs-label cs-plain sticky start-0"><span dir="auto">{}</span></th>"#,
                    esc(name)
                ));
                for has in has {
                    let said = if *has {
                        format!(
                            r#"{}<span class="sr-only">{}</span>"#,
                            markup(Icon::Check, "size-4"),
                            w.e("amenity-yes")
                        )
                    } else {
                        format!(
                            r#"<span aria-hidden="true">—</span><span class="sr-only">{}</span>"#,
                            w.e("amenity-no")
                        )
                    };
                    out.push_str(&format!("<td>{said}</td>"));
                }
                out.push_str("</tr>");
            }
            out.push_str("</tbody>");
        }
        out.push_str("</table></div>");
    }
}

/// A ghost button of the smallest icon size.
const REMOVE: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border border-transparent text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg]:shrink-0 aria-invalid:border-site-danger text-site-text hover:bg-site-bg-subtle size-7 pointer-coarse:size-11 [&_svg:not([class*='size-'])]:size-3";

/// The line above the headline: the sheet's number, how many homes and the day.
pub fn sheet_line(w: &Words, count: usize, date: &str) -> String {
    let note = w.fill(&format!("note-{}", count.min(MAX_COMPARE)), &[("date", date)]);
    format!("{}<span> · {}</span>", w.e("sheet-ref"), esc(&note))
}

/// A sheet of grey bars with a message on it: the page before there is anything to compare.
pub fn ghost(w: &Words, ids: usize, heading: &str, text: &str, action: &str) -> String {
    let columns = (if ids == 0 { 3 } else { ids }).clamp(2, MAX_COMPARE);
    let mut out = format!(
        r#"<div class="cs-ghostwrap"><div class="cs-ghost" aria-hidden="true" style="--n:{columns}"><div class="cs-g-row cs-g-head"><span></span>{}</div>"#,
        r#"<span class="cs-g-photo"></span>"#.repeat(columns)
    );
    for r in 0..7 {
        out.push_str(r#"<div class="cs-g-row"><span class="cs-g-label"></span>"#);
        for i in 0..columns {
            out.push_str(&format!(
                r#"<span class="cs-g-cell"><i style="width:{}%"></i></span>"#,
                30 + (r * 37 + i * 23) % 60
            ));
        }
        out.push_str("</div>");
    }
    out.push_str(&format!(r#"</div><div class="cs-prompt"><h2>{}</h2>"#, esc(heading)));
    if !text.is_empty() {
        out.push_str(&format!("<p>{}</p>", esc(text)));
    }
    if !action.is_empty() {
        out.push_str(&format!(r#"<div class="cs-prompt-act">{action}</div>"#));
    }
    let _ = w;
    out.push_str("</div></div>");
    out
}

pub fn choose_homes(w: &Words) -> String {
    format!(r#"<a href="/homes/manage?tab=saved" class="cs-btn">{}</a>"#, w.e("choose-homes"))
}

/// The ghost for a member who has chosen none.
pub fn empty(w: &Words) -> String {
    ghost(w, 0, w.get("empty-title"), &w.fill("empty-desc", &[("max", "4")]), &choose_homes(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(id: &str, price: f64, sqft: Option<f64>, beds: f64, pool: &str) -> Listing {
        Listing {
            id: id.into(),
            price,
            sqft,
            beds,
            baths: 1.0,
            listing_type: "RENT".into(),
            property_type: "HOUSE".into(),
            status: "ACTIVE".into(),
            pets_allowed: true,
            lat: 47.6,
            lng: -122.3,
            amenities: vec![" Gym".into(), pool.into()],
            ..Listing::default()
        }
    }

    // The numbers are what the TypeScript in lib/homes gave for the same input.
    #[test]
    fn affordability_is_the_typescripts() {
        let income = Income::parse(r#"{"annualIncome":96000,"monthlyDebts":350,"downPayment":40000,"monthlyHoa":120}"#);
        assert_eq!(income.assess(2400.0, false), Some((false, 2400.0, 350.0)));
        let (ok, cost, over) = income.assess(425_000.0, true).unwrap();
        assert!(!ok && (cost - 3_093.045_223_781_249_7).abs() < 1e-9 && (over - 1_043.045_223_781_249_7).abs() < 1e-9);
        assert_eq!(Income::default().assess(2400.0, false), None);
    }

    #[test]
    fn distance_is_the_typescripts() {
        assert!((distance((47.6062, -122.3321), (47.6205, -122.3493)) - 2.047_119_373_652_717).abs() < 1e-12);
        assert_eq!(format_distance(12.34, true), "7.7 mi");
        assert_eq!((format_distance(0.1, true), format_distance(4.2, false)), ("< 0.1 mi".into(), "4.2 km".into()));
    }

    #[test]
    fn a_comparison_is_the_typescripts() {
        let data = Data {
            listings: vec![
                home("a", 2000.0, Some(800.0), 2.0, "pool"),
                home("b", 2600.0, Some(1300.0), 3.0, "Pool"),
                home("c", 2300.0, None, 2.0, "Pool"),
            ],
            ..Data::default()
        };
        let place = Place { label: "w".into(), lat: 47.62, lng: -122.35 };
        let model = build(&data, Some(&place), Income { annual: 96_000.0, ..Income::default() });
        let keys: Vec<&str> = model.rows.iter().map(|r| r.key).collect();
        assert_eq!(keys.join(","), "price,perSqft,lastChange,beds,baths,sqft,type,pets,available,distance,afford,note");
        let price = tape(&model.rows[0]).unwrap();
        assert_eq!((price.pct, price.best), (vec![Some(12.0), Some(100.0), Some(56.0)], vec![true, false, false]));
        let per = tape(&model.rows[1]).unwrap();
        assert_eq!((per.pct, per.best), (vec![Some(100.0), Some(12.0), None], vec![false, true, false]));
        assert_eq!(model.amenities, vec![("Gym".to_owned(), vec![true; 3]), ("pool".to_owned(), vec![true; 3])]);
    }

    #[test]
    fn ids_collapse_and_drop_the_bad() {
        assert_eq!(parse_ids("a, b,a,,<x>,c"), ["a", "b", "c"]);
    }
}
