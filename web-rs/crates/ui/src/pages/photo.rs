//! /photo-of-the-day (`PhotoPage`): yesterday's winner as a print the width of the page, today's nominations as a
//! contact sheet with their votes set large, and a viewfinder to nominate through.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn};
use crate::address::Address;
use crate::calc::html::{apart, esc, isolated};
use crate::calc::time;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::layout::poster;
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize)]
struct By {
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    day_key: String,
    image_url: String,
    #[serde(default)]
    caption: String,
    #[serde(default)]
    votes: u64,
    #[serde(default)]
    mine: bool,
    by: By,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    today: String,
    voted_for: Option<String>,
    nominations: Vec<Entry>,
    winners: Vec<Entry>,
}

pub(super) fn asks(_: &Address) -> Vec<String> {
    vec!["/api/photo-of-the-day".to_owned()]
}

fn picture(entry: &Entry, extra: &str) -> String {
    [
        "<img src=\"",
        &esc(&entry.image_url),
        "\" alt=\"",
        &esc(&entry.caption),
        "\" width=\"1600\" height=\"900\"",
        extra,
        ">",
    ]
    .concat()
}

fn winner(entry: &Entry) -> String {
    let t = use_t("f-delight");
    let by = t.with("potd-by", "By {{name}}", &[("name", &apart(entry.by.name.as_deref().unwrap_or_default()))]);
    let caption =
        Some(&entry.caption).filter(|c| !c.is_empty()).map(|c| ["<p dir=\"auto\">", &esc(c), "</p>"].concat());
    [
        "<section class=\"ph-winner\" aria-labelledby=\"potd-winner\"><figure>",
        &picture(entry, " fetchpriority=\"high\""),
        "<figcaption><h2 id=\"potd-winner\">",
        &esc(t.s("potd-winner", "Yesterday’s winner")),
        "</h2>",
        &caption.unwrap_or_default(),
        "<p class=\"ph-by\">",
        &isolated(&by),
        "</p></figcaption></figure></section>",
    ]
    .concat()
}

/// The viewfinder a member who has not nominated today sends a picture through.
fn finder() -> String {
    let t = use_t("f-delight");
    let caption = esc(t.s("potd-caption", "Caption (optional)"));
    [
        "<form class=\"ph-finder\" data-nominate data-done=\"",
        &esc(t.s("potd-nominated", "Nominated! Voting runs until midnight UTC.")),
        "\"><label class=\"ph-window\"><img data-preview alt=\"\" hidden><span>",
        &markup(Icon::Camera, "h-10 w-10"),
        &esc(t.s("potd-image", "Your image (up to 5 MB)")),
        "</span><input type=\"file\" name=\"image\" accept=\"image/*\" required></label><div><input class=\"ph-field\" name=\"caption\" maxlength=\"140\" aria-label=\"",
        &caption,
        "\" placeholder=\"",
        &caption,
        "\"><button type=\"submit\" data-slot=\"button\" class=\"",
        Variant::Primary.class(Size::Default),
        "\">",
        &markup(Icon::Camera, "h-4 w-4"),
        &esc(t.s("potd-nominate", "Nominate")),
        "</button></div></form>",
    ]
    .concat()
}

fn frame(n: &Entry, voted: Option<&str>, signed: bool, admin: bool) -> String {
    let t = use_t("f-delight");
    let caption = Some(n.caption.as_str()).filter(|c| !c.is_empty()).unwrap_or(t.s("potd-untitled", "Untitled"));
    let votes = t
        .count("potd-votes", "{{count}} vote", "{{count}} votes", n.votes as usize)
        .replace("{{count}}", &n.votes.to_string());
    let chosen = voted == Some(n.id.as_str());
    let vote = (signed && !n.mine).then(|| {
        [
            "<button type=\"button\" data-slot=\"button\" class=\"",
            (if chosen { Variant::Primary } else { Variant::Default }).class(Size::Default),
            "\" data-act=\"vote\" data-id=\"",
            &esc(&n.id),
            "\" aria-pressed=\"",
            if chosen { "true" } else { "false" },
            "\"",
            if voted.is_some() { " disabled" } else { "" },
            ">",
            &markup(if chosen { Icon::Check } else { Icon::ThumbsUp }, "h-4 w-4"),
            &esc(t.s("potd-vote", "Vote")),
            "</button>",
        ]
        .concat()
    });
    let remove = (n.mine || admin).then(|| {
        [
            "<button type=\"button\" data-slot=\"button\" class=\"",
            Variant::Ghost.class(Size::IconSm),
            " ph-remove\" data-act=\"remove\" data-id=\"",
            &esc(&n.id),
            "\" aria-label=\"",
            &esc(t.s("potd-remove", "Remove photo")),
            "\">",
            &markup(Icon::Trash2, "h-4 w-4"),
            "</button>",
        ]
        .concat()
    });
    [
        "<li",
        if chosen { " data-chosen" } else { "" },
        ">",
        &picture(n, " loading=\"lazy\""),
        "<div class=\"ph-under\"><b aria-hidden=\"true\">",
        &n.votes.to_string(),
        "</b><div><p dir=\"auto\">",
        &esc(caption),
        "</p><p class=\"ph-by\"><bdi>",
        &esc(n.by.name.as_deref().unwrap_or_default()),
        "</bdi> · <bdi>",
        &esc(&votes),
        "</bdi></p></div></div><div class=\"ph-acts\">",
        &vote.unwrap_or_default(),
        &remove.unwrap_or_default(),
        "</div></li>",
    ]
    .concat()
}

/// Everything under the title: what the script draws again after a vote, a nomination or a removal.
fn inside(day: &Day) -> String {
    let t = use_t("f-delight");
    let user = use_user();
    let (signed, admin) = (user.is_some(), user.is_some_and(|u| u.is_admin));
    let before = time::day_of(&day.today).map(|d| time::key_of(d - 1)).unwrap_or_default();
    let yesterday = day.winners.iter().find(|w| w.day_key == before);
    let older: Vec<&Entry> = day.winners.iter().filter(|w| w.day_key != before).collect();
    let nominate = (signed && !day.nominations.iter().any(|n| n.mine)).then(finder);
    let today = if day.nominations.is_empty() {
        ["<p class=\"ph-none\">", &esc(t.s("potd-none", "No nominations yet. Be the first!")), "</p>"].concat()
    } else {
        let frames: String =
            day.nominations.iter().map(|n| frame(n, day.voted_for.as_deref(), signed, admin)).collect();
        ["<ul>", &frames, "</ul>"].concat()
    };
    let past = (!older.is_empty()).then(|| {
        let tiles: String = older
            .iter()
            .map(|w| {
                let date = time::day_of(&w.day_key).map(super::calendar::short).unwrap_or_default();
                [
                    "<li>",
                    &picture(w, " loading=\"lazy\""),
                    "<p><time datetime=\"",
                    &esc(&w.day_key),
                    "\"><bdi>",
                    &esc(&date),
                    "</bdi></time></p></li>",
                ]
                .concat()
            })
            .collect();
        [
            "<section class=\"ph-past\" aria-labelledby=\"potd-past\"><h2 id=\"potd-past\">",
            &esc(t.s("potd-past", "Recent winners")),
            "</h2><ul>",
            &tiles,
            "</ul></section>",
        ]
        .concat()
    });
    let door = (!signed).then(|| {
        [
            "<p class=\"ph-door\"><a data-slot=\"button\" class=\"",
            Variant::Primary.class(Size::Default),
            "\" href=\"",
            &esc(&localized("/login?callbackURL=%2Fphoto-of-the-day")),
            "\">",
            &esc(use_t("common").s("sign-in", "Sign in")),
            "</a></p>",
        ]
        .concat()
    });
    [
        yesterday.map(winner).unwrap_or_default(),
        nominate.unwrap_or_default(),
        "<section class=\"ph-today\" aria-labelledby=\"potd-today\"><h2 id=\"potd-today\">".to_owned(),
        esc(t.s("potd-today", "Today’s nominations")),
        "</h2>".to_owned(),
        today,
        door.unwrap_or_default(),
        "</section>".to_owned(),
        past.unwrap_or_default(),
    ]
    .concat()
}

pub(super) fn redraw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let html = inside(&answers.found(0)?);
    super::drawn(view! { <div inner_html=html></div> })
}

pub(super) fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-delight");
    let title = t.s("potd-title", "Photo of the day");
    let about = t.s(
        "potd-desc",
        "Nominate one image a day, such as a photo-mode capture. Everyone gets one vote; the winner is featured tomorrow.",
    );
    let html = inside(&answers.found(0)?);
    let fit = poster(title);
    let failed = t.s("potd-error", "Something went wrong");
    super::drawn(view! {
        <div data-slot="site-main-column" class="ph-page w-full min-w-0 pb-dock" data-time="photo" data-failed=failed>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="ph-head">
                <h1 style=fit>{title}</h1>
                <p>{about}</p>
            </header>
            <div data-photo inner_html=html></div>
        </div>
    })
}
