//! `/rmhmusic/insights` (`InsightsPage.tsx`, `PracticeSettings.tsx`): what the stored cards say, and the two settings
//! on how cards are scheduled.

use kit::Html as Markup;
use kit::{Cx, Html, T, act, html};

use super::cards::{self, Cards, Gate};
use super::names::item_name;
use super::today::TEXT;
use crate::engine::srs::insights::{
    FAMILIES, INSIGHT_LIST, Insights, Strength, build_insights, describe_item, recall_percent,
};
use crate::engine::srs::items::ItemFamily;
use crate::engine::srs::practice_settings::{
    DEFAULT_NEW_PER_DAY, DEFAULT_RETENTION, MAX_NEW_PER_DAY, MAX_RETENTION, MIN_NEW_PER_DAY, MIN_RETENTION,
    clamp_new_per_day, retention_percent,
};
use crate::ui::learner::{Change, Field};
use crate::ui::shell::{self, PRIMARY, SECONDARY, t};
use crate::ui::{Msg as App, Screen, Shared};

const HEADING: &str = "rmm-display text-2xl leading-8 text-app-text";
const ROW: &str = "flex min-h-14 flex-wrap items-center justify-between gap-x-4 gap-y-1 px-4 py-2";

#[derive(Default)]
pub struct InsightsPage {
    cards: Cards,
    /// The end of the day the cards arrived on, in the reader's zone.
    day_end: f64,
}

/// `endOfLocalDay`.
#[cfg(target_arch = "wasm32")]
fn end_of_day(now: f64) -> f64 {
    let day = js_sys::Date::new(&now.into());
    day.set_hours(23);
    day.set_minutes(59);
    day.set_seconds(59);
    day.set_milliseconds(999);
    day.get_time()
}

#[cfg(not(target_arch = "wasm32"))]
fn end_of_day(now: f64) -> f64 {
    (now / 86_400_000.0).floor() * 86_400_000.0 + 86_399_999.0
}

fn family_name(t: T, family: ItemFamily) -> &'static str {
    match family {
        ItemFamily::Staff => t.s("insights-family-staff", "Reading notes"),
        ItemFamily::Interval => t.s("insights-family-interval", "Reading intervals"),
        ItemFamily::Ear => t.s("insights-family-ear", "Ear training"),
        ItemFamily::Sprint => t.s("insights-family-sprint", "Sprint"),
    }
}

fn label_of(t: T, card_id: &str) -> String {
    describe_item(card_id).map_or_else(|| card_id.to_owned(), |label| item_name(t, &label))
}

fn line_skeleton(width: &str) -> Markup {
    html! {
        span aria-hidden="true" class="flex h-5 items-center" {
            span class={ "app-skeleton h-3.5 " (width) } {}
        }
    }
}

fn strength_skeleton() -> Markup {
    html! {
        section aria-hidden="true" class="space-y-2" {
            div class="flex h-8 items-center" { span class="app-skeleton h-6 w-36" {} }
            div class="rmm-sheet" {
                div class="px-4 pt-3" { (line_skeleton("w-28")) }
                ul class="divide-y divide-app-border" {
                    @for i in 0..3 {
                        li class=(ROW) {
                            span class="app-skeleton h-4 w-20" {}
                            (line_skeleton(if i % 2 == 1 { "w-40" } else { "w-48" }))
                        }
                    }
                }
            }
        }
    }
}

fn strength_list(t: T, items: &[Strength], limit: usize, detail: impl Fn(&Strength) -> String) -> Markup {
    html! {
        ul class="divide-y divide-app-border" {
            @for s in items.iter().take(limit) {
                li class=(ROW) data-key=(s.card_id) {
                    span class="text-app-text" { (label_of(t, &s.card_id)) }
                    span class="text-sm text-app-text-muted" { (detail(s)) }
                }
            }
        }
    }
}

/// The page under its title. `insights` is None while the cards load.
pub(crate) fn loaded(t: T, insights: Option<&Insights>) -> Markup {
    let due = t.s("insights-due", "Due");
    let recall = |s: &Strength| {
        t.with("insights-recall", "{{value}}% likely to recall now", &[("value", &recall_percent(s.recall))])
            .into_owned()
    };
    let holds = |s: &Strength| {
        let days = kit::js::round(s.stability).max(1);
        if days == 1 {
            t.s("insights-holds-one", "holds for about a day").to_owned()
        } else {
            t.count("insights-holds", "holds for about {{count}} day", "holds for about {{count}} days", days.into())
                .replace("{{days}}", &days.to_string())
        }
    };
    html! {
        @match insights {
            None => {
                section aria-labelledby="insights-due" class="space-y-2" {
                    h2 id="insights-due" class=(HEADING) { (due) }
                    ul class="rmm-sheet divide-y divide-app-border" {
                        @for (i, f) in FAMILIES.into_iter().enumerate() {
                            li class=(ROW) {
                                span class="text-app-text" { (family_name(t, f)) }
                                (line_skeleton(if i % 2 == 1 { "w-44" } else { "w-56" }))
                            }
                        }
                    }
                }
                (strength_skeleton())
                (strength_skeleton())
            }
            Some(all) if all.reviewed == 0 => {
                section class="rmm-sheet space-y-3 p-5" {
                    p class="text-app-text-muted" {
                        (t.s("insights-empty", "Nothing to show yet. Answer a few cards in Practice, and your strong and weak notes appear here."))
                    }
                    a href="/rmhmusic/practice" class=(PRIMARY) { (t.s("practice", "Practice")) }
                }
            }
            Some(all) => {
                section aria-labelledby="insights-due" class="space-y-2" {
                    h2 id="insights-due" class=(HEADING) { (due) }
                    ul class="rmm-sheet divide-y divide-app-border" {
                        @for f in FAMILIES {
                            @let c = all.families.get(f);
                            li class=(ROW) {
                                span class="text-app-text" { (family_name(t, f)) }
                                span class="text-sm text-app-text-muted" {
                                    @if c.reviewed == 0 {
                                        (t.s("insights-none-yet", "Nothing answered yet"))
                                    } @else {
                                        (t.with("insights-due-line", "{{now}} due now · {{today}} by tonight · {{week}} this week",
                                            &[("now", &c.due_now), ("today", &c.due_today), ("week", &c.due_week)]))
                                    }
                                }
                            }
                        }
                    }
                }
                @if FAMILIES.into_iter().any(|f| !all.weakest.get(f).is_empty()) {
                    section aria-labelledby="insights-weak" class="space-y-2" {
                        h2 id="insights-weak" class=(HEADING) { (t.s("insights-weak", "Weak spots")) }
                        div class="rmm-sheet divide-y divide-app-border" {
                            @for f in FAMILIES.into_iter().filter(|f| !all.weakest.get(*f).is_empty()) {
                                div {
                                    p class="px-4 pt-3 text-sm font-medium text-app-text-muted" { (family_name(t, f)) }
                                    (strength_list(t, all.weakest.get(f), INSIGHT_LIST, recall))
                                }
                            }
                        }
                        @if !all.weakest.staff.is_empty() {
                            div class="pt-1" {
                                a href="/rmhmusic/practice?weak=true" class=(PRIMARY) {
                                    (t.s("insights-drill", "Drill my weak spots"))
                                }
                            }
                        }
                    }
                }
                @if FAMILIES.into_iter().any(|f| !all.strongest.get(f).is_empty()) {
                    section aria-labelledby="insights-strong" class="space-y-2" {
                        h2 id="insights-strong" class=(HEADING) { (t.s("insights-strong", "Going strong")) }
                        div class="rmm-sheet divide-y divide-app-border" {
                            @for f in FAMILIES.into_iter().filter(|f| !all.strongest.get(*f).is_empty()) {
                                div {
                                    p class="px-4 pt-3 text-sm font-medium text-app-text-muted" { (family_name(t, f)) }
                                    (strength_list(t, all.strongest.get(f), 3, holds))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The retention target and the new cards a day (`PracticeSettings`).
pub(crate) fn settings(s: &Shared) -> Markup {
    let t = t();
    let profile = s.learner.profile();
    let ready = profile.is_some();
    let retention = profile.as_ref().and_then(|p| p.retention).unwrap_or(DEFAULT_RETENTION);
    let new_per_day = profile.as_ref().and_then(|p| p.new_per_day).unwrap_or(DEFAULT_NEW_PER_DAY as i64);
    let failed = s.learner.failed.contains(&Field::Retention) || s.learner.failed.contains(&Field::NewPerDay);
    let percent = retention_percent(retention);
    let percent_text = t.with("settings-retention-value", "{{value}}%", &[("value", &percent)]);
    let step = |by: i64| App::Home(super::Msg::NewPerDay(clamp_new_per_day((new_per_day + by) as f64) as i64));
    let small = [SECONDARY, " min-w-11 px-0"].concat();
    html! {
        div class="space-y-5" {
            div class="space-y-1" {
                div class="flex items-center justify-between gap-3 text-sm" {
                    label for="rmm-retention" class="text-app-text" { (t.s("settings-retention", "Retention target")) }
                    span class="text-app-text-muted" { (percent_text) }
                }
                input id="rmm-retention" type="range" min=(kit::js::round(MIN_RETENTION * 100.0))
                    max=(kit::js::round(MAX_RETENTION * 100.0)) step="1" value=(percent) disabled[!ready]
                    aria-valuetext=(percent_text)
                    data-input=(act(&App::Home(super::Msg::Retention("$value".into()))))
                    class="h-11 w-full accent-app-accent";
                p class="text-sm text-app-text-muted" {
                    (t.s("settings-retention-hint", "How sure you want to be of a note when it comes back. Higher: cards return sooner and you review more. Lower: fewer reviews, more forgetting."))
                }
            }
            div class="space-y-1" {
                div class="flex items-center justify-between gap-3 text-sm" {
                    span id="rmm-new-per-day" class="text-app-text" { (t.s("settings-new-per-day", "New cards a day")) }
                    div class="flex items-center gap-2" {
                        button type="button" class=(small) disabled[!ready || new_per_day <= MIN_NEW_PER_DAY as i64]
                            aria-label=(t.s("settings-new-less", "Fewer new cards a day")) data-do=(act(&step(-1))) {
                            span aria-hidden="true" { "−" }
                        }
                        output aria-labelledby="rmm-new-per-day" aria-live="polite" class="min-w-8 text-center text-app-text" {
                            (new_per_day)
                        }
                        button type="button" class=(small) disabled[!ready || new_per_day >= MAX_NEW_PER_DAY as i64]
                            aria-label=(t.s("settings-new-more", "More new cards a day")) data-do=(act(&step(1))) {
                            span aria-hidden="true" { "+" }
                        }
                    }
                }
                p class="text-sm text-app-text-muted" {
                    (t.s("settings-new-hint", "The most cards you have never seen that Practice adds in a day. Cards that are due always come back. 0 adds none."))
                }
            }
            @if failed {
                p role="status" class="text-sm text-app-danger" {
                    (t.s("settings-save-failed", "Couldn't save that. Try again."))
                }
            }
        }
    }
}

impl Screen for InsightsPage {
    fn enter(&mut self, _shared: &mut Shared, cx: &mut Cx<App>) {
        cards::load(cx);
    }

    fn update(&mut self, msg: App, shared: &mut Shared, cx: &mut Cx<App>) {
        match msg {
            App::Home(super::Msg::Cards(answer)) => {
                self.cards.heard(answer, cx.clock);
                self.day_end = end_of_day(cx.clock);
            }
            App::Home(super::Msg::Reload) => self.cards.reload(shared, cx),
            App::Home(super::Msg::Retention(value)) => {
                if let Ok(percent) = value.parse::<f64>() {
                    shared.learner.change(Change::Retention(percent / 100.0), cx, App::Learner);
                }
            }
            App::Home(super::Msg::NewPerDay(count)) => {
                shared.learner.change(Change::NewPerDay(count), cx, App::Learner);
            }
            _ => {}
        }
    }

    fn view(&self, shared: &Shared) -> Html {
        let t = t();
        let gate = self.cards.gate(shared);
        let insights =
            (gate == Gate::Ready).then(|| build_insights(&self.cards.rows, self.cards.at, self.day_end, INSIGHT_LIST));
        let body = html! {
            (cards::notice(gate, "/rmhmusic/insights"))
            @if gate == Gate::Loading || insights.is_some() {
                div class="space-y-6" {
                    (loaded(t, insights.as_ref()))
                    section aria-labelledby="insights-settings" class="space-y-2" {
                        h2 id="insights-settings" class=(HEADING) {
                            (t.s("insights-settings", "Practice settings"))
                        }
                        div class="rmm-sheet p-4" { (settings(shared)) }
                    }
                    a href="/rmhmusic/today" class=(TEXT) { (t.s("insights-to-today", "See what's due today")) }
                }
            }
        };
        let mut page = shell::Page::titled(t.s("insights-title", "Insights"));
        page.busy = gate == Gate::Loading;
        shell::page(shared, page, body)
    }
}
