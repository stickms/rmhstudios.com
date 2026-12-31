//! `/rmhmusic/today` (`TodayPage.tsx`): what is waiting, and one action into each. Nothing here writes.

use kit::Html as Markup;
use kit::{Cx, Html, T, html};

use super::cards::{self, Cards, Gate, path_of};
use crate::engine::content::path::get_lesson;
use crate::engine::content::practice::{ProgressRow, practice_available};
use crate::engine::content::today::{TodayData, build_today};
use crate::engine::learn::schemas::VoiceRange;
use crate::engine::srs::practice_settings::DEFAULT_NEW_PER_DAY;
use crate::ui::learner::Profile;
use crate::ui::shell::{self, PRIMARY, SECONDARY, t};
use crate::ui::{Msg as App, Screen, Shared};

/// The quiet action written into the page (`buttons.ts`).
pub const TEXT: &str = "inline-flex min-h-11 items-center gap-2 rounded-app-sm text-sm font-medium text-app-accent underline decoration-1 underline-offset-4 transition-colors hover:text-app-accent-hover disabled:opacity-50";

const ROW: &str = "flex min-h-20 flex-wrap items-center justify-between gap-x-4 gap-y-2 px-4 py-3";

#[derive(Default)]
pub struct Today {
    cards: Cards,
}

pub(crate) struct Row {
    pub id: &'static str,
    pub name: &'static str,
    pub lines: Vec<String>,
    /// Where its action goes and what it says.
    pub action: Option<(String, &'static str)>,
}

/// The learner's voice range, when the stored word is one.
pub fn range_of(profile: &Profile) -> Option<VoiceRange> {
    profile.voice_range.as_ref().and_then(|r| r.as_deref()).and_then(VoiceRange::parse)
}

/// Whether Practice would deal anything.
pub(crate) fn practice_open(s: &Shared, profile: Option<&Profile>, cards: &Cards) -> bool {
    let progress: Vec<ProgressRow> = s
        .learner
        .progress
        .iter()
        .map(|p| ProgressRow { lesson_id: p.lesson_id.clone(), completed_at: p.completed_at.clone() })
        .collect();
    practice_available(
        &cards.rows,
        &progress,
        cards.at,
        path_of(profile.map(|p| p.instrument).unwrap_or_default()),
        profile.and_then(range_of),
        profile.and_then(|p| p.new_per_day).map(|n| n as f64),
    )
}

pub(crate) fn rows(t: T, today: &TodayData, staff_ready: bool) -> [Row; 4] {
    let due = |n: usize| t.with("today-due", "Due now: {{n}}", &[("n", &n)]).into_owned();
    let none = || t.s("today-none", "Nothing due.").to_owned();
    let most = |place: &str| t.with("today-most-in-lesson", "Most in “{{where}}”.", &[("where", &place)]).into_owned();

    let mut staff = Vec::new();
    if today.due.staff > 0 {
        staff.push(due(today.due.staff));
    }
    if today.new_per_day > 0 {
        staff.push(t.with("today-new-left", "New cards left today: {{n}}", &[("n", &today.new_left)]).into_owned());
    }
    if staff.is_empty() {
        staff.push(none());
    }

    let lesson = |found: Option<(&'static str, usize)>, count: usize| match found {
        Some((id, _)) => (
            vec![due(count), most(get_lesson(id).map_or(id, |l| &l.title))],
            Some((["/rmhmusic/lesson/", id].concat(), t.s("today-start-lesson", "Start the lesson"))),
        ),
        None => (vec![none()], None),
    };
    let (ear, ear_action) = lesson(today.ear, today.due.ear);
    let (interval, interval_action) = lesson(today.interval, today.due.interval);
    let (sprint, sprint_action) = match today.sprint {
        Some((level, _)) => (
            vec![due(today.due.sprint), most(super::names::level_name(t, level).unwrap_or(level))],
            Some(("/rmhmusic/sprint".to_owned(), t.s("today-play-sprint", "Play Sprint"))),
        ),
        None => (vec![none()], None),
    };

    [
        Row {
            id: "staff",
            name: t.s("insights-family-staff", "Reading notes"),
            lines: staff,
            action: staff_ready.then(|| ("/rmhmusic/practice".to_owned(), t.s("practice", "Practice"))),
        },
        Row {
            id: "interval",
            name: t.s("insights-family-interval", "Reading intervals"),
            lines: interval,
            action: interval_action,
        },
        Row { id: "ear", name: t.s("insights-family-ear", "Ear training"), lines: ear, action: ear_action },
        Row { id: "sprint", name: t.s("insights-family-sprint", "Sprint"), lines: sprint, action: sprint_action },
    ]
}

/// The rows before the cards land: their names are there, and the lines are held at their size.
fn skeleton(t: T) -> Markup {
    let names = [
        t.s("insights-family-staff", "Reading notes"),
        t.s("insights-family-interval", "Reading intervals"),
        t.s("insights-family-ear", "Ear training"),
        t.s("insights-family-sprint", "Sprint"),
    ];
    html! {
        ul class="rmm-sheet divide-y divide-app-border" {
            @for (i, name) in names.iter().enumerate() {
                li class=(ROW) {
                    div class="min-w-0 space-y-0.5" {
                        p class="text-app-text" { (name) }
                        div aria-hidden="true" class="flex h-5 items-center" {
                            span class={ "app-skeleton h-3.5 " (if i % 2 == 1 { "w-24" } else { "w-32" }) } {}
                        }
                        div aria-hidden="true" class="flex h-5 items-center" {
                            span class={ "app-skeleton h-3.5 " (if i % 2 == 1 { "w-40" } else { "w-28" }) } {}
                        }
                    }
                }
            }
        }
    }
}

impl Screen for Today {
    fn enter(&mut self, _shared: &mut Shared, cx: &mut Cx<App>) {
        cards::load(cx);
    }

    fn update(&mut self, msg: App, shared: &mut Shared, cx: &mut Cx<App>) {
        match msg {
            App::Home(super::Msg::Cards(answer)) => self.cards.heard(answer, cx.clock),
            App::Home(super::Msg::Reload) => self.cards.reload(shared, cx),
            _ => {}
        }
    }

    fn view(&self, shared: &Shared) -> Html {
        let t = t();
        let gate = self.cards.gate(shared);
        let view = (gate == Gate::Ready).then(|| shared.learner.profile()).flatten().map(|profile| {
            let new_per_day = profile.new_per_day.map_or(DEFAULT_NEW_PER_DAY, |n| n as f64);
            let today = build_today(&self.cards.rows, self.cards.at, new_per_day, path_of(profile.instrument));
            rows(t, &today, practice_open(shared, Some(&profile), &self.cards))
        });
        // The first row with something to do is the one filled button.
        let primary = view.as_ref().and_then(|list| list.iter().find(|r| r.action.is_some()).map(|r| r.id));
        let body = html! {
            (cards::notice(gate, "/rmhmusic/today"))
            @if gate == Gate::Loading || view.is_some() {
                div class="space-y-4" {
                    @if let Some(list) = &view {
                        ul class="rmm-sheet divide-y divide-app-border" {
                            @for row in list {
                                li class=(ROW) data-key=(row.id) {
                                    div class="min-w-0 space-y-0.5" {
                                        p class="text-app-text" { (row.name) }
                                        @for line in &row.lines {
                                            p class="text-sm text-app-text-muted" { (line) }
                                        }
                                    }
                                    @if let Some((to, label)) = &row.action {
                                        a href=(to) class=(if primary == Some(row.id) { PRIMARY } else { SECONDARY }) {
                                            (label)
                                        }
                                    }
                                }
                            }
                        }
                        @if primary.is_none() {
                            p class="text-app-text-muted" {
                                (t.s("today-all-done", "Nothing is waiting. Come back when a card is due."))
                            }
                        }
                    } @else {
                        (skeleton(t))
                    }
                    div class="flex flex-wrap items-center gap-x-4" {
                        a href="/rmhmusic/insights" class=(TEXT) {
                            (t.s("today-to-insights", "Your strong and weak spots"))
                        }
                        a href="/rmhmusic" class=(TEXT) { (t.s("lesson-back-to-path", "Back to your lessons")) }
                    }
                }
            }
        };
        let mut page = shell::Page::titled(t.s("today-title", "Today"));
        page.busy = gate == Gate::Loading;
        shell::page(shared, page, body)
    }
}
