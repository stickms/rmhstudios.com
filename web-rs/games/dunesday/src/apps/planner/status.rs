//! "Where am I?" (`StatusPanel.tsx`): the ring, four numbers and a verdict, with fixes when the plan runs late.

use kit::Html;
use kit::js::short;
use maud::html;

use super::glyphs::{self, glyph};
use super::parts::{SHORT, fmt_day, group, progress};
use super::{Msg, Planner};
use crate::engine::schedule::minutes;
use crate::ui::app::At;

impl Planner {
    pub(super) fn status(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let book = &at.desk.book;
        let (plan, p) = (&book.plan, &book.progress);
        let circ = 2.0 * std::f64::consts::PI * 56.0;
        let remaining = (p.total_minutes - p.watched_minutes).max(0.0);
        let done = p.titles_total > 0 && p.titles_watched == p.titles_total;
        let value = if p.total_minutes > 0.0 { p.watched_minutes / p.total_minutes } else { 0.0 };
        let streak = t.count("streak-days", "{{count}} day", "{{count}} days", i64::from(p.streak));
        let stat = |label: &str, value: Html| {
            html! {
                div class="ds-card ds-stat" {
                    div class="ds-stat-label" { (label) }
                    div class="ds-stat-value" { (value) }
                }
            }
        };
        let id = format!("ds-status-{}", at.win.id);
        let body = html! {
            div class="ds-status" {
                div class="ds-ring" {
                    svg viewBox="0 0 132 132" aria-hidden="true" {
                        defs {
                            linearGradient id="ds-ring-grad" x1="0" x2="1" y1="0" y2="1" {
                                stop offset="0" stop-color="#8ae65c" {}
                                stop offset="1" stop-color="#19b5f0" {}
                            }
                        }
                        circle cx="66" cy="66" r="56" fill="none" stroke="rgba(150,190,220,0.3)" stroke-width="12" {}
                        circle class="ds-ring-arc" cx="66" cy="66" r="56" fill="none" stroke="url(#ds-ring-grad)"
                            stroke-width="12" stroke-linecap="round" stroke-dasharray=(short(circ))
                            style={ "stroke-dashoffset:" (short(circ * (1.0 - book.pct / 100.0))) "px" } {}
                    }
                    div class="ds-ring-label" {
                        span class="ds-ring-pct" { (book.pct as u32) "%" }
                        span class="ds-hint" { (t.s("watched", "watched")) }
                    }
                }
                div {
                    div class="ds-stats" {
                        (stat(t.s("stat-titles", "Titles"), html! { (p.titles_watched) "/" (p.titles_total) }))
                        (stat(t.s("stat-left", "Time left"), html! { (minutes(remaining)) }))
                        (stat(t.s("stat-pace", "Avg / day"), html! { (minutes(plan.minutes_per_day)) }))
                        (stat(t.s("stat-streak", "Streak"), html! {
                            span style="display:inline-block;vertical-align:-2px;color:#ff8a2b" { (glyph(glyphs::FLAME, 18)) }
                            " " (streak)
                        }))
                    }
                    (progress(value, Some(t.s("progress-label", "Marathon progress")), "", true, "ds-status-progress"))
                    (self.verdict(at, done))
                }
            }
        };
        group(&id, t.s("status-title", "Marathon status"), None, None, "", None, body)
    }

    fn verdict(&self, at: &At<Msg>, done: bool) -> Html {
        let t = at.t;
        let book = &at.desk.book;
        let plan = &book.plan;
        if done {
            return html! {
                div class="ds-banner ds-banner--done" role="status" {
                    (glyph(glyphs::PARTY_POPPER, 18))
                    span { (t.s("all-done", "Every title watched. You are ready for Dunesday!")) }
                }
            };
        }
        if plan.on_time {
            return html! {
                div class="ds-banner ds-banner--ok" role="status" {
                    (glyph(glyphs::CIRCLE_CHECK, 18))
                    span {
                        @if let Some(finish) = &plan.finish_date {
                            (counted(t, "on-track", "On track: you finish {{finish}}, {{count}} day to spare.",
                                "On track: you finish {{finish}}, {{count}} days to spare.", plan.slack_days,
                                &fmt_day(finish, SHORT)))
                        } @else {
                            (t.s("nothing-left", "Nothing left on the list."))
                        }
                    }
                }
            };
        }
        let finish = plan.finish_date.as_deref().map_or_else(|| "—".to_owned(), |d| fmt_day(d, SHORT));
        html! {
            div class="ds-banner ds-banner--late" role="status" {
                (glyph(glyphs::TRIANGLE_ALERT, 18))
                span {
                    @if plan.impossible {
                        (t.with("impossible", "Even round-the-clock viewing can’t fit it all before {{deadline}}. Trim the list.",
                            &[("deadline", &fmt_day(&book.state.settings.deadline, SHORT))]))
                    } @else {
                        (counted(t, "behind", "At this pace you finish {{finish}}, {{count}} day late.",
                            "At this pace you finish {{finish}}, {{count}} days late.", -plan.slack_days, &finish))
                    }
                }
                span class="ds-row" style="margin-left:auto" {
                    @if let Some(fit) = book.fit_minutes.filter(|_| !plan.impossible) {
                        button type="button" class="ds-btn ds-btn--sm" data-do=(at.act(Msg::Mode("fit".into()))) {
                            (t.with("use-fit", "Watch {{pace}}/day instead", &[("pace", &minutes(fit))]))
                        }
                    }
                    @if let Some(by) = &book.essentials_finish {
                        button type="button" class="ds-btn ds-btn--sand ds-btn--sm"
                            data-do=(at.act(Msg::Preset(crate::engine::state::Preset::Essentials))) {
                            (t.with("use-essentials", "Essentials only (done {{finish}})", &[("finish", &fmt_day(by, SHORT))]))
                        }
                    }
                }
            }
        }
    }
}

/// A counted phrase with a date in it.
fn counted(t: kit::T, key: &str, one: &'static str, other: &'static str, count: i64, finish: &str) -> String {
    t.count(key, one, other, count).replace("{{finish}}", finish)
}
