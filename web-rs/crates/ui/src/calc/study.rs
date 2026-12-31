//! /rmhstudy without a browser: the day arithmetic of its history (`lib/rmhstudy/history.ts`), the exam planner
//! (`lib/rmhstudy/exam-planner.ts`) and the planner's markup, which the server and the browser both write.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::calc::html::esc;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::Icon;

const DAY_MS: i64 = 86_400_000;

/// An icon as html, hidden from a screen reader.
pub fn icon_html((name, shapes): (&str, &str), class: &str) -> String {
    [
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class=""#,
        name,
        " ",
        class,
        r#"" aria-hidden="true">"#,
        shapes,
        "</svg>",
    ]
    .concat()
}

/// [`icon_html`] of one icon, read while compiling so that no other is carried into the browser.
#[macro_export]
macro_rules! study_icon {
    ($icon:expr, $class:expr) => {{
        const DATA: (&str, &str) = $icon.data();
        $crate::calc::study::icon_html(DATA, $class)
    }};
}

fn day_ms(key: &str) -> i64 {
    Moment::read(&[key, "T00:00:00Z"].concat()).map_or(0, Moment::ms)
}

/// A `YYYY-MM-DD` key, `n` days on.
pub fn add_days(key: &str, n: i64) -> String {
    let mut iso = Moment::from_ms(day_ms(key) + n * DAY_MS).iso();
    iso.truncate(10);
    iso
}

/// `getUTCDay` of a day key: 0 is Sunday.
pub fn weekday(key: &str) -> usize {
    (day_ms(key).div_euclid(DAY_MS) + 4).rem_euclid(7) as usize
}

/// The first day of the week holding `key`.
pub fn week_start(key: &str, first_day: usize) -> String {
    add_days(key, -(((weekday(key) + 7 - first_day) % 7) as i64))
}

/// `heatLevel` in `lib/profile/activity.ts`.
pub fn heat_level(count: f64, max: f64) -> usize {
    if count <= 0.0 || max <= 0.0 {
        return 0;
    }
    let r = count / max;
    if r > 0.75 {
        4
    } else if r > 0.5 {
        3
    } else if r > 0.25 {
        2
    } else {
        1
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Topic {
    pub id: String,
    pub name: String,
    pub hours: f64,
    pub confidence: f64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    #[serde(default, skip_serializing)]
    pub id: Option<String>,
    pub title: String,
    pub exam_date: String,
    pub topics: Vec<Topic>,
    pub hours_by_weekday: Vec<f64>,
}

impl Draft {
    pub fn blank(topic_id: String) -> Self {
        Self {
            id: None,
            title: String::new(),
            exam_date: String::new(),
            topics: vec![Topic::new(topic_id)],
            hours_by_weekday: vec![1.0, 2.0, 2.0, 2.0, 2.0, 2.0, 1.0],
        }
    }

    pub fn can_save(&self, busy: bool) -> bool {
        !busy && !self.exam_date.is_empty() && self.topics.iter().all(|x| !x.name.trim().is_empty())
    }
}

impl Topic {
    pub fn new(id: String) -> Self {
        Self { id, name: String::new(), hours: 4.0, confidence: 0.5 }
    }
}

pub struct PlanDay {
    pub date: String,
    /// `"review"` or a topic's id, and its minutes.
    pub blocks: Vec<(String, f64)>,
}

pub struct Plan {
    pub days: Vec<PlanDay>,
    pub shortfall_hours: f64,
}

const BLOCK_MIN: f64 = 30.0;

fn capacity(date: &str, hours: &[f64]) -> f64 {
    (hours.get(weekday(date)).copied().unwrap_or(0.0) * 60.0 / BLOCK_MIN).floor() * BLOCK_MIN
}

/// `planExam`: `today` is the first study day, and nothing is planned on `exam_day`.
pub fn plan_exam(today: &str, exam_day: &str, topics: &[Topic], hours: &[f64]) -> Plan {
    let mut days: Vec<PlanDay> = Vec::new();
    let mut date = today.to_owned();
    while date.as_str() < exam_day && days.len() < 366 {
        let next = add_days(&date, 1);
        days.push(PlanDay { date, blocks: Vec::new() });
        date = next;
    }
    // A `Map` by id: a repeated id keeps its first place and its last value.
    let mut left: Vec<(&str, f64)> = Vec::new();
    for topic in topics {
        let need = topic.hours.max(0.0) * (1.0 - 0.5 * topic.confidence.clamp(0.0, 1.0)) * 60.0;
        match left.iter_mut().find(|(id, _)| *id == topic.id) {
            Some(held) => held.1 = need,
            None => left.push((&topic.id, need)),
        }
    }
    let review = (days.len() >= 2).then(|| days.len() - 1);
    for day in days.iter_mut().take(review.unwrap_or(usize::MAX)) {
        let mut room = capacity(&day.date, hours);
        let mut last: Option<usize> = None;
        while room >= BLOCK_MIN {
            // The most need left, the first of equals; not the same topic twice running while another needs time.
            let most = |skip: Option<usize>| {
                let mut best: Option<usize> = None;
                for (at, (_, mins)) in left.iter().enumerate() {
                    if *mins > 0.0 && Some(at) != skip && best.is_none_or(|b| *mins > left[b].1) {
                        best = Some(at);
                    }
                }
                best
            };
            let Some(at) = most(last).or_else(|| most(None)) else { break };
            let (id, mins) = left[at];
            let take = BLOCK_MIN.min((mins / 5.0).ceil() * 5.0);
            match day.blocks.last_mut() {
                Some(block) if block.0 == id => block.1 += take,
                _ => day.blocks.push((id.to_owned(), take)),
            }
            left[at].1 = mins - take;
            room -= BLOCK_MIN;
            last = Some(at);
        }
    }
    if let Some(at) = review {
        let room = capacity(&days[at].date, hours);
        if room > 0.0 {
            days[at].blocks.push(("review".to_owned(), room));
        }
    }
    let remaining: f64 = left.iter().map(|(_, m)| m.max(0.0)).sum();
    Plan { days, shortfall_hours: (remaining / 60.0 * 10.0 + 0.5).floor() / 10.0 }
}

const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg]:shrink-0 aria-invalid:border-site-danger";
const DEFAULT: &str = "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle";
const PRIMARY: &str = "border-transparent bg-site-accent text-site-accent-fg hover:opacity-88";
const GHOST: &str = "border-transparent text-site-text hover:bg-site-bg-subtle";

/// `components/ui/button.tsx`, as html. `variant` and `size` are its names; `attrs` is written into the tag.
pub fn button(variant: &str, size: &str, attrs: &str, inner: &str) -> String {
    let colours = match variant {
        "primary" => PRIMARY,
        "ghost" => GHOST,
        _ => DEFAULT,
    };
    let shape = match size {
        "xs" => "h-7 gap-1 px-3 text-xs pointer-coarse:h-11 has-[>svg]:px-2 [&_svg:not([class*='size-'])]:size-3",
        "icon-sm" => "size-9 pointer-coarse:size-11 [&_svg:not([class*='size-'])]:size-4",
        "icon-xs" => "size-7 pointer-coarse:size-11 [&_svg:not([class*='size-'])]:size-3",
        _ => "h-9 px-4 pointer-coarse:h-11 has-[>svg]:px-3 [&_svg:not([class*='size-'])]:size-4",
    };
    let mut out = String::new();
    let _ = write!(
        out,
        r#"<button data-slot="button" data-variant="{variant}" data-size="{size}" class="{BUTTON} {colours} {shape}" {attrs}>{inner}</button>"#
    );
    out
}

pub const FIELD: &str = "surface-field h-10 rounded-app-sm px-3 text-sm text-app-text";

/// The planner under its heading: the plans, the form, and where the day-by-day plan goes. `num` writes a number.
pub fn planner(draft: &Draft, saved: &[(String, String)], today: &str, num: &dyn Fn(f64) -> String) -> String {
    let t = use_t("f-tools");
    let mut o = String::new();
    let _ = write!(
        o,
        r#"<div class="flex flex-wrap items-center gap-2"><select aria-label="{}" class="{FIELD}" data-field="pick">"#,
        esc(t.s("plan-pick", "Choose a plan"))
    );
    if draft.id.is_none() {
        let _ = write!(o, r#"<option value="">{}</option>"#, esc(t.s("plan-unsaved", "Unsaved plan")));
    }
    for (id, title) in saved {
        let selected = if draft.id.as_deref() == Some(id) { " selected" } else { "" };
        let _ = write!(o, r#"<option value="{}"{selected}>{}</option>"#, esc(id), esc(title));
    }
    o.push_str("</select>");
    let new = [study_icon!(Icon::Plus, ""), esc(t.s("plan-new", "New plan"))].join(" ");
    o.push_str(&button("default", "sm", r#"type="button" data-do="new""#, &new));
    if draft.id.is_some() {
        let attrs =
            format!(r#"type="button" data-do="delete" aria-label="{}""#, esc(t.s("plan-delete", "Delete plan")));
        o.push_str(&button("ghost", "icon-sm", &attrs, &study_icon!(Icon::Trash2, "")));
    }
    let _ = write!(
        o,
        r#"</div><section class="surface-panel space-y-4 rounded-app p-4"><div class="grid gap-3 sm:grid-cols-2"><label class="space-y-1 text-sm"><span class="text-app-text-muted">{}</span><input class="{FIELD} w-full" maxlength="120" data-field="title" value="{}"></label><label class="space-y-1 text-sm"><span class="text-app-text-muted">{}</span><input type="date" class="{FIELD} w-full" min="{today}" data-field="examDate" value="{}"></label></div><fieldset class="space-y-2"><legend class="text-sm font-medium">{}</legend>"#,
        esc(t.s("plan-title", "Plan name")),
        esc(&draft.title),
        esc(t.s("plan-exam-date", "Exam date")),
        esc(&draft.exam_date),
        esc(t.s("plan-topics", "Topics")),
    );
    let name = esc(t.s("plan-topic-name", "Topic name"));
    let hours = esc(t.s("plan-topic-hours", "Hours needed"));
    let confidence = esc(t.s("plan-topic-confidence", "Confidence"));
    let remove = esc(t.s("plan-topic-remove", "Remove topic"));
    for topic in &draft.topics {
        let _ = write!(
            o,
            r#"<div class="grid grid-cols-[1fr_5rem_7rem_auto] items-center gap-2" data-topic="{}"><input class="{FIELD}" maxlength="80" placeholder="{name}" aria-label="{name}" data-field="name" value="{}"><input type="number" min="0.5" max="200" step="0.5" class="{FIELD}" aria-label="{hours}" data-field="hours" value="{}"><input type="range" min="0" max="100" step="10" aria-label="{confidence}" data-field="confidence" value="{}">"#,
            esc(&topic.id),
            esc(&topic.name),
            num(topic.hours),
            num((topic.confidence * 100.0).round()),
        );
        let off = if draft.topics.len() == 1 { " disabled" } else { "" };
        let attrs = format!(r#"type="button" data-do="remove-topic" aria-label="{remove}"{off}"#);
        o.push_str(&button("ghost", "icon-xs", &attrs, &study_icon!(Icon::Trash2, "")));
        o.push_str("</div>");
    }
    let _ = write!(
        o,
        r#"<p class="text-xs text-app-text-muted">{}</p>"#,
        esc(t.s("plan-topics-hint", "Hours you think it needs, and how confident you feel (right is solid)."))
    );
    if draft.topics.len() < 30 {
        let add = [study_icon!(Icon::Plus, ""), esc(t.s("plan-add-topic", "Add topic"))].join(" ");
        o.push_str(&button("default", "xs", r#"type="button" data-do="add-topic""#, &add));
    }
    let _ = write!(
        o,
        r#"</fieldset><fieldset><legend class="mb-1 text-sm font-medium">{}</legend><div class="grid grid-cols-7 gap-1.5">"#,
        esc(t.s("plan-hours", "Hours you can study per weekday"))
    );
    for (at, day) in ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].iter().enumerate() {
        let _ = write!(
            o,
            r#"<label class="space-y-1 text-center text-xs text-app-text-muted">{day}<input type="number" min="0" max="16" step="0.5" class="{FIELD} w-full px-1 text-center" data-day="{at}" value="{}"></label>"#,
            num(draft.hours_by_weekday.get(at).copied().unwrap_or(0.0)),
        );
    }
    o.push_str("</div></fieldset>");
    let save = [study_icon!(Icon::Save, ""), esc(t.s("plan-save", "Save plan"))].join(" ");
    let off = if draft.can_save(false) { "" } else { " disabled" };
    o.push_str(&button("default", "default", &format!(r#"type="button" data-do="save"{off}"#), &save));
    o.push_str("</section><div data-plan></div>");
    o
}

/// `fmt` of the planner: `1h 30m`.
fn duration(minutes: f64, num: &dyn Fn(f64) -> String) -> String {
    if minutes < 60.0 {
        return [&num(minutes), "m"].concat();
    }
    let rest = minutes % 60.0;
    let rest = if rest > 0.0 { [" ", &num(rest), "m"].concat() } else { String::new() };
    [&num((minutes / 60.0).floor()), "h", &rest].concat()
}

/// The day-by-day plan, or nothing while the exam is not after today. `date` writes a day's heading.
pub fn plan(draft: &Draft, today: &str, date: &dyn Fn(&str) -> String, num: &dyn Fn(f64) -> String) -> String {
    if draft.exam_date.as_str() <= today {
        return String::new();
    }
    let t = use_t("f-tools");
    let plan = plan_exam(today, &draft.exam_date, &draft.topics, &draft.hours_by_weekday);
    let mut o = String::new();
    let _ = write!(o, r#"<section class="space-y-3" aria-label="{}">"#, esc(t.s("plan-days", "Day-by-day plan")));
    if plan.shortfall_hours > 0.0 {
        let short = if plan.shortfall_hours.fract() == 0.0 {
            t.count(
                "plan-shortfall",
                "This does not fit: you are {{hours}} hour short. Add study time or cut a topic.",
                "This does not fit: you are {{hours}} hours short. Add study time or cut a topic.",
                plan.shortfall_hours as usize,
            )
            .into_owned()
        } else {
            let other = "This does not fit: you are {{hours}} hours short. Add study time or cut a topic.";
            t.s("plan-shortfall_other", other).to_owned()
        };
        let short = short.replace("{{hours}}", &num(plan.shortfall_hours));
        let _ = write!(o, r#"<p role="status" class="surface-card rounded-app p-3 text-sm">{}</p>"#, esc(&short));
    }
    o.push_str(r#"<ol class="space-y-2">"#);
    for day in plan.days.iter().filter(|day| !day.blocks.is_empty()) {
        let _ = write!(
            o,
            r#"<li class="surface-card rounded-app p-3"><h3 class="mb-2 text-sm font-semibold">{}"#,
            esc(&date(&day.date))
        );
        if day.date == today {
            let _ =
                write!(o, r#"<span class="ml-2 text-xs text-app-accent">{}</span>"#, esc(t.s("plan-today", "Today")));
        }
        o.push_str(r#"</h3><ul class="space-y-1.5">"#);
        for (id, minutes) in &day.blocks {
            let name = if id == "review" {
                t.s("plan-review", "Review everything")
            } else {
                draft
                    .topics
                    .iter()
                    .find(|x| x.id == *id)
                    .map(|x| x.name.as_str())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| t.s("plan-topic", "Topic"))
            };
            let _ = write!(
                o,
                r#"<li class="flex items-center justify-between gap-2 text-sm"><span>{} <span class="text-app-text-muted">- {}</span></span>"#,
                esc(name),
                duration(*minutes, num)
            );
            let start = [study_icon!(Icon::Play, ""), esc(t.s("plan-start", "Start this block"))].join(" ");
            let attrs = format!(r#"type="button" data-do="start" data-minutes="{}""#, num(*minutes));
            o.push_str(&button("default", "xs", &attrs, &start));
            o.push_str("</li>");
        }
        o.push_str("</ul></li>");
    }
    o.push_str("</ol></section>");
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days() {
        assert_eq!(add_days("2026-02-28", 1), "2026-03-01");
        assert_eq!(add_days("2026-01-01", -1), "2025-12-31");
        assert_eq!(weekday("2026-12-31"), 4);
        assert_eq!(week_start("2026-12-31", 1), "2026-12-28");
        assert_eq!(week_start("2026-12-27", 0), "2026-12-27");
    }

    /// Cases planned by `planExam` itself (`study_plans.json`).
    #[test]
    fn plans_as_the_typescript_does() {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Case {
            today: String,
            exam_day: String,
            topics: Vec<(String, f64, f64)>,
            hours: Vec<f64>,
            days: Vec<(String, Vec<(String, f64)>)>,
            shortfall: f64,
        }
        let cases: Vec<Case> = serde_json::from_str(include_str!("study_plans.json")).expect("the cases");
        assert!(cases.len() > 100);
        for case in cases {
            let topics: Vec<Topic> = case
                .topics
                .iter()
                .map(|(id, hours, confidence)| Topic {
                    id: id.clone(),
                    name: String::new(),
                    hours: *hours,
                    confidence: *confidence,
                })
                .collect();
            let plan = plan_exam(&case.today, &case.exam_day, &topics, &case.hours);
            let days: Vec<_> = plan.days.into_iter().map(|d| (d.date, d.blocks)).collect();
            assert_eq!(days, case.days);
            assert_eq!(plan.shortfall_hours, case.shortfall);
        }
    }
}
