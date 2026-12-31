//! /qotd (`QotdPage`): the day's question is a real post, so this is that post (`post::letter`) set as large as the
//! page, over the past month's questions.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn};
use crate::address::{Address, segment};
use crate::calc::html::{esc, isolated};
use crate::calc::time;
use crate::i18n::use_t;
use crate::layout::poster;
use crate::link::localized;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    day_key: String,
    post_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    day_key: String,
    text: String,
    answer_count: u64,
}

#[derive(Deserialize, Default)]
struct Archive {
    days: Vec<Day>,
}

/// The `?day=` asked for, if it is a date.
fn day_of(address: &Address) -> Option<&str> {
    address.query("day").filter(|d| d.len() == 10 && time::day_of(d).is_some_and(|n| time::key_of(n) == *d))
}

pub(super) fn asks(address: &Address) -> Vec<String> {
    let thread = day_of(address).map_or_else(String::new, |day| ["?day=", day].concat());
    vec![["/api/qotd/thread", &thread].concat(), "/api/qotd/archive".to_owned()]
}

pub(super) fn then(_: &Address, answers: &Answers) -> Vec<String> {
    let Some(thread) = answers.found::<Thread>(0) else { return Vec::new() };
    let id = segment(&thread.post_id);
    vec![["/api/rmharks/", &id].concat(), ["/api/rmharks/", &id, "/comment"].concat()]
}

fn past(days: &[Day], chosen: &str) -> String {
    let t = use_t("f-posts-plus");
    if days.len() <= 1 {
        return String::new();
    }
    let tiles: String = days
        .iter()
        .skip(1)
        .map(|d| {
            let day = time::day_of(&d.day_key).unwrap_or(0);
            let count = t
                .count("qotd-answer-count", "{{n}} answer", "{{n}} answers", d.answer_count as usize)
                .replace("{{n}}", &d.answer_count.to_string());
            let current = if d.day_key == chosen { " aria-current=\"true\"" } else { "" };
            [
                "<li><a href=\"",
                &esc(&localized(&["/qotd?day=", &segment(&d.day_key)].concat())),
                "\"",
                current,
                "><time datetime=\"",
                &esc(&d.day_key),
                "\"><b>",
                &time::date_of(day).to_string(),
                "</b> <span>",
                &esc(super::calendar::weekday_name(time::weekday(day))),
                " · <bdi>",
                &esc(&super::calendar::short(day)),
                "</bdi></span></time><p dir=\"auto\">",
                &esc(&d.text),
                "</p><small>",
                &isolated(&count),
                "</small></a></li>",
            ]
            .concat()
        })
        .collect();
    [
        "<section class=\"qd-past\" aria-labelledby=\"qotd-past\"><h2 id=\"qotd-past\">",
        &esc(t.s("qotd-past", "Past questions")),
        "</h2><ul>",
        &tiles,
        "</ul></section>",
    ]
    .concat()
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-posts-plus");
    let title = t.s("qotd-page-title", "Question of the day");
    let thread = answers.found::<Thread>(0);
    let days = answers.found::<Archive>(1).unwrap_or_default().days;
    let letter = match &thread {
        Some(_) => Some(super::post::letter(answers, 2)?),
        None => None,
    };
    let failed = letter.is_none().then(|| {
        let again = day_of(address).map_or_else(|| "/qotd".to_owned(), |day| ["/qotd?day=", day].concat());
        let html = [
            "<section class=\"qd-failed\"><p>",
            &esc(t.s("qotd-question-load-failed", "Could not load the question")),
            "</p><a data-slot=\"button\" class=\"",
            Variant::Default.class(Size::Default),
            "\" href=\"",
            &esc(&localized(&again)),
            "\">",
            &esc(t.s("retry", "Try again")),
            "</a></section>",
        ]
        .concat();
        view! { <div inner_html=html></div> }
    });
    let chosen = thread.map(|t| t.day_key).or_else(|| day_of(address).map(str::to_owned)).unwrap_or_default();
    let past = past(&days, &chosen);
    let fit = poster(title);
    super::drawn(
        view! {
            <div data-slot="site-main-column" class="qd-page w-full min-w-0 pb-dock">
                <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
                <header class="qd-head"><h1 style=fit>{title}</h1></header>
                {letter}
                {failed}
                <div inner_html=past></div>
            </div>
        }
        .into_any(),
    )
}
