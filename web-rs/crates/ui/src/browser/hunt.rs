//! The hunt of /hunt: read once the page is shown, the answer sent, and the board of the fastest.

use std::cell::Cell;
use std::rc::Rc;

use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use web_sys::{Element, HtmlButtonElement, HtmlInputElement};

use super::dom::{esc, find, set_attr};
use super::{api, document, listen};
use crate::i18n::use_t;
use crate::islands::toast;

#[derive(Deserialize)]
struct Hunt {
    state: Option<State>,
    board: Option<Board>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    title: String,
    total: usize,
    solved: usize,
    finished: bool,
    duration_ms: Option<f64>,
    hint: Option<String>,
}

#[derive(Deserialize)]
struct Board {
    rows: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    duration_ms: Option<f64>,
    user: User,
}

#[derive(Deserialize)]
struct User {
    name: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
struct Answer<'a> {
    answer: &'a str,
}

#[derive(Deserialize)]
struct Verdict {
    correct: bool,
    #[serde(default)]
    finished: bool,
}

/// `formatDuration` (`lib/delight/shared.ts`).
fn duration(ms: Option<f64>) -> String {
    let s = (ms.unwrap_or(0.0) / 1000.0).round().max(0.0) as u64;
    let (h, m) = (s / 3600, s % 3600 / 60);
    if h > 0 {
        format!("{h}h {m}m")
    } else if m > 0 {
        format!("{m}m {}s", s % 60)
    } else {
        format!("{s}s")
    }
}

fn board(board: Option<&Board>) -> String {
    let t = use_t("f-delight");
    let mut out = [
        r#"<section class="hn-board" aria-labelledby="hn-board"><h2 id="hn-board">"#,
        &esc(t.s("hunt-board", "Fastest finishers")),
        "</h2>",
    ]
    .concat();
    let rows = board.map(|b| b.rows.as_slice()).unwrap_or_default();
    if rows.is_empty() {
        out += &["<p>", &esc(t.s("hunt-board-empty", "Nobody has finished yet.")), "</p>"].concat();
    } else {
        out += "<ol>";
        for (i, row) in rows.iter().enumerate() {
            let name = row.user.name.as_deref().unwrap_or_default();
            out += &[
                "<li><span>",
                &(i + 1).to_string(),
                "</span>",
                &crate::avatar::html(row.user.image.as_deref(), "", 32, "shrink-0"),
                "<bdi>",
                &esc(name),
                "</bdi><span>",
                &duration(row.duration_ms),
                "</span></li>",
            ]
            .concat();
        }
        out += "</ol>";
    }
    out + "</section>"
}

fn page(hunt: &Hunt) -> String {
    let t = use_t("f-delight");
    let Some(state) = &hunt.state else {
        return [
            r#"<div class="hn-none"><p>"#,
            &esc(t.s("hunt-none", "No hunt is running right now")),
            "</p><span>",
            &esc(t.s("hunt-none-desc", "Check back later.")),
            "</span></div>",
        ]
        .concat();
    };
    let progress = t
        .count(
            "hunt-progress",
            "{{solved}} of {{total}} clue solved",
            "{{solved}} of {{total}} clues solved",
            state.total,
        )
        .replace("{{solved}}", &state.solved.to_string())
        .replace("{{total}}", &state.total.to_string());
    let mut out = [
        r#"<section class="hn-clue"><h2 dir="auto">"#,
        &esc(&state.title),
        r#"</h2><p class="hn-count" aria-hidden="true" dir="ltr">"#,
        &state.solved.to_string(),
        "<small>/",
        &state.total.to_string(),
        r#"</small></p><p class="hn-progress">"#,
        &esc(&progress),
        "</p>",
    ]
    .concat();
    if state.finished {
        let done = t.with(
            "hunt-finished",
            "Finished in {{time}}. You earned the Site Hunter badge.",
            &[("time", &duration(state.duration_ms))],
        );
        out += &[r#"<p class="hn-hint">"#, &esc(&done), "</p>"].concat();
    } else {
        let hint = state
            .hint
            .as_deref()
            .unwrap_or_else(|| t.s("hunt-no-hint", "Explore. The next clue is hidden somewhere on the site."));
        let answer = esc(t.s("hunt-answer", "Your answer"));
        out += &[
            r#"<p class="hn-hint" dir="auto">"#,
            &esc(hint),
            r#"</p><form class="hn-form"><input data-slot="input" name="answer" maxlength="120" autocomplete="off" aria-label=""#,
            &answer,
            r#"" placeholder=""#,
            &answer,
            r#""><button type="submit" data-slot="button" class=""#,
            crate::ui::button::PRIMARY,
            r#"" disabled>"#,
            &esc(t.s("hunt-submit", "Submit")),
            "</button></form>",
        ]
        .concat();
    }
    out + "</section>" + &board(hunt.board.as_ref())
}

async fn read(stage: &Element) -> bool {
    match api::get::<Hunt>("/api/hunt").await {
        Ok(hunt) => {
            stage.set_inner_html(&page(&hunt));
            set_attr(stage, "aria-busy", None);
            true
        }
        Err(_) => false,
    }
}

async fn start(stage: Element) {
    if !read(&stage).await {
        let t = use_t("f-delight");
        let words = esc(t.s("hunt-unread", "Could not load the hunt. Reload to try again."));
        stage.set_inner_html(&[r#"<div class="hn-none"><p>"#, &words, "</p></div>"].concat());
        set_attr(&stage, "aria-busy", None);
    }
}

pub fn attach() {
    let Ok(Some(stage)) = document().query_selector("[data-hunt]") else { return };
    spawn_local(start(stage.clone()));
    let within = stage.clone();
    listen(&stage, "input", false, move |_| {
        if let (Some(input), Some(send)) =
            (find::<HtmlInputElement>(&within, "[name=answer]"), find::<HtmlButtonElement>(&within, "[type=submit]"))
        {
            send.set_disabled(input.value().trim().is_empty() || send.has_attribute("aria-busy"));
        }
    });
    let busy: Rc<Cell<bool>> = Rc::default();
    let within = stage.clone();
    listen(&stage, "submit", false, move |event| {
        event.prevent_default();
        let Some(input) = find::<HtmlInputElement>(&within, "[name=answer]") else { return };
        let answer = input.value();
        if answer.trim().is_empty() || busy.replace(true) {
            return;
        }
        let send = find::<HtmlButtonElement>(&within, "[type=submit]");
        if let Some(send) = &send {
            send.set_disabled(true);
            set_attr(send, "aria-busy", Some("true"));
        }
        let (stage, busy) = (within.clone(), busy.clone());
        spawn_local(async move {
            let t = use_t("f-delight");
            match api::send::<Verdict>("POST", "/api/hunt/answer", &Answer { answer: &answer }).await {
                Ok(Verdict { correct: false, .. }) => {
                    toast::error(t.s("hunt-wrong", "Not quite. Keep looking."));
                }
                Ok(Verdict { finished, .. }) => {
                    toast::success(if finished {
                        t.s("hunt-done-toast", "You finished the hunt!")
                    } else {
                        t.s("hunt-right", "Correct! The next clue is waiting.")
                    });
                    read(&stage).await;
                }
                Err(error) => {
                    let words = error.message.filter(|m| !m.is_empty());
                    toast::error(words.unwrap_or_else(|| t.s("hunt-error", "Could not check that").to_owned()));
                }
            }
            busy.set(false);
            if let Some(send) = &send {
                set_attr(send, "aria-busy", None);
                send.set_disabled(false);
            }
        });
    });
}
