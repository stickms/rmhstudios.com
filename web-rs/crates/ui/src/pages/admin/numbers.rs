//! The pages of figures: /admin/analytics (`analytics.tsx`) and the headline figures the front page shows too.

use leptos::prelude::*;
use serde::Deserialize;

use super::super::{Answers, Drawn};
use super::desk::{self, Frame};
use crate::address::Address;
use crate::i18n::use_t;

#[derive(Deserialize)]
pub(super) struct Analytics {
    users: Users,
    content: Content,
    moderation: Moderation,
    economy: Economy,
    #[serde(rename = "postsPerDay")]
    posts_per_day: Vec<PerDay>,
}

#[derive(Deserialize)]
struct Users {
    total: u64,
    new7: u64,
    new30: u64,
    active7: u64,
}

#[derive(Deserialize)]
struct Content {
    posts: u64,
    posts7: u64,
    comments: u64,
    builds: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Moderation {
    pending_reports: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Economy {
    coins_in_circulation: f64,
}

#[derive(Deserialize)]
struct PerDay {
    day: String,
    count: f64,
}

fn this_week(n: u64) -> String {
    use_t("admin").count("stat-new-this-week", "+{{count}} this week", "+{{count}} this week", n as usize).into_owned()
}

pub(super) fn headline(data: &Analytics) -> AnyView {
    let t = use_t("admin");
    let of =
        |key: &str, english: &'static str, n: u64, note: String| (t.s(key, english).to_owned(), desk::num(n), note);
    desk::stats(vec![
        of("stat-users", "Users", data.users.total, this_week(data.users.new7)),
        of("stat-active-7d", "Active (7d)", data.users.active7, t.s("stat-posted-recently", "posted recently").into()),
        of("stat-posts", "Posts", data.content.posts, this_week(data.content.posts7)),
        of("stat-open-reports", "Open reports", data.moderation.pending_reports, String::new()),
    ])
}

fn rest(data: &Analytics) -> AnyView {
    let t = use_t("admin");
    let of = |key: &str, english: &'static str, value: String| (t.s(key, english).to_owned(), value, String::new());
    desk::stats(vec![
        of("stat-comments", "Comments", desk::num(data.content.comments)),
        of("stat-builds", "Builds", desk::num(data.content.builds)),
        of("stat-new-30d", "New (30d)", desk::num(data.users.new30)),
        of("stat-coins-in-circulation", "Coins in circulation", desk::decimal(data.economy.coins_in_circulation)),
    ])
}

pub(in super::super) fn analytics_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/analytics".to_owned()])
}

pub(in super::super) fn analytics(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let body = match answers.found::<Analytics>(1) {
        None => desk::empty(t.s("analytics-load-error", "Could not load analytics.")),
        Some(data) => {
            let points = data.posts_per_day.iter().map(|d| (d.day.get(5..).unwrap_or(&d.day).to_owned(), d.count));
            let chart = desk::bars(t.s("posts-per-day-14d", "Posts per day (14 days)"), points.collect());
            view! { {headline(&data)} {rest(&data)} {chart} }.into_any()
        }
    };
    desk::page(address, answers, Frame::of("/admin/analytics").title(t.s("analytics", "Analytics")), body)
}
