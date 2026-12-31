//! /study/:deckId/practice (`PracticeTest`): the test's setup is drawn here; its questions and what came of them are
//! `browser/practice.rs`.

use leptos::prelude::*;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::calc::practice::{self, Deck, Setup};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::link::localized;
use crate::ui::button::{Size, Variant};

pub(super) fn asks(address: &Address) -> Vec<String> {
    vec![["/api/study/decks/", &segment(address.param("deckId")), "/test"].concat()]
}

/// How the server compares, for the setup it draws; the browser draws it again with Unicode's rules.
fn norm(text: &str) -> String {
    text.trim().to_lowercase()
}

fn nothing(title: &str, description: &str, to: Option<(&str, &str)>) -> String {
    let mut html = [r#"<div class="pt-nothing"><h2>"#, &esc(title), "</h2>"].concat();
    if !description.is_empty() {
        html += &["<p>", &esc(description), "</p>"].concat();
    }
    if let Some((href, label)) = to {
        html += &[
            r#"<a data-slot="button" class=""#,
            Variant::Default.class(Size::Default),
            r#"" href=""#,
            &esc(&localized(href)),
            r#"">"#,
            &esc(label),
            "</a>",
        ]
        .concat();
    }
    html + "</div>"
}

pub(super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("study-tests");
    let title = t.s("title", "Practice test");
    let (back, body) = match answers.said::<Deck>(0)? {
        Said::Missing => (
            String::new(),
            nothing(
                t.s("deck-not-found", "Deck not found"),
                "",
                Some(("/study", t.s("back-to-decks", "Back to decks"))),
            ),
        ),
        Said::Found(deck) => {
            let back = [
                r#"<a class="pt-back" href=""#,
                &esc(&localized(&["/study/", &segment(&deck.deck.id)].concat())),
                r#"">"#,
                &markup(Icon::ArrowLeft, "h-5 w-5 rtl:-scale-x-100"),
                r#"<span dir="auto">"#,
                &esc(&deck.deck.title),
                "</span></a>",
            ]
            .concat();
            let body = if deck.cards.is_empty() {
                nothing(
                    t.s("empty-title", "This deck has no cards yet"),
                    t.s("empty-body", "Add cards to the deck, then come back to test yourself."),
                    None,
                )
            } else {
                let data = serde_json::to_string(&deck).ok()?.replace('<', "\\u003c");
                let note = if deck.signed_in {
                    String::new()
                } else {
                    [
                        r#"<p class="pt-note">"#,
                        &esc(t.s("signed-out-note", "You are not signed in, so your result will not be saved.")),
                        "</p>",
                    ]
                    .concat()
                };
                [
                    r#"<div data-practice data-build-failed=""#,
                    &esc(t.s("build-failed", "Could not build a test from this deck")),
                    r#"">"#,
                    &note,
                    r#"<div data-stage>"#,
                    &practice::setup_html(&deck.cards, &Setup::first(&deck.cards), &norm),
                    r#"</div><p class="sr-only" aria-live="polite" data-said></p><script type="application/json" data-deck>"#,
                    &data,
                    "</script></div>",
                ]
                .concat()
            };
            (back, body)
        }
    };
    let html = [back, ["<h1>", &esc(title), "</h1>"].concat(), body].concat();
    let view = view! {
        <div data-slot="site-main-column" class="st-page pt-page w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <div inner_html=html></div>
        </div>
    };
    Some(drawn(view)?.with_head(Head {
        title: "Practice test | RMH Studios".to_owned(),
        description: "A practice test made from one of your flashcard decks.".to_owned(),
        path: ["/study/", &segment(address.param("deckId")), "/practice"].concat(),
        hidden: true,
        ..Head::default()
    }))
}
