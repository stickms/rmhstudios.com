//! `/rmhstudy/planner` (`components/rmhstudy/StudyPlanner.tsx`).

use kit::{Cx, Html, html, use_t};
use serde::{Deserialize, Serialize};

use super::icons::{self, icon};
use super::wire::Reply;
use super::{App, Kind, Msg as Top, Route, chrome, fmt, planner_act};
use crate::engine::exam::{self, Plan, plan_exam};

const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// A topic as the fields hold it: a number that is being typed is text.
#[derive(Clone)]
struct Topic {
    id: String,
    name: String,
    hours: String,
    confidence: f64,
}

#[derive(Clone)]
struct Draft {
    id: Option<String>,
    title: String,
    exam_date: String,
    topics: Vec<Topic>,
    hours: [String; 7],
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct KeptTopic {
    id: String,
    name: String,
    hours: f64,
    confidence: f64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
struct Body {
    title: String,
    exam_date: String,
    topics: Vec<KeptTopic>,
    hours_by_weekday: Vec<f64>,
}

#[derive(Deserialize)]
struct Saved {
    id: String,
    title: String,
    #[serde(rename = "examDate")]
    exam_date: String,
    topics: Vec<KeptTopic>,
    #[serde(rename = "hoursByWeekday")]
    hours_by_weekday: Vec<f64>,
}

#[derive(Default)]
pub struct Planner {
    saved: Vec<Draft>,
    draft: Option<Draft>,
    busy: bool,
    /// A block was started: the room that comes is gone to.
    pub opening: bool,
    block: f64,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Loaded(Reply),
    Pick(String),
    New,
    Delete,
    Deleted(String, Reply),
    Title(String),
    Date(String),
    Name(String, String),
    Hours(String, String),
    Confidence(String, String),
    Remove(String),
    Add,
    Weekday(usize, String),
    Save,
    Saved(Reply),
    Start(f64),
}

fn new_topic(cx: &mut Cx<Top>) -> Topic {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let id = (0..8).map(|_| DIGITS[(cx.random() * 36.0) as usize % 36] as char).collect();
    Topic { id, name: String::new(), hours: "4".to_owned(), confidence: 0.5 }
}

fn blank(cx: &mut Cx<Top>) -> Draft {
    Draft {
        id: None,
        title: String::new(),
        exam_date: String::new(),
        topics: vec![new_topic(cx)],
        hours: ["1", "2", "2", "2", "2", "2", "1"].map(str::to_owned),
    }
}

fn number(text: &str) -> f64 {
    text.trim().parse().ok().filter(|n: &f64| n.is_finite()).unwrap_or(0.0)
}

fn body(draft: &Draft) -> Body {
    Body {
        title: draft.title.clone(),
        exam_date: draft.exam_date.clone(),
        topics: draft
            .topics
            .iter()
            .map(|t| KeptTopic {
                id: t.id.clone(),
                name: t.name.clone(),
                hours: number(&t.hours),
                confidence: t.confidence,
            })
            .collect(),
        hours_by_weekday: draft.hours.iter().map(|h| number(h)).collect(),
    }
}

fn kept(saved: Saved) -> Draft {
    let mut hours: [String; 7] = Default::default();
    for (to, from) in hours.iter_mut().zip(&saved.hours_by_weekday) {
        *to = from.to_string();
    }
    Draft {
        id: Some(saved.id),
        title: saved.title,
        exam_date: saved.exam_date,
        topics: saved
            .topics
            .into_iter()
            .map(|t| Topic { id: t.id, name: t.name, hours: t.hours.to_string(), confidence: t.confidence })
            .collect(),
        hours,
    }
}

fn safe(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect()
}

pub fn arrive(app: &mut App, cx: &mut Cx<Top>) {
    app.planner = Planner { draft: Some(blank(cx)), ..Planner::default() };
    cx.get("/api/study-plans", |answer| Top::Planner(Msg::Loaded(answer.into())));
}

fn create(app: &App, cx: &mut Cx<Top>) {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Block {
        work_duration_ms: f64,
        sessions_before_long_break: u32,
        auto_start_breaks: bool,
        auto_start_work: bool,
    }
    #[derive(Serialize)]
    struct Create {
        settings: Block,
    }
    let settings = Block {
        work_duration_ms: app.planner.block.clamp(1.0, 120.0) * 60_000.0,
        sessions_before_long_break: 1,
        auto_start_breaks: true,
        auto_start_work: false,
    };
    cx.emit("rmhstudy:room:create", &Create { settings });
}

/// The hub is there for a block that waited for it.
pub fn connected(app: &mut App, cx: &mut Cx<Top>) {
    if app.route == Route::Planner && app.planner.opening && app.room.is_none() {
        create(app, cx);
    }
}

pub fn update(app: &mut App, msg: Msg, cx: &mut Cx<Top>) {
    let t = use_t("f-tools");
    if app.route != Route::Planner {
        return;
    }
    let p = &mut app.planner;
    match msg {
        Msg::Loaded(reply) => {
            #[derive(Deserialize)]
            struct Plans {
                plans: Vec<Saved>,
            }
            match reply.found::<Plans>() {
                Some(found) => {
                    p.saved = found.plans.into_iter().map(kept).collect();
                    if let Some(first) = p.saved.first() {
                        p.draft = Some(first.clone());
                    }
                }
                None => app.toast(Kind::Error, t.s("plan-load-failed", "Could not load your plans"), cx),
            }
        }
        Msg::Pick(id) => {
            if let Some(found) = p.saved.iter().find(|x| x.id.as_deref() == Some(&id)) {
                p.draft = Some(found.clone());
            }
        }
        Msg::New => p.draft = Some(blank(cx)),
        Msg::Delete => {
            if let Some(id) = p.draft.as_ref().and_then(|d| d.id.clone()) {
                let path = ["/api/study-plans/", &safe(&id)].concat();
                cx.send("DELETE", &path, None::<&()>, move |answer| Top::Planner(Msg::Deleted(id, answer.into())));
            }
        }
        Msg::Deleted(id, reply) => {
            if reply.ok() {
                p.saved.retain(|x| x.id.as_deref() != Some(&id));
                let next = p.saved.first().cloned();
                p.draft = Some(next.unwrap_or_else(|| blank(cx)));
            } else {
                app.toast(Kind::Error, t.s("plan-delete-failed", "Could not delete"), cx);
            }
        }
        Msg::Title(v) => p.draft.iter_mut().for_each(|d| d.title = v.chars().take(120).collect()),
        Msg::Date(v) => p.draft.iter_mut().for_each(|d| d.exam_date.clone_from(&v)),
        Msg::Name(id, v) => topic(p, &id, |x| x.name = v.chars().take(80).collect()),
        Msg::Hours(id, v) => topic(p, &id, |x| x.hours = v),
        Msg::Confidence(id, v) => topic(p, &id, |x| x.confidence = number(&v) / 100.0),
        Msg::Remove(id) => {
            if let Some(d) = p.draft.as_mut().filter(|d| d.topics.len() > 1) {
                d.topics.retain(|x| x.id != id);
            }
        }
        Msg::Add => {
            if let Some(d) = p.draft.as_mut().filter(|d| d.topics.len() < 30) {
                d.topics.push(new_topic(cx));
            }
        }
        Msg::Weekday(i, v) => {
            if let Some(hour) = p.draft.as_mut().and_then(|d| d.hours.get_mut(i)) {
                *hour = v;
            }
        }
        Msg::Save => {
            let Some(draft) = p.draft.as_ref().filter(|d| !p.busy && may_save(d)) else { return };
            let mut payload = body(draft);
            payload.title = payload.title.trim().to_owned();
            if payload.title.is_empty() {
                payload.title = t.s("plan-untitled", "Exam plan").to_owned();
            }
            p.busy = true;
            let then = |answer: kit::Answer| Top::Planner(Msg::Saved(answer.into()));
            match &draft.id {
                Some(id) => {
                    let path = ["/api/study-plans/", &safe(id)].concat();
                    cx.send("PUT", &path, Some(&payload), then);
                }
                None => cx.send("POST", "/api/study-plans", Some(&payload), then),
            }
        }
        Msg::Saved(reply) => {
            p.busy = false;
            if reply.ok() {
                #[derive(Deserialize)]
                struct Made {
                    id: Option<String>,
                }
                let made = reply.found::<Made>().and_then(|m| m.id);
                if let Some(draft) = &mut p.draft {
                    let title = draft.title.trim();
                    draft.title =
                        if title.is_empty() { t.s("plan-untitled", "Exam plan").to_owned() } else { title.to_owned() };
                    match (draft.id.clone(), made) {
                        (Some(id), _) => {
                            if let Some(had) = p.saved.iter_mut().find(|x| x.id.as_ref() == Some(&id)) {
                                had.clone_from(draft);
                            }
                        }
                        (None, Some(id)) => {
                            draft.id = Some(id);
                            p.saved.insert(0, draft.clone());
                        }
                        (None, None) => {}
                    }
                }
                app.toast(Kind::Success, t.s("plan-saved", "Plan saved"), cx);
            } else {
                let said = reply.error();
                let said = said.unwrap_or_else(|| {
                    t.s("plan-save-failed", "Check the exam date and topics, then try again").to_owned()
                });
                app.toast(Kind::Error, said, cx);
            }
        }
        Msg::Start(minutes) => {
            // Open the room you are already in, or make one of this block's length.
            if let Some(code) = app.room.as_ref().map(|room| room.code.clone()) {
                app.go(Route::Room(code), false, cx);
                return;
            }
            (p.opening, p.block) = (true, minutes);
            app.ensure_hub(cx);
            if app.status == super::Status::Failed {
                app.planner.opening = false;
                app.toast(Kind::Error, t.s("plan-start-failed", "Could not open a study room"), cx);
            } else if app.connected() {
                create(app, cx);
            }
        }
    }
}

fn topic(p: &mut Planner, id: &str, change: impl FnOnce(&mut Topic)) {
    if let Some(found) = p.draft.as_mut().and_then(|d| d.topics.iter_mut().find(|x| x.id == id)) {
        change(found);
    }
}

fn may_save(draft: &Draft) -> bool {
    !draft.exam_date.is_empty() && draft.topics.iter().all(|x| !x.name.trim().is_empty())
}

fn duration(minutes: f64) -> String {
    if minutes < 60.0 {
        return format!("{minutes}m");
    }
    let rest = minutes % 60.0;
    let hours = (minutes / 60.0).floor();
    if rest > 0.0 { format!("{hours}h {rest}m") } else { format!("{hours}h") }
}

const INPUT: &str = "surface-field h-11 min-w-0 rounded-app-sm px-3 text-sm text-app-text";
const BUTTON: &str = "inline-flex min-h-11 items-center justify-center gap-2 rounded-app-sm border border-app-border bg-app-surface px-4 text-sm font-medium text-app-text hover:bg-app-surface-hover disabled:opacity-45";
const SQUARE: &str = "inline-flex size-11 shrink-0 items-center justify-center rounded-app-sm text-app-text hover:bg-app-surface-hover disabled:opacity-45";

fn days(draft: &Draft, plan: &Plan, today: &str) -> Html {
    let t = use_t("f-tools");
    let name = |id: &str| {
        if id == exam::REVIEW {
            return t.s("plan-review", "Review everything").to_owned();
        }
        let named = draft.topics.iter().find(|x| x.id == id).map(|x| x.name.clone()).filter(|n| !n.is_empty());
        named.unwrap_or_else(|| t.s("plan-topic", "Topic").to_owned())
    };
    let short = plan.shortfall_hours;
    html! {
        section data-key="plan" class="space-y-3" aria-label=(t.s("plan-days", "Day-by-day plan")) {
            @if short > 0.0 {
                p role="status" class="surface-card rounded-app p-3 text-sm" {
                    @if short == 1.0 {
                        (t.with("plan-shortfall_one", "This does not fit: you are {{hours}} hour short. Add study time or cut a topic.", &[("hours", &short)]))
                    } @else {
                        (t.with("plan-shortfall_other", "This does not fit: you are {{hours}} hours short. Add study time or cut a topic.", &[("hours", &short)]))
                    }
                }
            }
            ol class="space-y-2" {
                @for day in plan.days.iter().filter(|d| !d.blocks.is_empty()) {
                    li data-key=(day.date) class="surface-card rounded-app p-3" {
                        h3 class="mb-2 text-sm font-semibold" {
                            (fmt::long_day(&day.date))
                            @if day.date == today { span class="ms-2 text-xs text-app-accent" { (t.s("plan-today", "Today")) } }
                        }
                        ul class="space-y-1.5" {
                            @for block in &day.blocks {
                                li class="flex items-center justify-between gap-2 text-sm" {
                                    span { (name(&block.topic_id)) " " span class="text-app-text-muted" { "- " (duration(block.minutes)) } }
                                    button type="button" class=(BUTTON) data-do=(planner_act(Msg::Start(block.minutes))) {
                                        (icon(icons::PLAY, "h-3 w-3")) (t.s("plan-start", "Start this block"))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

pub fn view(app: &App) -> Html {
    let t = use_t("f-tools");
    let p = &app.planner;
    let Some(draft) = &p.draft else { return html! {} };
    let today = fmt::today(app.now);
    let plan = (draft.exam_date > today).then(|| {
        let b = body(draft);
        let topics: Vec<exam::Topic> = b
            .topics
            .iter()
            .map(|x| exam::Topic { id: x.id.clone(), hours: x.hours, confidence: x.confidence })
            .collect();
        plan_exam(&today, &draft.exam_date, &topics, &b.hours_by_weekday)
    });
    let id = draft.id.clone().unwrap_or_default();
    html! {
        div class="app-page" {
            (chrome::header(app, chrome::Bar { back: t.s("plan-back", "Study"), code: None, left: html! {} }))
            div class="flex-1 p-4 md:p-8" {
                div class="mx-auto max-w-3xl space-y-8" {
                    div class="inline-flex items-center gap-2" {
                        (icon(icons::CALENDAR_CHECK, "h-8 w-8 text-app-accent"))
                        h2 class="text-3xl font-bold" style="font-family: var(--app-font-display)" { (t.s("plan-heading", "Exam planner")) }
                    }
                    div class="flex flex-wrap items-center gap-2" {
                        select data-key={ "pick-" (id) "-" (p.saved.len()) } aria-label=(t.s("plan-pick", "Choose a plan")) class=(INPUT)
                            data-change=(planner_act(Msg::Pick("$value".into()))) {
                            @if draft.id.is_none() { option value="" selected { (t.s("plan-unsaved", "Unsaved plan")) } }
                            @for saved in &p.saved {
                                option value=(saved.id.as_deref().unwrap_or_default()) selected[saved.id == draft.id] { (saved.title) }
                            }
                        }
                        button type="button" class=(BUTTON) data-do=(planner_act(Msg::New)) { (icon(icons::PLUS, "h-4 w-4")) (t.s("plan-new", "New plan")) }
                        @if draft.id.is_some() {
                            button type="button" class=(SQUARE) data-do=(planner_act(Msg::Delete)) aria-label=(t.s("plan-delete", "Delete plan")) {
                                (icon(icons::TRASH, "h-4 w-4"))
                            }
                        }
                    }
                    section data-key={ "draft-" (id) } class="surface-panel space-y-4 rounded-app p-4" {
                        div class="grid gap-3 sm:grid-cols-2" {
                            label class="space-y-1 text-sm" {
                                span class="text-app-text-muted" { (t.s("plan-title", "Plan name")) }
                                input class={ (INPUT) " w-full" } maxlength="120" value=(draft.title) data-input=(planner_act(Msg::Title("$value".into())));
                            }
                            label class="space-y-1 text-sm" {
                                span class="text-app-text-muted" { (t.s("plan-exam-date", "Exam date")) }
                                input type="date" class={ (INPUT) " w-full" } min=(today) value=(draft.exam_date) data-input=(planner_act(Msg::Date("$value".into())));
                            }
                        }
                        fieldset class="space-y-2" {
                            legend class="text-sm font-medium" { (t.s("plan-topics", "Topics")) }
                            @for topic in &draft.topics {
                                div data-key=(topic.id) class="study-topic grid items-center gap-2" {
                                    input class=(INPUT) maxlength="80" placeholder=(t.s("plan-topic-name", "Topic name"))
                                        aria-label=(t.s("plan-topic-name", "Topic name")) value=(topic.name)
                                        data-input=(planner_act(Msg::Name(topic.id.clone(), "$value".into())));
                                    input type="number" min="0.5" max="200" step="0.5" class=(INPUT) aria-label=(t.s("plan-topic-hours", "Hours needed"))
                                        value=(topic.hours) data-input=(planner_act(Msg::Hours(topic.id.clone(), "$value".into())));
                                    input type="range" min="0" max="100" step="10" class="min-w-0 min-h-11 accent-app-accent"
                                        aria-label=(t.s("plan-topic-confidence", "Confidence")) value=((topic.confidence * 100.0).round())
                                        data-input=(planner_act(Msg::Confidence(topic.id.clone(), "$value".into())));
                                    button type="button" class=(SQUARE) disabled[draft.topics.len() == 1] data-do=(planner_act(Msg::Remove(topic.id.clone())))
                                        aria-label=(t.s("plan-topic-remove", "Remove topic")) { (icon(icons::TRASH, "h-3 w-3")) }
                                }
                            }
                            p class="text-xs text-app-text-muted" { (t.s("plan-topics-hint", "Hours you think it needs, and how confident you feel (right is solid).")) }
                            @if draft.topics.len() < 30 {
                                button type="button" class=(BUTTON) data-do=(planner_act(Msg::Add)) { (icon(icons::PLUS, "h-3 w-3")) (t.s("plan-add-topic", "Add topic")) }
                            }
                        }
                        fieldset {
                            legend class="mb-1 text-sm font-medium" { (t.s("plan-hours", "Hours you can study per weekday")) }
                            div class="grid grid-cols-7 gap-1.5" {
                                @for (i, day) in WEEKDAYS.iter().enumerate() {
                                    label class="space-y-1 text-center text-xs text-app-text-muted" {
                                        (day)
                                        input type="number" min="0" max="16" step="0.5" class={ (INPUT) " w-full px-1 text-center" }
                                            value=(draft.hours[i]) data-input=(planner_act(Msg::Weekday(i, "$value".into())));
                                    }
                                }
                            }
                        }
                        button type="button" class=(BUTTON) data-do=(planner_act(Msg::Save)) disabled[p.busy || !may_save(draft)] {
                            (icon(icons::SAVE, "h-4 w-4")) (t.s("plan-save", "Save plan"))
                        }
                    }
                    @if let Some(plan) = &plan { (days(draft, plan, &today)) }
                }
            }
        }
    }
}
