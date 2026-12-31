//! /predictions?tab=forecasting (`components/forecasting/ForecastingPanel.tsx`): the season's standings, a member's own
//! calibration, and an admin's new season. And what a member who shut themselves out of money games gets instead of the
//! whole page (`components/settings/ExcludedNotice.tsx`).

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::calc::html::esc;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::layout::Waiting;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Limits {
    self_excluded_until: Option<String>,
}

impl Limits {
    /// When the exclusion that holds now ends (`readExclusionNotice`): a past one hides nothing.
    pub(super) fn excluded_until(&self) -> Option<Moment> {
        let now =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        self.self_excluded_until.as_deref().and_then(Moment::read).filter(|at| at.ms() > now)
    }
}

#[derive(Deserialize)]
struct Seasons {
    board: Option<Board>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Board {
    season: Season,
    resolved_count: u32,
    leaderboard: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Season {
    title: String,
    market_count: u32,
}

#[derive(Deserialize)]
struct Row {
    points: f64,
    scored: u32,
    user: Option<Who>,
}

#[derive(Deserialize)]
struct Who {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
struct Mine {
    calibration: Option<Calibration>,
}

#[derive(Deserialize)]
struct Calibration {
    n: u32,
    brier: f64,
    skill: f64,
    enough: bool,
    buckets: Vec<Bucket>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bucket {
    count: f64,
    mean_forecast: f64,
    observed: f64,
}

#[derive(Deserialize)]
struct Open {
    markets: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    id: String,
    title: String,
}

/// Fewer resolved forecasts than this say nothing yet.
const MIN_FOR_PROFILE: &str = "20";

/// The whole page of a self-excluded member: the title, one calm sentence and the way to the setting.
pub(super) fn excluded(title: &'static str, limits: Option<Limits>) -> Option<Drawn> {
    let t = use_t("exclusion-hides");
    // Before the answers are in, only the title stands.
    let notice = limits.map(|limits| {
        let until = limits.self_excluded_until.as_deref().and_then(Moment::read);
        let date = until.map(|at| at.day(Day::Long)).unwrap_or_default();
        let heading = t.with("excluded-title", "You excluded yourself from staking until {{date}}", &[("date", &date)]);
        view! {
            <div data-slot="empty-state" class="dep-empty">
                <p class="t-heading">{heading.into_owned()}</p>
                <p class="t-body">
                    {t.s("excluded-body", "Coin games are hidden from menus and search while it lasts. Nothing else on the site changed.")}
                </p>
                <a href="/settings/privacy" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default)>
                    {t.s("excluded-settings", "Play limits")}
                </a>
            </div>
        }
    });
    drawn(view! {
        <div data-slot="site-main-column" class="dep-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="dep-head">
                <h1 class="dep-title" style=crate::layout::poster(title)>{title}</h1>
            </header>
            <div class="dep-board">
                {match notice {
                    Some(notice) => notice.into_any(),
                    None => view! { <Waiting height="12rem" /> }.into_any(),
                }}
            </div>
        </div>
    })
}

fn season(found: Seasons) -> String {
    let t = use_t("f-forecasting");
    let mut out =
        [r#"<section class="dep-sheet"><h2 class="t-label">"#, &esc(t.s("season", "Forecasting season")), "</h2>"]
            .concat();
    match found.board {
        None => {
            let words = t.s("no-season", "No season is running yet.");
            out += &["<p>", &esc(words), "</p>", &open_places(), &to_markets()].concat();
        }
        Some(board) => {
            let meta = t
                .count(
                    "season-meta",
                    "{{title}}: {{resolved}} of {{total}} market resolved. Points only, no coins.",
                    "{{title}}: {{resolved}} of {{total}} markets resolved. Points only, no coins.",
                    board.season.market_count as usize,
                )
                .replace("{{resolved}}", &board.resolved_count.to_string())
                .replace("{{total}}", &board.season.market_count.to_string())
                .replace("{{title}}", &board.season.title);
            out += &[r#"<p dir="auto">"#, &esc(&meta), "</p>"].concat();
            if board.leaderboard.is_empty() {
                let none = t.s("no-scores", "Scores appear once a season market resolves.");
                out += &["<p>", &esc(none), "</p>", &open_places()].concat();
            } else {
                out += r#"<ol class="dep-standings">"#;
                for (place, row) in board.leaderboard.iter().enumerate() {
                    let name = row.user.as_ref().and_then(|u| u.name.as_deref().or(u.handle.as_deref()));
                    let scored = t.with("scored", "{{n}} scored", &[("n", &row.scored.to_string())]);
                    out += &[
                        "<li><span>",
                        &(place + 1).to_string(),
                        "</span><bdi>",
                        &esc(name.unwrap_or_default()),
                        "</bdi><small>",
                        &esc(&scored),
                        "</small><b>",
                        &row.points.to_string(),
                        "</b></li>",
                    ]
                    .concat();
                }
                out += "</ol>";
            }
        }
    }
    out + "</section>"
}

/// The one thing to do about an empty record.
fn to_markets() -> String {
    let t = use_t("f-forecasting");
    [
        r#"<a data-slot="button" data-variant="default" class=""#,
        Variant::Default.class(Size::Default),
        r#"" href=""#,
        &crate::link::localized("/predictions"),
        "\">",
        &esc(t.s("go-forecast", "Forecast a market")),
        "</a>",
    ]
    .concat()
}

/// The first three places of the standings, with nobody in them yet.
fn open_places() -> String {
    let rows: String =
        (1..=3).map(|place| format!(r#"<li><span>{place}</span><bdi></bdi><small></small><b>0</b></li>"#)).collect();
    [r#"<ol class="dep-standings dep-standings--open" aria-hidden="true">"#, &rows, "</ol>"].concat()
}

fn curve(buckets: &[Bucket], label: &str) -> String {
    const SIDE: f64 = 160.0;
    let at = |b: &Bucket| (format!("{:.1}", b.mean_forecast * SIDE), format!("{:.1}", SIDE - b.observed * SIDE));
    let points: Vec<String> = buckets.iter().map(at).map(|(x, y)| [&x, ",", &y].concat()).collect();
    let mut out = [
        r#"<svg class="dep-curve" viewBox="0 0 160 160" role="img" aria-label=""#,
        &esc(label),
        r#""><line x1="0" y1="160" x2="160" y2="0" stroke-dasharray="3 3"/><polyline fill="none" points=""#,
        &points.join(" "),
        r#""/>"#,
    ]
    .concat();
    for bucket in buckets {
        let (x, y) = at(bucket);
        let r = format!("{:.1}", 2.0 + (bucket.count / 5.0).min(4.0));
        out += &[r#"<circle cx=""#, &x, r#"" cy=""#, &y, r#"" r=""#, &r, r#""/>"#].concat();
    }
    out + "</svg>"
}

fn calibration(mine: Option<Calibration>) -> String {
    let t = use_t("f-forecasting");
    let mut out =
        [r#"<section class="dep-sheet"><h2 class="t-label">"#, &esc(t.s("calibration", "Your calibration")), "</h2>"]
            .concat();
    match mine {
        Some(mine) if mine.enough => {
            let label = t.s("curve-aria", "Calibration curve: forecast against observed frequency");
            out += &[r#"<div class="dep-profile">"#, &curve(&mine.buckets, label), "<dl>"].concat();
            for (term, value) in [
                (t.s("forecasts", "Forecasts"), mine.n.to_string()),
                (t.s("brier", "Brier score"), format!("{:.3}", mine.brier)),
                (t.s("skill", "Skill vs 50%"), format!("{}%", (mine.skill * 100.0).round())),
            ] {
                out += &["<dt>", &esc(term), "</dt><dd>", &value, "</dd>"].concat();
            }
            out += "</dl></div>";
        }
        mine => {
            let n = mine.map_or(0, |m| m.n).to_string();
            let words = t.with(
                "not-enough",
                "Not enough data yet: {{n}} of {{min}} resolved forecasts.",
                &[("n", &n), ("min", &MIN_FOR_PROFILE)],
            );
            out += &[
                r#"<div class="dep-profile">"#,
                &curve(&[], t.s("curve-aria", "Calibration curve: forecast against observed frequency")),
                r#"<p class="dep-count" dir="ltr">"#,
                &n,
                "<small>/",
                MIN_FOR_PROFILE,
                "</small></p></div><p>",
                &esc(&words),
                "</p>",
                &to_markets(),
            ]
            .concat();
        }
    }
    out + "</section>"
}

/// An admin's new season over markets that are open. `browser/predictions.rs` sends it.
fn new_season(markets: &[Choice]) -> String {
    let t = use_t("f-forecasting");
    let field = |name: &str, kind: &str, label: &str, more: &str| {
        [
            r#"<input data-slot="input" class="dep-input" name=""#,
            name,
            r#"" type=""#,
            kind,
            r#"" aria-label=""#,
            &esc(label),
            "\" ",
            more,
            ">",
        ]
        .concat()
    };
    let title = t.s("season-title", "Season title");
    let mut out = [
        r#"<details class="dep-sheet dep-season"><summary>"#,
        &esc(t.s("new-season", "New season (admin)")),
        r#"</summary><form data-season data-created=""#,
        &esc(t.s("created", "Season created")),
        r#"" data-failed=""#,
        &esc(t.s("create-failed", "Check the title, dates and markets")),
        r#"">"#,
        &field("title", "text", title, &[r#"maxlength="80" required placeholder=""#, &esc(title), "\""].concat()),
        r#"<div class="dep-row">"#,
        &field("starts", "date", t.s("starts", "Starts"), "required"),
        &field("ends", "date", t.s("ends", "Ends"), "required"),
        "</div><ul>",
    ]
    .concat();
    for market in markets {
        out += &[
            r#"<li><label><input type="checkbox" name="market" value=""#,
            &esc(&market.id),
            r#""> <span dir="auto">"#,
            &esc(&market.title),
            "</span></label></li>",
        ]
        .concat();
    }
    out + &[
        r#"</ul><button type="submit" data-slot="button" data-variant="default" class=""#,
        Variant::Default.class(Size::Sm),
        r#"">"#,
        &esc(t.s("create-season", "Create season")),
        "</button></form></details>",
    ]
    .concat()
}

/// The tab's sheets. `asks` are the seasons and the open markets; a member's calibration is the answer at `mine`.
pub(super) fn forecasting(answers: &Answers, mine: Option<usize>, admin: bool) -> Option<String> {
    let mut out = season(answers.found(0)?);
    if let Some(at) = mine {
        out += &calibration(answers.found::<Mine>(at)?.calibration);
    }
    if admin {
        out += &new_season(&answers.found::<Open>(1)?.markets);
    }
    Some(out)
}
