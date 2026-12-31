//! What works on /study/:deckId/practice: the setup, one question a screen (Check, then Next), the results and their
//! saving. The questions are built here from a seed, so "retake" gives the same test.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use leptos::prelude::{document, window};
use leptos::task::spawn_local;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlAudioElement, HtmlElement, HtmlInputElement, KeyboardEvent};

use super::dom::{self, all, find, set_attr};
use super::{api, listen, page_locale};
use crate::calc::html::esc;
use crate::calc::practice::{
    self, Deck, Direction, Grade, KINDS, Kind, MAX_QUESTIONS, Options, Prompt, Question, Response, Setup,
};
use crate::calc::review;
use crate::i18n::{use_t, with_locale};
use crate::icons::{Icon, markup};
use crate::islands::toast;

#[derive(Clone, Copy, PartialEq)]
enum Saved {
    Nothing,
    Saving,
    Done,
    Failed,
    SignedOut,
}

struct Run {
    options: Options,
    seed: u32,
    questions: Vec<Question>,
    answers: Vec<Option<Response>>,
    at: usize,
    draft: Option<Response>,
    checked: bool,
    started: f64,
}

#[derive(Default)]
struct State {
    run: Option<Run>,
    /// The term waiting for its definition.
    selected: Option<String>,
    sound: Option<HtmlAudioElement>,
}

struct Page {
    root: Element,
    stage: Element,
    deck: Deck,
    setup: RefCell<Setup>,
    state: RefCell<State>,
}

/// `normalizeAnswer`: case folded for the page's language, accents, punctuation and extra spaces gone.
fn norm(text: &str) -> String {
    let lowered = String::from(js_sys::JsString::from(text).to_locale_lower_case(Some(page_locale().code)));
    let apart: js_sys::JsString = js_sys::JsString::from(lowered.as_str()).normalize("NFKD");
    let marks = js_sys::RegExp::new(r"[\p{M}\p{P}]", "gu");
    let spaces = js_sys::RegExp::new(r"\s+", "gu");
    let bare = apart.replace_by_pattern(&marks, "");
    String::from(bare.replace_by_pattern(&spaces, " ").trim())
}

pub fn attach() {
    let Some(root) = document().query_selector("[data-practice]").ok().flatten() else { return };
    let Some(data) = find::<Element>(&root, "[data-deck]").and_then(|s| s.text_content()) else { return };
    let Ok(deck) = serde_json::from_str::<Deck>(&data) else { return };
    let Some(stage) = find::<Element>(&root, "[data-stage]") else { return };
    let setup = RefCell::new(Setup::first(&deck.cards));
    let page = Rc::new(Page { root, stage, deck, setup, state: RefCell::default() });
    set_up(&page);
    wire(&page);
}

/// The setup, as it was left.
fn set_up(page: &Page) {
    page.stage.set_inner_html(&practice::setup_html(&page.deck.cards, &page.setup.borrow(), &norm));
}

fn random_seed() -> u32 {
    (js_sys::Math::random() * f64::from(u32::MAX)) as u32 >> 1
}

fn begin(page: &Rc<Page>, options: Options, seed: u32) {
    // The "[…]" a cloze prompt shows is translated here; the builder only places it.
    let blank = use_t("flashcard-types").s("mask", "[…]");
    let questions = practice::build(&page.deck.cards, &options, seed, blank, &norm);
    if questions.is_empty() {
        toast::error(page.root.get_attribute("data-build-failed").unwrap_or_default());
        return;
    }
    let answers = questions.iter().map(|_| None).collect();
    page.state.borrow_mut().run = Some(Run {
        options,
        seed,
        questions,
        answers,
        at: 0,
        draft: None,
        checked: false,
        started: js_sys::Date::now(),
    });
    question(page);
}

// ─── One question ───────────────────────────────────────────────────────

fn prompt_text(prompt: &Prompt) -> String {
    if prompt.occlusion.is_some() && prompt.text.trim().is_empty() {
        return use_t("occlusion-cards").s("default-prompt", "Name the covered part").to_owned();
    }
    prompt.text.clone()
}

fn media(prompt: &Prompt) -> String {
    let mut html = match (&prompt.occlusion, &prompt.image) {
        (Some(hidden), Some(image)) => review::masked(hidden, image),
        _ => review::picture(prompt.image.as_ref()),
    };
    if let Some((sound, back)) = &prompt.sound {
        html += &review::sound(Some(sound), *back);
    }
    html
}

/// Right or wrong, in words and an icon, never colour alone.
fn verdict(right: bool, text: &str) -> String {
    let (class, icon) = if right { ("pt-right", Icon::Check) } else { ("pt-wrong", Icon::X) };
    [r#"<p class="pt-verdict "#, class, r#"">"#, &markup(icon, "h-5 w-5"), "<span>", &esc(text), "</span></p>"].concat()
}

fn can_check(draft: Option<&Response>) -> bool {
    match draft {
        None => false,
        Some(Response::Written { text, .. }) => !text.trim().is_empty(),
        Some(Response::Matching(pairs)) => !pairs.is_empty(),
        Some(_) => true,
    }
}

fn choice_row(name: &str, value: &str, label: &str, on: bool, locked: bool, after: &str) -> String {
    [
        r#"<label class="pt-option"><input type="radio" name=""#,
        name,
        r#"" value=""#,
        value,
        "\"",
        if on { " checked" } else { "" },
        if locked { " disabled" } else { "" },
        r#"><span dir="auto">"#,
        &esc(label),
        "</span>",
        after,
        "</label>",
    ]
    .concat()
}

fn pair_number(terms: &[(String, String)], pairs: &HashMap<String, String>, term: &str) -> usize {
    terms.iter().filter(|t| pairs.contains_key(&t.0)).position(|t| t.0 == term).map_or(0, |i| i + 1)
}

fn matching(
    terms: &[(String, String)],
    definitions: &[(String, String)],
    pairs: &HashMap<String, String>,
    selected: Option<&str>,
    locked: bool,
) -> String {
    let t = use_t("study-tests");
    let text_of = |card: &str| definitions.iter().find(|d| d.0 == card).map(|d| d.1.as_str());
    let right = |term: &str| {
        let chosen = pairs.get(term).and_then(|d| text_of(d)).map(norm);
        chosen.is_some() && chosen == text_of(term).map(norm)
    };
    let column = |label: &str, items: &[(String, String)], is_term: bool| {
        let mut html = [r#"<div role="group" aria-label=""#, &esc(label), r#"" data-column>"#].concat();
        for (i, (card, text)) in items.iter().enumerate() {
            let term = if is_term {
                pairs.contains_key(card).then(|| card.clone())
            } else {
                pairs.iter().find(|(_, d)| *d == card).map(|(t, _)| t.clone())
            };
            let number = term.as_deref().map(|term| {
                let n = pair_number(terms, pairs, term);
                let line = t.with("pair-number", "Pair {{number}}", &[("number", &n)]);
                ["<small>", &esc(&line), "</small>"].concat()
            });
            let marked = if locked && is_term {
                if right(card) {
                    verdict(true, t.s("pair-right", "Right"))
                } else {
                    verdict(false, t.s("pair-wrong", "Wrong"))
                }
            } else {
                String::new()
            };
            html += &[
                r#"<button type="button" class="pt-pair" dir="auto" tabindex=""#,
                if i == 0 { "0" } else { "-1" },
                r#"" aria-pressed=""#,
                if is_term && selected == Some(card) { "true" } else { "false" },
                "\"",
                if locked { r#" aria-disabled="true""# } else { "" },
                if term.is_some() { " data-paired" } else { "" },
                if is_term { r#" data-term=""# } else { r#" data-definition=""# },
                &esc(card),
                r#""><span>"#,
                &esc(text),
                "</span>",
                &number.unwrap_or_default(),
                &marked,
                "</button>",
            ]
            .concat();
        }
        html + "</div>"
    };
    let mut html = [
        r#"<p class="pt-ask">"#,
        &esc(t.s("matching-instructions", "Match each term with its definition. Select a term, then a definition.")),
        r#"</p><div class="pt-columns">"#,
        &column(t.s("terms", "Terms"), terms, true),
        &column(t.s("definitions", "Definitions"), definitions, false),
        "</div>",
    ]
    .concat();
    if locked {
        for (card, text) in terms.iter().filter(|t| !right(&t.0)) {
            let line = t.with(
                "pair-correction",
                "{{term}} goes with {{definition}}",
                &[("term", text), ("definition", &text_of(card).unwrap_or_default())],
            );
            html += &[r#"<p dir="auto">"#, &esc(&line), "</p>"].concat();
        }
    }
    html
}

fn question_html(run: &Run, selected: Option<&str>) -> String {
    let t = use_t("study-tests");
    let Some(question) = run.questions.get(run.at) else { return String::new() };
    let locked = run.checked;
    let draft = run.draft.as_ref();
    let legend = |prompt: &Prompt| {
        [r#"<legend class="pt-prompt" dir="auto">"#, &esc(&prompt_text(prompt)), "</legend>", &media(prompt)].concat()
    };
    let inside = match question {
        Question::Choice { prompt, options, answer } => {
            let chosen = match draft {
                Some(Response::Choice(i)) => Some(*i),
                _ => None,
            };
            let mut html = ["<fieldset>", &legend(prompt)].concat();
            for (i, option) in options.iter().enumerate() {
                let after = if locked && i == *answer {
                    verdict(true, t.s("correct-answer", "Correct answer"))
                } else if locked && chosen == Some(i) {
                    verdict(false, t.s("your-answer", "Your answer"))
                } else {
                    String::new()
                };
                html += &choice_row("choice", &i.to_string(), option, chosen == Some(i), locked, &after);
            }
            html + "</fieldset>"
        }
        Question::Written { prompt, answer } => {
            let (text, accepted) = match draft {
                Some(Response::Written { text, accepted }) => (text.as_str(), *accepted),
                _ => ("", false),
            };
            let mut html = [
                "<fieldset>",
                &legend(prompt),
                r#"<label for="pt-written">"#,
                &esc(t.s("written-label", "Your answer")),
                r#"</label><input id="pt-written" name="written" dir="auto" autocomplete="off" autocapitalize="off" spellcheck="false" maxlength="500" value=""#,
                &esc(text),
                "\"",
                if locked { " readonly" } else { "" },
                ">",
            ]
            .concat();
            if locked {
                let said = |key, english| t.with(key, english, &[("answer", answer)]).into_owned();
                match practice::grade(answer, text, &norm) {
                    Grade::Correct => html += &verdict(true, t.s("written-correct", "Correct")),
                    Grade::Almost if accepted => {
                        html +=
                            &verdict(true, &said("written-accepted", "Counted as correct. The card says: {{answer}}"))
                    }
                    Grade::Almost => {
                        html += &verdict(false, &said("written-almost", "Almost. The card says: {{answer}}"));
                        html += &[
                            r#"<button type="button" class="pt-quiet" data-act="accept">"#,
                            &esc(t.s("written-accept", "Count as correct")),
                            "</button>",
                        ]
                        .concat();
                    }
                    Grade::Wrong => {
                        html += &verdict(false, &said("written-wrong", "Not quite. The card says: {{answer}}"))
                    }
                }
            }
            html + "</fieldset>"
        }
        Question::TrueFalse { prompt, shown, answer, is_true } => {
            let said = match draft {
                Some(Response::TrueFalse(v)) => Some(*v),
                _ => None,
            };
            let mut html = [
                r#"<fieldset><legend class="pt-ask">"#,
                &esc(t.s("true-false-legend", "Is this answer right for this card?")),
                "</legend>",
                &media(prompt),
                r#"<p class="pt-prompt" dir="auto">"#,
                &esc(&prompt_text(prompt)),
                r#"</p><p class="pt-shown" dir="auto">"#,
                &esc(shown),
                r#"</p><div class="pt-two">"#,
                &choice_row("truth", "true", t.s("true", "True"), said == Some(true), locked, ""),
                &choice_row("truth", "false", t.s("false", "False"), said == Some(false), locked, ""),
                "</div>",
            ]
            .concat();
            if locked {
                let line = if *is_true {
                    t.s("tf-was-true", "That answer is right.").to_owned()
                } else {
                    t.with("tf-was-false", "That answer is wrong. The right one is: {{answer}}", &[("answer", answer)])
                        .into_owned()
                };
                html += &verdict(said == Some(*is_true), &line);
            }
            html + "</fieldset>"
        }
        Question::Matching { terms, definitions } => {
            let none = HashMap::new();
            let pairs = match draft {
                Some(Response::Matching(pairs)) => pairs,
                _ => &none,
            };
            matching(terms, definitions, pairs, selected, locked)
        }
    };
    let progress = t.with(
        "progress",
        "Question {{current}} of {{total}}",
        &[("current", &(run.at + 1)), ("total", &run.questions.len())],
    );
    let go = if !run.checked {
        t.s("check", "Check")
    } else if run.at + 1 >= run.questions.len() {
        t.s("finish", "See results")
    } else {
        t.s("next", "Next")
    };
    [
        r#"<form class="pt-question" data-form="question"><p class="pt-progress" tabindex="-1">"#,
        &esc(&progress),
        r#"</p><div class="pt-bar" aria-hidden="true"><span style="transform:scaleX("#,
        &(run.at as f64 / run.questions.len() as f64).to_string(),
        r#")"></span></div><div class="pt-card">"#,
        &inside,
        r#"</div><div class="pt-row"><button type="submit" class="pt-go""#,
        if run.checked || can_check(draft) { "" } else { " disabled" },
        ">",
        &esc(go),
        r#"</button><button type="button" class="pt-quiet" data-act="end">"#,
        &esc(t.s("end-test", "End test")),
        "</button></div></form>",
    ]
    .concat()
}

fn draw_question(page: &Page) {
    let s = page.state.borrow();
    let Some(run) = &s.run else { return };
    page.stage.set_inner_html(&question_html(run, s.selected.as_deref()));
}

/// A new question: its progress line takes focus, so that it is read.
fn question(page: &Rc<Page>) {
    hush(page);
    page.state.borrow_mut().selected = None;
    draw_question(page);
    say(page, "");
    if let Some(line) = find::<Element>(&page.stage, ".pt-progress") {
        dom::focus(&line);
    }
}

fn say(page: &Page, text: &str) {
    if let Some(line) = find::<Element>(&page.root, "[data-said]") {
        line.set_text_content(Some(text));
    }
}

fn go(page: &Page) {
    if let Some(button) = find::<Element>(&page.stage, ".pt-go") {
        dom::focus(&button);
    }
}

fn check(page: &Rc<Page>) {
    let said = {
        let mut s = page.state.borrow_mut();
        let Some(run) = &mut s.run else { return };
        if !can_check(run.draft.as_ref()) {
            return;
        }
        let at = run.at;
        run.answers[at] = run.draft.clone();
        run.checked = true;
        let t = use_t("study-tests");
        match (&run.questions[at], &run.draft) {
            (Question::Written { answer, .. }, Some(Response::Written { text, .. })) => {
                match practice::grade(answer, text, &norm) {
                    Grade::Correct => t.s("written-correct", "Correct"),
                    Grade::Almost => t.s("written-almost-live", "Almost"),
                    Grade::Wrong => t.s("written-wrong-live", "Not quite"),
                }
            }
            (Question::Matching { .. }, _) => t.s("checked", "Answer checked"),
            (question, Some(response)) => {
                if practice::score(question, response, &norm).points == 1 {
                    t.s("written-correct", "Correct")
                } else {
                    t.s("written-wrong-live", "Not quite")
                }
            }
            _ => "",
        }
    };
    draw_question(page);
    say(page, said);
    go(page);
}

fn advance(page: &Rc<Page>) {
    let last = {
        let mut s = page.state.borrow_mut();
        let Some(run) = &mut s.run else { return };
        if run.at + 1 >= run.questions.len() {
            true
        } else {
            run.at += 1;
            run.draft = None;
            run.checked = false;
            false
        }
    };
    if last { finish(page) } else { question(page) }
}

fn accept(page: &Rc<Page>) {
    {
        let mut s = page.state.borrow_mut();
        let Some(run) = &mut s.run else { return };
        let Some(Response::Written { accepted, .. }) = &mut run.draft else { return };
        *accepted = true;
        let at = run.at;
        run.answers[at] = run.draft.clone();
    }
    draw_question(page);
    go(page);
}

// ─── The results ────────────────────────────────────────────────────────

struct Total {
    correct: usize,
    total: usize,
    answered: usize,
    missed: Vec<String>,
}

fn total(run: &Run) -> Total {
    let mut out = Total { correct: 0, total: 0, answered: 0, missed: Vec::new() };
    for (question, response) in run.questions.iter().zip(&run.answers) {
        let Some(response) = response else { continue };
        let scored = practice::score(question, response, &norm);
        out.correct += scored.points;
        out.total += scored.max;
        out.answered += 1;
        for card in scored.missed {
            if !out.missed.contains(&card) {
                out.missed.push(card);
            }
        }
    }
    out
}

fn answer_block(prompt: &str, given: &str, expected: Option<&str>, note: &str) -> String {
    let t = use_t("study-tests");
    let said = t.with("you-answered", "You answered: {{answer}}", &[("answer", &given)]);
    let mut html =
        [r#"<div class="pt-answer" dir="auto"><p>"#, &esc(prompt), r#"</p><p class="pt-given">"#, &esc(&said), "</p>"]
            .concat();
    if let Some(expected) = expected {
        let line = t.with("correct-was", "Correct answer: {{answer}}", &[("answer", &expected)]);
        html += &["<p>", &esc(&line), "</p>"].concat();
    }
    if !note.is_empty() {
        html += &[r#"<p class="pt-given">"#, &esc(note), "</p>"].concat();
    }
    html + "</div>"
}

fn row(question: &Question, response: &Response) -> String {
    let t = use_t("study-tests");
    let scored = practice::score(question, response, &norm);
    let right = scored.points == scored.max;
    let heading = if right {
        t.s("row-correct", "Correct").to_owned()
    } else if question.kind() == Kind::Matching {
        t.count("row-pairs", "{{points}} of {{max}} pair", "{{points}} of {{max}} pairs", scored.max)
            .replace("{{points}}", &scored.points.to_string())
            .replace("{{max}}", &scored.max.to_string())
    } else {
        t.s("row-wrong", "Wrong").to_owned()
    };
    let yes_no = |v: bool| if v { t.s("answer-true", "True") } else { t.s("answer-false", "False") };
    let body = match (question, response) {
        (Question::Choice { prompt, options, answer }, Response::Choice(chosen)) => answer_block(
            &prompt_text(prompt),
            options.get(*chosen).map_or("", String::as_str),
            (!right).then(|| options.get(*answer).map_or("", String::as_str)),
            "",
        ),
        (Question::Written { prompt, answer }, Response::Written { text, .. }) => {
            let note = if right && practice::grade(answer, text, &norm) == Grade::Almost {
                t.with("row-accepted", "Counted as correct. The card says: {{answer}}", &[("answer", answer)])
                    .into_owned()
            } else {
                String::new()
            };
            answer_block(&prompt_text(prompt), text, (!right).then_some(answer.as_str()), &note)
        }
        (Question::TrueFalse { prompt, shown, is_true, .. }, Response::TrueFalse(said)) => answer_block(
            &[&prompt_text(prompt), " · ", shown].concat(),
            yes_no(*said),
            (!right).then(|| yes_no(*is_true)),
            "",
        ),
        (Question::Matching { terms, definitions }, Response::Matching(pairs)) => {
            let text = |card: &str| definitions.iter().find(|d| d.0 == card).map(|d| d.1.as_str());
            terms
                .iter()
                .map(|(card, term)| {
                    let given = pairs.get(card).and_then(|d| text(d)).unwrap_or(t.s("unmatched", "Not matched"));
                    let own = scored.missed.contains(card).then(|| text(card).unwrap_or(""));
                    answer_block(term, given, own, "")
                })
                .collect()
        }
        _ => String::new(),
    };
    let (class, icon) = if right { ("pt-right", Icon::Check) } else { ("pt-wrong", Icon::X) };
    [r#"<li><h3 class=""#, class, r#"">"#, &markup(icon, "h-5 w-5"), &esc(&heading), "</h3>", &body, "</li>"].concat()
}

fn percent(fraction: f64) -> String {
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"style".into(), &"percent".into());
    let _ = js_sys::Reflect::set(&options, &"maximumFractionDigits".into(), &0.into());
    let locales = js_sys::Array::of1(&page_locale().code.into());
    let format = js_sys::Intl::NumberFormat::new(&locales, &options);
    format
        .format()
        .call1(&wasm_bindgen::JsValue::NULL, &fraction.into())
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}

fn save_line(saved: Saved) -> String {
    let t = use_t("study-tests");
    let text = match saved {
        Saved::Nothing => return String::new(),
        Saved::Saving => t.s("save-saving", "Saving result"),
        Saved::Done => t.s("save-saved", "Result saved to your deck page"),
        Saved::Failed => t.s("save-failed", "Could not save this result"),
        Saved::SignedOut => t.s("save-signed-out", "Sign in to save results. This result is not saved."),
    };
    let link = if saved == Saved::SignedOut {
        [
            r#" <a class="underline" href=""#,
            &esc(&with_locale(page_locale().code, "/login")),
            r#"">"#,
            &esc(t.s("sign-in", "Sign in")),
            "</a>",
        ]
        .concat()
    } else {
        String::new()
    };
    [esc(text), link].concat()
}

fn finish(page: &Rc<Page>) {
    hush(page);
    let t = use_t("study-tests");
    let (html, saved, body) = {
        let s = page.state.borrow();
        let Some(run) = &s.run else { return };
        let score = total(run);
        let ms = js_sys::Date::now() - run.started;
        let saved = if score.answered == 0 {
            Saved::Nothing
        } else if page.deck.signed_in {
            Saved::Saving
        } else {
            Saved::SignedOut
        };
        let fraction = if score.total == 0 { 0.0 } else { score.correct as f64 / score.total as f64 };
        let heading = if score.answered == 0 {
            t.s("no-answers", "No questions answered").to_owned()
        } else {
            t.with(
                "score",
                "{{correct}} of {{total}} · {{percent}}",
                &[("correct", &score.correct), ("total", &score.total), ("percent", &percent(fraction))],
            )
            .into_owned()
        };
        let mut time = t.with("time-taken", "Time {{time}}", &[("time", &practice::duration(ms))]).into_owned();
        if score.answered < run.questions.len() {
            let early = t
                .count(
                    "ended-early",
                    "Ended after {{answered}} of {{total}} question",
                    "Ended after {{answered}} of {{total}} questions",
                    run.questions.len(),
                )
                .replace("{{answered}}", &score.answered.to_string())
                .replace("{{total}}", &run.questions.len().to_string());
            time += &[" · ", &early].concat();
        }
        let rows: String =
            run.questions.iter().zip(&run.answers).filter_map(|(q, a)| a.as_ref().map(|a| row(q, a))).collect();
        let big = if score.answered == 0 {
            String::new()
        } else {
            [r#"<p class="pt-total" aria-hidden="true">"#, &esc(&percent(fraction)), "</p>"].concat()
        };
        let button = |act: &str, label: &str, class: &str, off: bool| {
            [
                r#"<button type="button" class=""#,
                class,
                r#"" data-act=""#,
                act,
                "\"",
                if off { " disabled" } else { "" },
                ">",
                &esc(label),
                "</button>",
            ]
            .concat()
        };
        let html = [
            r#"<section class="pt-results" aria-labelledby="pt-score">"#,
            &big,
            r#"<h2 id="pt-score" tabindex="-1">"#,
            &esc(&heading),
            "</h2><p>",
            &esc(&time),
            r#"</p><p role="status" data-saved>"#,
            &save_line(saved),
            r#"</p><div class="pt-row">"#,
            &button("retake", t.s("retake", "Retake this test"), "pt-go", false),
            &button("new", t.s("new-test", "New test"), "pt-other", false),
            &button("missed", t.s("test-missed", "Test me on the missed cards"), "pt-other", score.missed.is_empty()),
            r#"<a class="pt-quiet" href=""#,
            &esc(&with_locale(page_locale().code, &["/study/", &page.deck.deck.id].concat())),
            r#"">"#,
            &esc(t.s("back-to-deck", "Back to deck")),
            r#"</a></div><ol class="pt-rows" aria-label=""#,
            &esc(t.s("review-label", "Your answers")),
            r#"">"#,
            &rows,
            "</ol></section>",
        ]
        .concat();
        let kinds: Vec<&str> = KINDS
            .iter()
            .filter(|k| run.questions.iter().zip(&run.answers).any(|(q, a)| a.is_some() && q.kind() == **k))
            .map(|k| k.name())
            .collect();
        let body = json!({
            "total": score.total,
            "correct": score.correct,
            "kinds": kinds,
            "durationMs": ms.round(),
            "missedCardIds": score.missed,
            "seed": run.seed,
        });
        (html, saved, body)
    };
    page.stage.set_inner_html(&html);
    if let Some(heading) = find::<Element>(&page.stage, "#pt-score") {
        dom::focus(&heading);
    }
    if saved == Saved::Saving {
        let held = page.clone();
        let path = ["/api/study/decks/", &page.deck.deck.id, "/tests"].concat();
        spawn_local(async move {
            let done = api::send::<Value>("POST", &path, &body).await.is_ok();
            if let Some(line) = find::<Element>(&held.stage, "[data-saved]") {
                line.set_inner_html(&save_line(if done { Saved::Done } else { Saved::Failed }));
            }
        });
    }
}

// ─── Presses ────────────────────────────────────────────────────────────

fn hush(page: &Page) {
    if let Some(sound) = page.state.borrow_mut().sound.take() {
        sound.pause().ok();
    }
    for button in all::<Element>(&page.stage, "[data-act=sound][aria-pressed=true]") {
        set_attr(&button, "aria-pressed", None);
        set_attr(&button, "aria-label", button.get_attribute("data-play").as_deref());
    }
}

fn play(page: &Rc<Page>, button: &Element) {
    let playing = button.get_attribute("aria-pressed").is_some();
    hush(page);
    if playing {
        return;
    }
    let Some(url) = button.get_attribute("data-url") else { return };
    let Ok(audio) = HtmlAudioElement::new_with_src(&url) else { return };
    let held = page.clone();
    listen(&audio, "ended", false, move |_| hush(&held));
    set_attr(button, "aria-pressed", Some("true"));
    set_attr(button, "aria-label", button.get_attribute("data-stop").as_deref());
    let started = audio.play();
    page.state.borrow_mut().sound = Some(audio);
    let held = page.clone();
    spawn_local(async move {
        let refused = match started {
            Ok(promise) => wasm_bindgen_futures::JsFuture::from(promise).await.is_err(),
            Err(_) => true,
        };
        if refused {
            hush(&held);
            toast::error(use_t("card-sound").s("play-failed", "The sound could not be played."));
        }
    });
}

/// A term or a definition was taken.
fn pair(page: &Rc<Page>, button: &Element) {
    let t = use_t("study-tests");
    let said = {
        let mut s = page.state.borrow_mut();
        let selected = s.selected.clone();
        let Some(run) = &mut s.run else { return };
        if run.checked {
            return;
        }
        let Some(Question::Matching { terms, definitions }) = run.questions.get(run.at) else { return };
        let mut pairs = match &run.draft {
            Some(Response::Matching(pairs)) => pairs.clone(),
            _ => HashMap::new(),
        };
        let term_text = |card: &str| terms.iter().find(|t| t.0 == card).map_or("", |t| t.1.as_str());
        let removed = |term: &str| {
            t.with("unpaired", "Removed the pair for {{term}}", &[("term", &term_text(term))]).into_owned()
        };
        let mut choose = selected.clone();
        let said = if let Some(term) = button.get_attribute("data-term") {
            if pairs.remove(&term).is_some() {
                choose = None;
                removed(&term)
            } else if selected.as_deref() == Some(&term) {
                choose = None;
                String::new()
            } else {
                let line = t.with(
                    "term-selected",
                    "Selected {{term}}. Choose its definition.",
                    &[("term", &term_text(&term))],
                );
                choose = Some(term);
                line.into_owned()
            }
        } else {
            let card = button.get_attribute("data-definition").unwrap_or_default();
            if let Some(owner) = pairs.iter().find(|(_, d)| **d == card).map(|(t, _)| t.clone()) {
                pairs.remove(&owner);
                removed(&owner)
            } else if let Some(term) = selected {
                let definition = definitions.iter().find(|d| d.0 == card).map_or("", |d| d.1.as_str());
                let line = t.with(
                    "paired",
                    "Paired {{term}} with {{definition}}",
                    &[("term", &term_text(&term)), ("definition", &definition)],
                );
                let line = line.into_owned();
                pairs.insert(term, card);
                choose = None;
                line
            } else {
                t.s("select-term-first", "Select a term first.").to_owned()
            }
        };
        run.draft = Some(Response::Matching(pairs));
        s.selected = choose;
        said
    };
    // Drawn again, and focus back on what was pressed.
    let held =
        ["data-term", "data-definition"].iter().find_map(|name| button.get_attribute(name).map(|card| (*name, card)));
    draw_question(page);
    say(page, &said);
    if let Some((name, card)) = held
        && let Some(again) = all::<Element>(&page.stage, ".pt-pair")
            .into_iter()
            .find(|b| b.get_attribute(name).as_deref() == Some(&card))
    {
        focus_in(&again);
    }
}

/// One stop of each column is in the tab order: the one in use.
fn focus_in(item: &Element) {
    if let Some(column) = item.closest("[data-column]").ok().flatten() {
        for other in all::<Element>(&column, ".pt-pair") {
            set_attr(&other, "tabindex", Some(if &other == item { "0" } else { "-1" }));
        }
    }
    dom::focus(item);
}

/// What the form says now, taken in without drawing again.
fn read(page: &Page, input: &HtmlInputElement) {
    let name = input.name();
    match name.as_str() {
        "count" => page.setup.borrow_mut().count = input.value(),
        "kind" => {
            let mut setup = page.setup.borrow_mut();
            if let Some(kind) = KINDS.iter().find(|k| k.name() == input.value()) {
                setup.kinds.retain(|k| k != kind);
                if input.checked() {
                    setup.kinds.push(*kind);
                }
            }
        }
        "direction" => {
            page.setup.borrow_mut().direction = match input.value().as_str() {
                "back" => Direction::Back,
                "front" => Direction::Front,
                _ => Direction::Mixed,
            }
        }
        _ => {
            let response = match name.as_str() {
                "choice" => input.value().parse().ok().map(Response::Choice),
                "truth" => Some(Response::TrueFalse(input.value() == "true")),
                "written" => Some(Response::Written { text: input.value(), accepted: false }),
                _ => None,
            };
            let mut s = page.state.borrow_mut();
            let Some(run) = &mut s.run else { return };
            if run.checked {
                return;
            }
            run.draft = response;
            let ready = can_check(run.draft.as_ref());
            drop(s);
            if let Some(go) = find::<Element>(&page.stage, ".pt-go") {
                set_attr(&go, "disabled", (!ready).then_some(""));
            }
        }
    }
}

fn press(page: &Rc<Page>, button: &Element) {
    match button.get_attribute("data-act").as_deref() {
        Some("end") => finish(page),
        Some("accept") => accept(page),
        Some("sound") => play(page, button),
        Some("zoom") => super::review::zoom(button),
        Some("new") => {
            page.state.borrow_mut().run = None;
            set_up(page);
        }
        Some(again @ ("retake" | "missed")) => {
            let next = {
                let s = page.state.borrow();
                let Some(run) = &s.run else { return };
                if again == "retake" {
                    (run.options.clone(), run.seed)
                } else {
                    let missed = total(run).missed;
                    let options =
                        Options { count: missed.len().min(MAX_QUESTIONS), only: Some(missed), ..run.options.clone() };
                    (options, random_seed())
                }
            };
            begin(page, next.0, next.1);
        }
        _ => {}
    }
}

fn wire(page: &Rc<Page>) {
    let held = page.clone();
    listen(&page.root, "click", false, move |event: Event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Some(button) = target.closest(".pt-pair").ok().flatten() {
            pair(&held, &button);
        } else if let Some(button) = target.closest("[data-act]").ok().flatten() {
            press(&held, &button);
        }
    });
    let held = page.clone();
    listen(&page.root, "input", false, move |event| {
        let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        read(&held, &input);
        // The setup says at once what can be asked and whether it can start; a number is not drawn over while typed.
        if input.name() == "count" {
            let setup = held.setup.borrow();
            let ready = setup.number(&held.deck.cards).is_some() && !setup.chosen(&held.deck.cards, &norm).is_empty();
            set_attr(
                &input,
                "aria-invalid",
                Some(if setup.number(&held.deck.cards).is_some() { "false" } else { "true" }),
            );
            if let Some(go) = find::<Element>(&held.stage, ".pt-go") {
                set_attr(&go, "disabled", (!ready).then_some(""));
            }
        } else if matches!(input.name().as_str(), "kind" | "direction") {
            let (name, value) = (input.name(), input.value());
            set_up(&held);
            let selector = ["[name=", &name, "][value=", &value, "]"].concat();
            if let Some(again) = find::<Element>(&held.stage, &selector) {
                dom::focus(&again);
            }
        }
    });
    let held = page.clone();
    listen(&page.root, "submit", false, move |event| {
        event.prevent_default();
        let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if form.get_attribute("data-form").as_deref() == Some("setup") {
            let next = {
                let setup = held.setup.borrow();
                let kinds = setup.chosen(&held.deck.cards, &norm);
                let count = setup.number(&held.deck.cards).filter(|_| !kinds.is_empty());
                count.map(|count| Options { count, kinds, direction: setup.direction, only: None })
            };
            if let Some(options) = next {
                begin(&held, options, random_seed());
            }
        } else {
            let checked = held.state.borrow().run.as_ref().is_some_and(|r| r.checked);
            if checked { advance(&held) } else { check(&held) }
        }
    });
    listen(&page.root, "keydown", false, move |event| {
        let event: KeyboardEvent = event.unchecked_into();
        let Some(item) = event.target().and_then(|t| t.dyn_into::<HtmlElement>().ok()) else { return };
        if !item.class_list().contains("pt-pair") {
            return;
        }
        let Some(column) = item.closest("[data-column]").ok().flatten() else { return };
        let items = all::<Element>(&column, ".pt-pair");
        let at = items.iter().position(|i| i == item.unchecked_ref::<Element>()).unwrap_or(0);
        let last = items.len().saturating_sub(1);
        let to = match event.key().as_str() {
            "ArrowDown" | "ArrowRight" => (at + 1).min(last),
            "ArrowUp" | "ArrowLeft" => at.saturating_sub(1),
            "Home" => 0,
            "End" => last,
            _ => return,
        };
        event.prevent_default();
        if let Some(next) = items.get(to) {
            focus_in(next);
        }
    });
    let held = page.clone();
    listen(&window(), "pagehide", false, move |_| hush(&held));
}
