//! What the school page's public answers hold (`medschools.contract.ts`), the addresses they are asked at, and how
//! their dates and numbers are written.

use serde::Deserialize;
use site_ui::address::{href, segment};
use site_ui::dates::Moment;

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct School {
    pub slug: String,
    pub name: String,
    pub short_name: String,
    pub degree: String,
    pub city: String,
    pub state: String,
    pub website: Option<String>,
    pub admissions_url: Option<String>,
    pub mdphd_url: Option<String>,
    pub interview_format: Option<String>,
    pub interview_type: Option<String>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SourceLink {
    pub source: String,
    pub href: String,
    pub scope: String,
    pub cycle_year: Option<i64>,
}

#[derive(Deserialize, Clone)]
pub struct Detail {
    pub school: School,
    #[serde(default)]
    pub links: Vec<SourceLink>,
}

#[derive(Deserialize, Clone)]
pub struct DayCount {
    pub date: String,
    pub count: f64,
}

#[derive(Deserialize, Clone)]
pub struct Series {
    pub source: String,
    #[serde(default)]
    pub days: Vec<DayCount>,
    pub total: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TypeSeries {
    pub event_type: String,
    pub primary: Option<String>,
    pub sources: Vec<Series>,
}

impl TypeSeries {
    /// The primary source's series, else the first.
    pub fn main(&self) -> Option<&Series> {
        self.sources.iter().find(|s| Some(&s.source) == self.primary.as_ref()).or(self.sources.first())
    }
}

#[derive(Deserialize, Clone)]
pub struct Total {
    pub source: String,
    pub total: f64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct OtherTotal {
    pub event_type: String,
    pub sources: Vec<Total>,
}

#[derive(Deserialize, Clone)]
pub struct Wave {
    pub date: String,
    pub count: usize,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub cycle_year: i64,
    pub day_zero_on: String,
    #[serde(default)]
    pub day_zero_estimated: bool,
    pub types: Vec<TypeSeries>,
    #[serde(default)]
    pub other_totals: Vec<OtherTotal>,
    #[serde(default)]
    pub unreported_program: usize,
    #[serde(default)]
    pub unreported_program_source: Option<String>,
    #[serde(default)]
    pub waves: Vec<Wave>,
}

#[derive(Deserialize, Clone, Copy)]
pub struct Point {
    pub day: f64,
    pub cumulative: f64,
}

#[derive(Deserialize, Clone)]
pub struct CycleSeries {
    pub source: String,
    pub points: Vec<Point>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Cycle {
    pub cycle_year: i64,
    pub day_zero_on: String,
    #[serde(default)]
    pub day_zero_estimated: bool,
    pub sources: Vec<CycleSeries>,
}

#[derive(Deserialize)]
pub struct History {
    pub cycles: Vec<Cycle>,
}

#[derive(Deserialize, Clone, Copy)]
pub struct Band {
    pub day: f64,
    pub p10: f64,
    pub p50: f64,
    pub p90: f64,
}

#[derive(Deserialize, Clone)]
pub struct Quantiles<T> {
    pub p10: T,
    pub p50: T,
    pub p90: T,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total: Quantiles<f64>,
    pub half_on: Quantiles<String>,
}

#[derive(Deserialize, Clone)]
pub struct Basis {
    pub source: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Forecast {
    pub cycle_year: i64,
    pub day_zero_on: String,
    #[serde(default)]
    pub day_zero_estimated: bool,
    /// `ready`, `early`, `no-history`, `no-data`, `pending`.
    pub status: String,
    pub source: Option<String>,
    pub as_of: Option<String>,
    #[serde(default)]
    pub observed: Vec<Point>,
    #[serde(default)]
    pub band: Vec<Band>,
    pub summary: Option<Summary>,
    #[serde(default)]
    pub basis: Vec<Basis>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ArrivalCycle {
    pub cycle_year: i64,
    pub count: f64,
    pub first_on: String,
    pub median_on: String,
}

#[derive(Deserialize, Clone)]
pub struct Arrivals {
    pub total: f64,
    pub weekdays: Vec<f64>,
    pub hours: Vec<f64>,
    #[serde(default)]
    pub cycles: Vec<ArrivalCycle>,
}

/* ------------------------- addresses ------------------------- */

fn of_school(slug: &str, rest: &str, query: &[(&str, Option<&str>)]) -> String {
    href(&["/api/medschools/schools/", &segment(slug), rest].concat(), query)
}

pub fn detail_path(slug: &str) -> String {
    of_school(slug, "", &[])
}

pub fn facts_path(slug: &str) -> String {
    of_school(slug, "/facts", &[])
}

pub fn activity_path(slug: &str, program: &str, cycle: Option<i64>, source: Option<&str>) -> String {
    let cycle = cycle.map(|c| c.to_string());
    of_school(slug, "/activity", &[("program", Some(program)), ("cycle", cycle.as_deref()), ("source", source)])
}

pub fn history_path(slug: &str, program: &str, kind: &str) -> String {
    of_school(slug, "/history", &[("program", Some(program)), ("type", Some(kind))])
}

pub fn forecast_path(slug: &str, program: &str, kind: &str, source: Option<&str>) -> String {
    of_school(slug, "/forecast", &[("program", Some(program)), ("type", Some(kind)), ("source", source)])
}

pub fn arrivals_path(slug: &str, program: &str, kind: &str) -> String {
    of_school(slug, "/arrivals", &[("program", Some(program)), ("type", Some(kind))])
}

/* ------------------------- writing ------------------------- */

/// The calendar day of a `YYYY-MM-DD`: "Nov 4", or "Nov 4, 2026" with the year.
pub fn day(date: &str, year: bool) -> String {
    let Some(moment) = Moment::read(&format!("{date}T00:00:00Z")) else { return date.to_owned() };
    #[cfg(feature = "hydrate")]
    {
        let options = js_sys::Object::new();
        let set = |name: &str, value: &str| {
            let _ = js_sys::Reflect::set(&options, &name.into(), &value.into());
        };
        set("month", "short");
        set("day", "numeric");
        set("timeZone", "UTC");
        if year {
            set("year", "numeric");
        }
        let at = js_sys::Date::new(&(moment.ms() as f64).into());
        at.to_locale_date_string(site_ui::i18n::Locale::current().code, &options).into()
    }
    #[cfg(not(feature = "hydrate"))]
    {
        use site_ui::dates::Day;
        moment.day(if year { Day::Medium } else { Day::Short })
    }
}

/// A whole number, grouped as the page's language writes it.
pub fn number(value: f64) -> String {
    let value = value.round();
    #[cfg(feature = "hydrate")]
    return js_sys::Number::from(value).to_locale_string(site_ui::i18n::Locale::current().code).into();
    #[cfg(not(feature = "hydrate"))]
    {
        let digits = format!("{}", value.abs() as u64);
        let mut out = String::from(if value < 0.0 { "-" } else { "" });
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        out
    }
}

/// "2026–2027" for entry year 2027, isolated so a right-to-left sentence keeps the years in order.
pub fn cycle_label(year: i64) -> String {
    format!("\u{2066}{}\u{2013}{year}\u{2069}", year - 1)
}
