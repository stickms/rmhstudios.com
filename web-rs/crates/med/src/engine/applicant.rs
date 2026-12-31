//! A member's own applicant stats (`engine/applicant.ts`) and the form's draft of them (`ui/stats/draft.ts`): what the
//! fields hold, as typed, and the two conversions, from the stored stats and to the `PUT` body. The rules are the
//! server's, so the form refuses what it would.

use serde::{Deserialize, Serialize};

pub const HOURS_CATEGORIES: [&str; 7] =
    ["CLINICAL", "RESEARCH", "VOLUNTEER_CLINICAL", "VOLUNTEER_NONCLINICAL", "SHADOWING", "LEADERSHIP", "TEACHING"];
pub const MISSIONS: [&str; 8] = [
    "research",
    "primary-care",
    "rural",
    "underserved",
    "urban",
    "global-health",
    "public-health",
    "academic-medicine",
];
pub const POSTBACC_TYPES: [&str; 2] = ["FORMAL", "INFORMAL"];
pub const GRADUATE_TYPES: [&str; 3] = ["SMP", "MASTERS", "OTHER"];

pub const MAX_ATTEMPTS: usize = 8;
pub const MAX_ACTIVITIES_PER_CATEGORY: usize = 10;
pub const MAX_NOTE: u32 = 300;
pub const MAX_TITLE: u32 = 80;
const MAX_HOURS: i64 = 20_000;
const MAX_COUNT: i64 = 500;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct McatAttempt {
    pub year: i64,
    pub month: i64,
    pub day: Option<i64>,
    pub total: Option<i64>,
    pub cpbs: Option<i64>,
    pub cars: Option<i64>,
    pub bbls: Option<i64>,
    pub psbb: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpa {
    pub cumulative: Option<f64>,
    pub science: Option<f64>,
    pub postbacc: Option<f64>,
    pub postbacc_type: Option<String>,
    pub graduate: Option<f64>,
    pub graduate_type: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Activity {
    pub title: String,
    pub hours: Option<i64>,
    pub note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hours {
    pub category: String,
    pub hours: Option<i64>,
    pub note: Option<String>,
    #[serde(default)]
    pub activities: Vec<Activity>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stats {
    pub mcat: Vec<McatAttempt>,
    pub gpa: Gpa,
    pub hours: Vec<Hours>,
    pub missions: Vec<String>,
    pub publications: Option<i64>,
    pub presentations: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Body {
    pub mcat: Vec<McatAttempt>,
    pub gpa: Gpa,
    pub hours: Vec<Hours>,
    pub home_state: Option<String>,
    pub missions: Vec<String>,
    pub publications: Option<i64>,
    pub presentations: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AttemptDraft {
    /// `YYYY-MM`, the native month field's value.
    pub month: String,
    pub day: String,
    pub total: String,
    pub cpbs: String,
    pub cars: String,
    pub bbls: String,
    pub psbb: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActivityDraft {
    pub title: String,
    pub hours: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HoursDraft {
    pub hours: String,
    pub note: String,
    pub activities: Vec<ActivityDraft>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Draft {
    pub mcat: Vec<AttemptDraft>,
    pub cumulative: String,
    pub science: String,
    pub postbacc: String,
    pub postbacc_type: String,
    pub graduate: String,
    pub graduate_type: String,
    /// In the order of [`HOURS_CATEGORIES`].
    pub hours: [HoursDraft; 7],
    pub home_state: String,
    pub missions: Vec<String>,
    pub publications: String,
    pub presentations: String,
}

/// A problem the form shows next to a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Date,
    Section,
    Total,
    Sum,
    Empty,
    Gpa,
    Number,
    Title,
}

/// Keys: `mcat.<i>`, `gpa.<field>`, `hours.<category>`, `count.<field>`, in the order they were found.
pub type Problems = Vec<(String, Problem)>;

pub fn draft_of(stats: Option<&Stats>, home_state: Option<&str>) -> Draft {
    let s = |n: Option<i64>| n.map(|n| n.to_string()).unwrap_or_default();
    let g = stats.map(|st| st.gpa.clone()).unwrap_or_default();
    let fixed = |n: Option<f64>| n.map(|n| format!("{n:.2}")).unwrap_or_default();
    Draft {
        mcat: stats
            .map(|st| {
                st.mcat
                    .iter()
                    .map(|a| AttemptDraft {
                        month: format!("{}-{:02}", a.year, a.month),
                        day: s(a.day),
                        total: s(a.total),
                        cpbs: s(a.cpbs),
                        cars: s(a.cars),
                        bbls: s(a.bbls),
                        psbb: s(a.psbb),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        cumulative: fixed(g.cumulative),
        science: fixed(g.science),
        postbacc: fixed(g.postbacc),
        postbacc_type: g.postbacc_type.unwrap_or_default(),
        graduate: fixed(g.graduate),
        graduate_type: g.graduate_type.unwrap_or_default(),
        hours: std::array::from_fn(|i| {
            let row = stats.and_then(|st| st.hours.iter().find(|h| h.category == HOURS_CATEGORIES[i]));
            HoursDraft {
                hours: s(row.and_then(|h| h.hours)),
                note: row.and_then(|h| h.note.clone()).unwrap_or_default(),
                activities: row
                    .map(|h| {
                        h.activities
                            .iter()
                            .map(|a| ActivityDraft {
                                title: a.title.clone(),
                                hours: s(a.hours),
                                note: a.note.clone().unwrap_or_default(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            }
        }),
        home_state: home_state.unwrap_or_default().to_owned(),
        missions: stats.map(|st| st.missions.clone()).unwrap_or_default(),
        publications: s(stats.and_then(|st| st.publications)),
        presentations: s(stats.and_then(|st| st.presentations)),
    }
}

/// `Ok(None)` for an empty field, `Err` for anything that is not digits.
fn whole(text: &str) -> Result<Option<i64>, ()> {
    let v = text.trim();
    if v.is_empty() {
        return Ok(None);
    }
    if !v.bytes().all(|b| b.is_ascii_digit()) {
        return Err(());
    }
    Ok(Some(v.parse().unwrap_or(i64::MAX)))
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn sections(a: &McatAttempt) -> [Option<i64>; 4] {
    [a.cpbs, a.cars, a.bbls, a.psbb]
}

pub fn attempt_problem(a: &McatAttempt) -> Option<Problem> {
    if !(2010..=2100).contains(&a.year) || !(1..=12).contains(&a.month) {
        return Some(Problem::Date);
    }
    if a.day.is_some_and(|d| d < 1 || d > days_in_month(a.year, a.month)) {
        return Some(Problem::Date);
    }
    let parts = sections(a);
    if parts.iter().flatten().any(|v| !(118..=132).contains(v)) {
        return Some(Problem::Section);
    }
    if a.total.is_some_and(|t| !(472..=528).contains(&t)) {
        return Some(Problem::Total);
    }
    let all = parts.iter().all(Option::is_some);
    if a.total.is_none() && !all {
        return Some(Problem::Empty);
    }
    (all && a.total.is_some_and(|t| t != parts.iter().flatten().sum::<i64>())).then_some(Problem::Sum)
}

/// The attempt as stored: a missing total with all four sections is their sum.
fn with_total(mut a: McatAttempt) -> McatAttempt {
    let parts = sections(&a);
    if a.total.is_none() && parts.iter().all(Option::is_some) {
        a.total = Some(parts.iter().flatten().sum());
    }
    a
}

/// `^\d(\.\d{1,2})?$` and within 0 to 4.
fn gpa_of(text: &str) -> Option<f64> {
    let b = text.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let shaped = match b.len() {
        1 => digit(0),
        3 => digit(0) && b[1] == b'.' && digit(2),
        4 => digit(0) && b[1] == b'.' && digit(2) && digit(3),
        _ => false,
    };
    text.parse::<f64>().ok().filter(|n| shaped && (0.0..=4.0).contains(n))
}

/// The `PUT` body, or the problems that stop it.
pub fn body_of(d: &Draft) -> Result<Body, Problems> {
    let mut problems: Problems = Vec::new();
    fn set(problems: &mut Problems, key: String, problem: Problem) {
        match problems.iter_mut().find(|(k, _)| *k == key) {
            Some(entry) => entry.1 = problem,
            None => problems.push((key, problem)),
        }
    }
    let mut mcat = Vec::new();
    for (i, a) in d.mcat.iter().enumerate() {
        let fields = [&a.month, &a.day, &a.total, &a.cpbs, &a.cars, &a.bbls, &a.psbb];
        if fields.iter().all(|v| v.trim().is_empty()) {
            continue;
        }
        let month = a.month.trim();
        let when = (month.len() == 7 && month.is_ascii() && &month[4..5] == "-")
            .then(|| (whole(&month[..4]), whole(&month[5..])))
            .and_then(|(y, m)| Some((y.ok()??, m.ok()??)));
        let numbers: Result<Vec<Option<i64>>, ()> = fields[1..].iter().map(|v| whole(v)).collect();
        let (Some((year, month)), Ok(n)) = (when, numbers) else {
            set(&mut problems, format!("mcat.{i}"), if when.is_some() { Problem::Section } else { Problem::Date });
            continue;
        };
        let attempt =
            McatAttempt { year, month, day: n[0], total: n[1], cpbs: n[2], cars: n[3], bbls: n[4], psbb: n[5] };
        match attempt_problem(&attempt) {
            Some(problem) => set(&mut problems, format!("mcat.{i}"), problem),
            None => mcat.push(with_total(attempt)),
        }
    }
    let mut gpa = |key: &str, text: &str| {
        let v = text.trim();
        if v.is_empty() {
            return None;
        }
        let n = gpa_of(v);
        if n.is_none() {
            set(&mut problems, format!("gpa.{key}"), Problem::Gpa);
        }
        n
    };
    let kind = |v: &str| (!v.is_empty()).then(|| v.to_owned());
    let g = Gpa {
        cumulative: gpa("cumulative", &d.cumulative),
        science: gpa("science", &d.science),
        postbacc: gpa("postbacc", &d.postbacc),
        postbacc_type: kind(&d.postbacc_type),
        graduate: gpa("graduate", &d.graduate),
        graduate_type: kind(&d.graduate_type),
    };
    let note = |v: &str| kind(v.trim());
    let mut hours = Vec::new();
    for (i, category) in HOURS_CATEGORIES.iter().enumerate() {
        let h = &d.hours[i];
        let key = format!("hours.{category}");
        let n = match whole(&h.hours) {
            Ok(n) if n.is_none_or(|n| n <= MAX_HOURS) => n,
            _ => {
                set(&mut problems, key, Problem::Number);
                continue;
            }
        };
        let mut activities = Vec::new();
        for a in &h.activities {
            if a.title.trim().is_empty() && a.hours.trim().is_empty() && a.note.trim().is_empty() {
                continue;
            }
            let spent = whole(&a.hours);
            if a.title.trim().is_empty() {
                set(&mut problems, key.clone(), Problem::Title);
                continue;
            }
            match spent {
                Ok(spent) if spent.is_none_or(|n| n <= MAX_HOURS) => {
                    activities.push(Activity { title: a.title.trim().to_owned(), hours: spent, note: note(&a.note) });
                }
                _ => set(&mut problems, key.clone(), Problem::Number),
            }
        }
        if n.is_some() || !h.note.trim().is_empty() || !activities.is_empty() {
            hours.push(Hours { category: (*category).to_owned(), hours: n, note: note(&h.note), activities });
        }
    }
    let mut count = |key: &str, text: &str| match whole(text) {
        Ok(n) if n.is_none_or(|n| n <= MAX_COUNT) => n,
        _ => {
            set(&mut problems, format!("count.{key}"), Problem::Number);
            None
        }
    };
    let publications = count("publications", &d.publications);
    let presentations = count("presentations", &d.presentations);
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(Body {
        mcat,
        gpa: g,
        hours,
        home_state: kind(&d.home_state),
        missions: d.missions.clone(),
        publications,
        presentations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attempt(month: &str, total: &str, sections: [&str; 4]) -> Draft {
        let mut d = Draft::default();
        let [cpbs, cars, bbls, psbb] = sections.map(str::to_owned);
        d.mcat.push(AttemptDraft {
            month: month.into(),
            total: total.into(),
            cpbs,
            cars,
            bbls,
            psbb,
            ..Default::default()
        });
        d
    }

    #[test]
    fn attempts_follow_the_server() {
        let sum = body_of(&attempt("2026-05", "", ["128", "127", "129", "128"])).unwrap();
        assert_eq!(sum.mcat[0].total, Some(512));
        let of = |d: Draft| body_of(&d).unwrap_err()[0].1;
        assert_eq!(of(attempt("2026-05", "500", ["128", "127", "129", "128"])), Problem::Sum);
        assert_eq!(of(attempt("", "510", ["", "", "", ""])), Problem::Date);
        assert_eq!(of(attempt("2026-05", "", ["128", "", "", ""])), Problem::Empty);
        assert_eq!(of(attempt("2026-05", "5x0", ["", "", "", ""])), Problem::Section);
        assert_eq!(of(attempt("2026-05", "471", ["", "", "", ""])), Problem::Total);
        assert!(body_of(&attempt("", "", ["", "", "", ""])).unwrap().mcat.is_empty());
    }

    #[test]
    fn gpas_and_activities() {
        let mut d = Draft { cumulative: "3.8".into(), science: "4.01".into(), ..Default::default() };
        d.hours[0].activities.push(ActivityDraft { hours: "3".into(), ..Default::default() });
        let problems = body_of(&d).unwrap_err();
        assert_eq!(problems, [("gpa.science".into(), Problem::Gpa), ("hours.CLINICAL".into(), Problem::Title)]);
    }
}
