//! Getting Started (`WelcomeApp.tsx`): who is logged on, where the marathon stands, and a task for everything.

use kit::Html;
use maud::html;
use serde::{Deserialize, Serialize};

use super::planner::parts::{self, LONG, fmt_day};
use crate::engine::apps::AppId;
use crate::engine::os::{Params, params};
use crate::engine::schedule::minutes;
use crate::engine::state::DUNESDAY;
use crate::engine::vfs::VIDEOS;
use crate::ui::app::{App, At, Ctx};
use crate::ui::icons::icon;
use crate::ui::view::user_tile;

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Open(AppId),
}

pub struct Welcome;

impl App for Welcome {
    type Msg = Msg;

    fn open(_: &mut Ctx<Msg>) -> Self {
        Self
    }

    fn update(&mut self, Msg::Open(app): Msg, ctx: &mut Ctx<Msg>) {
        let with = if app == AppId::Explorer { params(&[("path", VIDEOS)]) } else { Params::new() };
        ctx.open(app, with);
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let book = &at.desk.book;
        let tasks = [
            (
                AppId::Planner,
                "planner",
                t.s("wc-plan", "Plan your marathon"),
                t.s("wc-plan-text", "Pick a start date and a daily pace, or tell it when you must finish."),
            ),
            (
                AppId::Explorer,
                "folder-videos",
                t.s("wc-list", "Browse the watch list"),
                t.s("wc-list-text", "Every film and show, by phase. Drag one to the Recycle Bin to skip it."),
            ),
            (
                AppId::Calendar,
                "calendar",
                t.s("wc-cal", "See your calendar"),
                t.s("wc-cal-text", "Day by day until Dunesday, and an .ics file for your own calendar."),
            ),
            (
                AppId::Player,
                "player",
                t.s("wc-tonight", "Watch tonight"),
                t.s("wc-tonight-text", "Tonight’s lineup in Media Player — tick titles off as you go."),
            ),
            (
                AppId::Messenger,
                "messenger",
                t.s("wc-ask", "Ask Messenger"),
                t.s("wc-ask-text", "A spoiler-safe AI buddy that knows your plan and the movies."),
            ),
            (
                AppId::Sync,
                "sync",
                t.s("wc-sync", "Sync, calendar feed and Discord"),
                t.s(
                    "wc-sync-text",
                    "Keep devices in step, subscribe from Google or Apple Calendar, post to a channel.",
                ),
            ),
            (
                AppId::Personalize,
                "personalize",
                t.s("wc-personalize", "Personalize Dunesday 7"),
                t.s("wc-personalize-text", "Wallpapers, glass colour, text size, contrast and motion."),
            ),
            (
                AppId::Solitaire,
                "solitaire",
                t.s("wc-games", "Take a break"),
                t.s("wc-games-text", "Solitaire, Spider Solitaire and Minesweeper live in the Start menu."),
            ),
        ];
        let name = at.desk.name();
        let pct = book.pct as u32;
        html! {
            div class="ds-welcome" {
                header class="ds-welcome-head" {
                    (user_tile(at.desk.image(), 64, ""))
                    div {
                        h1 { (t.with("wc-hello", "Welcome, {{name}}", &[("name", &name)])) }
                        p {
                            (t.with("wc-status", "{{pct}}% watched · {{left}} to go · Dunesday is {{date}}", &[
                                ("pct", &pct),
                                ("left", &minutes(book.remaining_minutes)),
                                ("date", &fmt_day(DUNESDAY, LONG)),
                            ]))
                        }
                        (parts::progress(book.pct / 100.0, Some(t.s("wc-progress", "Marathon progress")), "", true, ""))
                        @if let Some(finish) = &book.plan.finish_date {
                            p class="ds-welcome-note" {
                                @if book.plan.on_time {
                                    (t.with("wc-on-time", "At this pace you finish on {{date}}.",
                                        &[("date", &fmt_day(finish, LONG))]))
                                } @else {
                                    (t.with("wc-late", "At this pace you finish on {{date}} — after Dunesday. Open the planner to fix it.",
                                        &[("date", &fmt_day(finish, LONG))]))
                                }
                            }
                        }
                    }
                }
                ul class="ds-welcome-tasks" {
                    @for (app, glyph, title, text) in tasks {
                        li {
                            button type="button" data-do=(at.act(Msg::Open(app))) {
                                (icon(glyph, 40))
                                span { strong { (title) } small { (text) } }
                            }
                        }
                    }
                }
            }
        }
    }
}
