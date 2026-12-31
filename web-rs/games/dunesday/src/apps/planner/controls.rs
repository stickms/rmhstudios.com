//! Everything that shapes the plan (`PlanControls.tsx`).

use kit::Html;
use kit::js::short;
use maud::html;

use super::glyphs::{self, glyph};
use super::parts::{Choice, SHORT, fmt_day, group, segmented};
use super::{Msg, Planner, Reset};
use crate::engine::date;
use crate::engine::schedule::minutes;
use crate::engine::state::{
    DUNESDAY, Preset, WEIGHTS_EVEN, WEIGHTS_WEEKENDS, WEIGHTS_WEEKENDS_ONLY, WEIGHTS_WEEKNIGHTS,
};
use crate::ui::app::At;

pub(super) const RHYTHMS: [(&str, [f64; 7]); 4] = [
    ("even", WEIGHTS_EVEN),
    ("weekends", WEIGHTS_WEEKENDS),
    ("weeknights", WEIGHTS_WEEKNIGHTS),
    ("weekendsOnly", WEIGHTS_WEEKENDS_ONLY),
];

pub(super) const MODES: [&str; 2] = ["fit", "pace"];

impl Planner {
    pub(super) fn controls(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let book = &at.desk.book;
        let state = &book.state;
        let s = &state.settings;
        let avg = book.plan.minutes_per_day;
        let start = book.settings.start_date.as_str();
        let rhythm = RHYTHMS.iter().find(|r| r.1 == s.weekday_weights).map_or("custom", |r| r.0);
        let sum: f64 = s.weekday_weights.iter().sum();
        let sum = if sum == 0.0 { 1.0 } else { sum };
        let hours = (s.minutes_per_day / 60.0).floor();
        let mins = s.minutes_per_day % 60.0;
        let days = [
            t.s("dow-sun", "Sun"),
            t.s("dow-mon", "Mon"),
            t.s("dow-tue", "Tue"),
            t.s("dow-wed", "Wed"),
            t.s("dow-thu", "Thu"),
            t.s("dow-fri", "Fri"),
            t.s("dow-sat", "Sat"),
        ];
        let mode_label = t.s("mode-label", "How should we plan it?");
        let modes: Vec<Choice> = MODES
            .iter()
            .enumerate()
            .map(|(i, &mode)| Choice {
                label: if mode == "fit" {
                    t.s("mode-fit", "Fit it before the deadline")
                } else {
                    t.s("mode-pace", "I’ll set my pace")
                }
                .to_owned(),
                on: s.mode == mode,
                press: at.act(Msg::Mode(mode.into())),
                arrow: at.act(Msg::ModeArrow(i, "$key".into())),
            })
            .collect();
        let rhythm_label = t.s("rhythm-label", "Weekly rhythm");
        let names = [
            t.s("rhythm-even", "Every day"),
            t.s("rhythm-weekends", "Big weekends"),
            t.s("rhythm-weeknights", "Weeknights"),
            t.s("rhythm-weekends-only", "Weekends only"),
        ];
        let mut rhythms: Vec<Choice> = RHYTHMS
            .iter()
            .enumerate()
            .map(|(i, r)| Choice {
                label: names[i].to_owned(),
                on: r.0 == rhythm,
                press: at.act(Msg::Rhythm(i)),
                arrow: at.act(Msg::RhythmArrow(i, "$key".into())),
            })
            .collect();
        if rhythm == "custom" {
            rhythms.push(Choice {
                label: t.s("rhythm-custom", "Custom").to_owned(),
                on: true,
                press: at.act(Msg::Rhythm(4)),
                arrow: at.act(Msg::RhythmArrow(4, "$key".into())),
            });
        }
        let eve = date::add(DUNESDAY, -1);
        let week = date::add(DUNESDAY, -7);
        let avg_label = t.s("avg-label", "Average watched per day");
        let skip_label = t.s("skip-label", "Days off");
        let overrun = format!("ds-overrun-{}", at.win.id);
        let presets = [
            (Preset::Default, t.s("preset-default", "Recommended")),
            (Preset::Essentials, t.s("preset-essentials", "Essentials only")),
            (Preset::Films, t.s("preset-films", "Films only")),
            (Preset::Everything, t.s("preset-everything", "Absolutely everything")),
        ];
        let body = html! {
            div class="ds-field" {
                span class="ds-label" id="ds-mode-label" { (mode_label) }
                (segmented(mode_label, "mode", false, &modes))
                span class="ds-hint" {
                    @if s.mode == "fit" {
                        (t.s("mode-fit-hint", "We find the smallest daily average that still finishes on time."))
                    } @else {
                        (t.s("mode-pace-hint", "You pick the average; we tell you when you finish."))
                    }
                }
            }
            div class="ds-row" style="align-items:flex-end" {
                label class="ds-field" {
                    span class="ds-label" { (t.s("start-date", "Start date")) }
                    input type="date" class="ds-input" value=(s.start_date) max=(s.deadline)
                        data-input=(at.act(Msg::Start("$value".into())));
                }
                label class="ds-field" {
                    span class="ds-label" { (t.s("deadline", "Finish by")) }
                    input type="date" class="ds-input" value=(s.deadline) min=(s.start_date)
                        data-input=(at.act(Msg::Deadline("$value".into())));
                }
                button type="button" class="ds-btn ds-btn--ghost ds-btn--sm" data-do=(at.act(Msg::Deadline(eve))) {
                    (t.s("deadline-eve", "Night before"))
                }
                button type="button" class="ds-btn ds-btn--ghost ds-btn--sm" data-do=(at.act(Msg::Deadline(week))) {
                    (t.s("deadline-week", "A week early"))
                }
            }
            @if start != s.start_date {
                span class="ds-hint" {
                    (t.with("replanning-from", "Re-planning from today ({{date}}) because your start date has passed.",
                        &[("date", &fmt_day(start, SHORT))]))
                }
            }
            div class="ds-field" {
                span class="ds-label" { (avg_label) }
                @if s.mode == "fit" {
                    div class="ds-card ds-stat" {
                        div class="ds-stat-value" { (minutes(avg)) }
                        div class="ds-hint" {
                            (t.s("avg-auto", "Calculated for you. Switch to “set my pace” to choose your own."))
                        }
                    }
                } @else {
                    div class="ds-row" data-key="pace" {
                        label class="ds-row" {
                            input type="number" class="ds-input ds-input--num" min="0" max="24" value=(short(hours))
                                data-controlled data-input=(at.act(Msg::Hours("$value".into())));
                            span { (t.s("unit-hours", "hours")) }
                        }
                        label class="ds-row" {
                            input type="number" class="ds-input ds-input--num" min="0" max="59" step="5"
                                value=(short(mins)) data-controlled data-input=(at.act(Msg::Minutes("$value".into())));
                            span { (t.s("unit-minutes", "minutes")) }
                        }
                    }
                    input type="range" class="ds-range" data-key="pace-range" min="15" max="480" step="5"
                        value=(short(s.minutes_per_day.min(480.0))) aria-label=(avg_label)
                        aria-valuetext=(minutes(s.minutes_per_day))
                        data-input=(at.act(Msg::Average("$value".into())));
                }
            }
            div class="ds-field" {
                span class="ds-label" { (rhythm_label) }
                (segmented(rhythm_label, "rhythm", true, &rhythms))
                div class="ds-weekdays" {
                    @for (i, &w) in s.weekday_weights.iter().enumerate() {
                        div class="ds-card ds-weekday" {
                            strong { (days[i]) }
                            div class="ds-weekday-bar" aria-hidden="true" {
                                div class="ds-weekday-fill" style={ "height:" (short(w / 4.0 * 100.0)) "%" } {}
                            }
                            span class="ds-hint" {
                                @if w == 0.0 { (t.s("off", "off")) } @else { (minutes(avg * 7.0 * w / sum)) }
                            }
                            div class="ds-weekday-btns" {
                                button type="button" class="ds-mini-btn" disabled[w <= 0.0]
                                    data-do=(at.act(Msg::Weight(i, false)))
                                    aria-label=(t.with("less-on", "Less on {{day}}", &[("day", &days[i])])) {
                                    (glyph(glyphs::MINUS, 12))
                                }
                                button type="button" class="ds-mini-btn" disabled[w >= 4.0]
                                    data-do=(at.act(Msg::Weight(i, true)))
                                    aria-label=(t.with("more-on", "More on {{day}}", &[("day", &days[i])])) {
                                    (glyph(glyphs::PLUS, 12))
                                }
                            }
                        }
                    }
                }
                span class="ds-hint" {
                    (t.s("rhythm-hint", "The average stays the same; the rhythm decides which days carry more of it."))
                }
            }
            div class="ds-field" {
                span class="ds-label" { (skip_label) }
                div class="ds-row" {
                    input type="date" class="ds-input" value=(self.skip) min=(start) max=(s.deadline)
                        aria-label=(skip_label) data-controlled data-input=(at.act(Msg::SkipDraft("$value".into())));
                    button type="button" class="ds-btn ds-btn--ghost ds-btn--sm"
                        disabled[self.skip.is_empty() || s.skip_dates.contains(&self.skip)]
                        data-do=(at.act(Msg::SkipAdd)) {
                        (glyph(glyphs::CALENDAR_X_2, 14))
                        (t.s("skip-add", "Add day off"))
                    }
                }
                @if s.skip_dates.is_empty() {
                    span class="ds-hint" { (t.s("skip-hint", "Travel, exams, a party? Days off get nothing scheduled.")) }
                } @else {
                    div class="ds-chips" {
                        @for d in &s.skip_dates {
                            span class="ds-chip" data-key=(d) {
                                (fmt_day(d, SHORT))
                                button type="button" class="ds-mini-btn" data-do=(at.act(Msg::Skip(d.clone())))
                                    aria-label=(t.with("skip-remove", "Remove {{date}}", &[("date", &fmt_day(d, SHORT))])) {
                                    (glyph(glyphs::X, 12))
                                }
                            }
                        }
                    }
                }
            }
            div class="ds-field" {
                label class="ds-label" for=(overrun) {
                    (t.with("overrun-label", "Let a night run long by up to {{pct}}%", &[("pct", &short(s.overrun_pct))]))
                }
                input id=(overrun) type="range" class="ds-range" min="0" max="100" step="5" value=(short(s.overrun_pct))
                    data-input=(at.act(Msg::Overrun("$value".into())));
                span class="ds-hint" {
                    (t.s("overrun-hint", "Higher means fewer cliffhangers split across nights, but some longer evenings."))
                }
            }
            label class="ds-check" {
                input type="checkbox" checked[s.split_films] data-change=(at.act(Msg::Split));
                span {
                    (t.s("split-films", "Split long films across nights"))
                    span class="ds-hint" style="display:block" {
                        (t.s("split-films-hint", "Endgame in two sittings instead of one 3-hour night."))
                    }
                }
            }
            label class="ds-check" {
                input type="checkbox" checked[state.auto_replan] data-change=(at.act(Msg::Replan));
                span {
                    (t.s("auto-replan", "Re-plan from today automatically"))
                    span class="ds-hint" style="display:block" {
                        (t.s("auto-replan-hint", "Missed a night? The plan reshuffles what’s left across the days you have."))
                    }
                }
            }
            label class="ds-field" {
                span class="ds-label" { (t.s("start-time", "Nightly start time (for calendar export)")) }
                input type="time" class="ds-input" style="max-width:160px" value=(state.watch_time)
                    data-input=(at.act(Msg::WatchTime("$value".into())));
            }
            div class="ds-field" {
                span class="ds-label" { (t.s("presets-label", "Quick picks for the list")) }
                div class="ds-row" {
                    @for (preset, label) in presets {
                        button type="button" class="ds-btn ds-btn--ghost ds-btn--sm" data-do=(at.act(Msg::Preset(preset))) {
                            (label)
                        }
                    }
                }
            }
            div class="ds-row ds-no-print" {
                (self.confirm(at, Reset::Progress, t.s("reset-progress", "Clear watched"),
                    t.s("reset-progress-confirm", "Click again to clear")))
                (self.confirm(at, Reset::All, t.s("reset-all", "Start over"),
                    t.s("reset-all-confirm", "Click again to reset everything")))
            }
        };
        let id = format!("ds-plan-{}", at.win.id);
        group(&id, t.s("plan-title", "Plan settings"), None, None, "ds-stack", None, body)
    }

    /// A button that is pressed twice.
    fn confirm(&self, at: &At<Msg>, what: Reset, label: &str, sure: &str) -> Html {
        let armed = self.armed.is_some_and(|a| a.0 == what);
        html! {
            button type="button" class=(if armed { "ds-btn ds-btn--sand ds-btn--sm" } else { "ds-btn ds-btn--ghost ds-btn--sm" })
                data-do=(at.act(Msg::Reset(what))) {
                (glyph(glyphs::ROTATE_CCW, 14))
                (if armed { sure } else { label })
            }
        }
    }
}
