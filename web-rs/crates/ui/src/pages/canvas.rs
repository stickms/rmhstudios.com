//! /canvas (`components/canvas/`): the shared pixel canvas. The board takes the window, the palette lies under it, and
//! an earlier canvas is an address of its own (`?event=`).

use leptos::prelude::*;
use serde::Deserialize;

use super::lights_out::button;
use super::{Answers, Drawn, drawn};
use crate::address::{Address, segment};
use crate::calc::html::{apart, esc, isolated};
use crate::calc::palette::PALETTE;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button::{Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize)]
struct Data {
    event: Option<Event>,
    past: Vec<Event>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    id: String,
    title: String,
    width: u32,
    height: u32,
    cooldown_sec: u32,
    starts_at: String,
    ends_at: String,
    phase: String,
    next_at: Option<String>,
}

pub(super) fn asks(_: &Address) -> Vec<String> {
    vec!["/api/canvas".to_owned()]
}

/// "Opens {{date}}", with the day as a `<time>` the browser writes again with the reader's own hour.
fn at(key: &str, english: &'static str, iso: &str) -> String {
    let day = Moment::read(iso).map(|m| m.day(Day::Medium)).unwrap_or_default();
    let line = use_t("f-canvas").with(key, english, &[("date", &apart("\u{4}"))]);
    let time = [r#"<time data-at datetime=""#, &esc(iso), "\">", &esc(&day), "</time>"].concat();
    isolated(&line).replace('\u{4}', &time)
}

fn stage(event: &Event) -> String {
    let t = use_t("f-canvas");
    let label = t.s("board-label", "Pixel canvas. Drag to pan, scroll to zoom, arrow keys to pick a pixel.");
    let zoom = |name: &str, key: &str, english: &'static str, mark: Icon| {
        let extra = [r#"data-act=""#, name, r#"" aria-label=""#, &esc(t.s(key, english)), "\""].concat();
        button(Variant::Default, Size::IconSm, &extra, &markup(mark, ""))
    };
    [
        r#"<div class="cv-stage"><div class="cv-view" tabindex="0" role="application" aria-label=""#,
        &esc(label),
        r#""><div class="cv-plane" style="width:"#,
        &event.width.to_string(),
        "px;height:",
        &event.height.to_string(),
        r#"px"><canvas width=""#,
        &event.width.to_string(),
        r#"" height=""#,
        &event.height.to_string(),
        r#""></canvas><i class="cv-mark" aria-hidden="true" hidden></i></div></div><div class="cv-zoom">"#,
        &zoom("out", "zoom-out", "Zoom out", Icon::Minus),
        &zoom("in", "zoom-in", "Zoom in", Icon::Plus),
        "</div></div>",
    ]
    .concat()
}

fn tools(event: &Event, signed_in: bool) -> String {
    let t = use_t("f-canvas");
    let mut out = [
        r#"<section class="cv-tools"><div class="cv-palette" role="radiogroup" aria-label=""#,
        &esc(t.s("palette", "Colour")),
        "\">",
    ]
    .concat();
    for (i, hex) in PALETTE.iter().enumerate() {
        let label = t.with("colour-n", "Colour {{n}}", &[("n", &(i + 1))]);
        out += &[
            r#"<button type="button" role="radio" class="cv-swatch" data-act="colour" data-colour=""#,
            &i.to_string(),
            r#"" aria-checked=""#,
            if i == 5 { "true" } else { "false" },
            r#"" aria-label=""#,
            &esc(&label),
            r#"" style="--c:"#,
            hex,
            r#""></button>"#,
        ]
        .concat();
    }
    out += "</div>";
    if signed_in {
        let place =
            button(Variant::Primary, Size::Default, r#"data-act="place" disabled"#, &esc(t.s("place", "Place pixel")));
        let minutes = (f64::from(event.cooldown_sec) / 60.0).round() as u32;
        out += &[
            r#"<div class="cv-place">"#,
            &place,
            r#"<span class="cv-picked" role="status">"#,
            &esc(t.s("pick", "Tap the canvas to pick a pixel")),
            r#"</span><span class="cv-rate">"#,
            &esc(&t.with("cooldown", "One pixel every {{minutes}} min", &[("minutes", &minutes)])),
            "</span></div>",
        ]
        .concat();
    } else {
        out += &[
            r#"<div class="cv-place"><p>"#,
            &esc(t.s("signed-out", "Sign in to place pixels")),
            r#"</p><a data-slot="button" data-variant="default" class=""#,
            Variant::Default.class(Size::Default),
            r#"" href="/login?callbackURL=%2Fcanvas">"#,
            &esc(use_t("common").s("sign-in", "Sign in")),
            "</a></div>",
        ]
        .concat();
    }
    out + "</section>"
}

/// No event: the grid with nothing on it, the sixteen colours, and where the next one is announced.
fn blank() -> String {
    let t = use_t("f-canvas");
    let swatches: String =
        PALETTE.iter().map(|hex| [r#"<i class="cv-swatch" style="--c:"#, hex, r#""></i>"#].concat()).collect();
    [
        r#"<section class="cv-blank"><div class="cv-say"><h2>"#,
        &esc(t.s("none", "No canvas event yet")),
        "</h2><p>",
        &esc(t.s("none-about", "When one opens, everyone paints this grid together, one pixel at a time.")),
        r#"</p><a data-slot="button" data-variant="primary" class=""#,
        Variant::Primary.class(Size::Default),
        r#"" href=""#,
        &crate::link::localized("/calendar"),
        "\">",
        &esc(t.s("none-calendar", "See what is on this week")),
        r#"</a></div></section><div class="cv-palette" aria-hidden="true">"#,
        &swatches,
        "</div>",
    ]
    .concat()
}

pub(super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let data: Data = answers.found(0)?;
    let t = use_t("f-canvas");
    let title = t.s("title", "Community canvas");
    let signed_in = use_user().is_some();
    let base = data.event.as_ref();
    let chosen = address.query("event").and_then(|id| data.past.iter().find(|p| p.id == id));
    let event = chosen.or(base);

    let mut out = String::new();
    match event {
        None => {
            out += &blank();
        }
        Some(event) => {
            let live = event.phase == "live";
            let when = match event.phase.as_str() {
                "upcoming" => at("opens", "Opens {{date}}", &event.starts_at),
                "live" => at("closes", "Closes {{date}}", &event.ends_at),
                _ => esc(t.s("closed", "Closed")),
            };
            out += &[
                r#"<div class="cv-name"><h2 dir="auto">"#,
                &esc(&event.title),
                r#"</h2><p dir="auto">"#,
                &when,
                "</p></div>",
            ]
            .concat();
            if event.phase != "upcoming" {
                out += &stage(event);
            }
            if live {
                out += &tools(event, signed_in);
            }
            if event.phase == "ended" {
                let replay = [markup(Icon::Play, ""), esc(t.s("replay", "Watch the timelapse"))].concat();
                out += &[
                    r#"<section class="cv-replay">"#,
                    &button(Variant::Default, Size::Default, r#"data-act="replay""#, &replay),
                    "</section>",
                ]
                .concat();
            }
        }
    }
    if !data.past.is_empty() {
        let label = esc(t.s("earlier", "Earlier canvases"));
        out += &[r#"<nav class="cv-past" aria-label=""#, &label, r#""><h2>"#, &label, "</h2><ul>"].concat();
        for past in base.into_iter().chain(&data.past) {
            let current = event.is_some_and(|e| e.id == past.id);
            let to = if base.is_some_and(|b| b.id == past.id) {
                "/canvas".to_owned()
            } else {
                ["/canvas?event=", &segment(&past.id)].concat()
            };
            out += &[
                r#"<li><a href=""#,
                &crate::link::localized(&to),
                if current {
                    r#"" aria-current="page"><span aria-hidden="true">● </span><bdi>"#
                } else {
                    r#""><bdi>"#
                },
                &esc(&past.title),
                "</bdi></a></li>",
            ]
            .concat();
        }
        out += "</ul></nav>";
    }

    let id = event.map(|e| e.id.clone()).unwrap_or_default();
    let phase = event.map(|e| e.phase.clone()).unwrap_or_default();
    let next_at = base.filter(|b| event.is_some_and(|e| e.id == b.id)).and_then(|b| b.next_at.clone());
    let (width, height) = event.map_or((0, 0), |e| (e.width, e.height));

    drawn(view! {
        <div data-slot="site-main-column" class="cv-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="cv-head">
                <h1 class="cv-title" style=crate::layout::poster(title)>{title}</h1>
            </header>
            <div
                class="cv-body"
                data-canvas=id
                data-phase=phase
                data-width=width
                data-height=height
                data-next=next_at
                inner_html=out
            ></div>
        </div>
    })
}
