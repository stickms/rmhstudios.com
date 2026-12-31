//! The reviewer of /study/review without a browser (`ReviewAll`): a card's two sides as markup, drawn by the server for
//! the first and by the browser for every one after it, and the answers that have not reached the server yet.

use serde::{Deserialize, Serialize};

use super::html::esc;
use crate::i18n::{Locale, use_t, with_locale};
use crate::icons::{Icon, markup};
use crate::ui::button::{Size, Variant};

/// `LEARN_MORE_STEP` (`lib/study/pace.ts`).
pub const LEARN_MORE_STEP: usize = 10;
/// `LEECH_THRESHOLD` (`lib/study/queue.ts`).
pub const LEECH_THRESHOLD: usize = 8;

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub cards: Vec<Card>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub learn_more: Vec<Paced>,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Paced {
    pub deck_id: String,
    pub deck_title: String,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub front: String,
    pub back: String,
    pub kind: String,
    #[serde(default)]
    pub cloze_index: Option<u32>,
    #[serde(default)]
    pub source_id: Option<String>,
    pub deck_title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_image: Option<Picture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_image: Option<Picture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub front_sound: Option<Sound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_sound: Option<Sound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occlusion: Option<Occlusion>,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Picture {
    pub url: String,
    #[serde(default)]
    pub alt: Option<String>,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Sound {
    pub url: String,
    #[serde(default)]
    pub duration_ms: f64,
    #[serde(default)]
    pub transcript: String,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Occlusion {
    pub mode: String,
    pub masks: Vec<Mask>,
    pub target_id: u32,
    #[serde(default)]
    pub note: String,
}

#[derive(Deserialize, Serialize, Clone)]
pub struct Mask {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub label: Option<String>,
}

// ─── Cloze (`lib/study/card-types.ts`) ──────────────────────────────────

#[derive(Debug, PartialEq)]
pub enum Segment {
    Text(String),
    Deletion { index: u32, answer: String, hint: Option<String> },
}

/// `{{cN::` at the start of `text`: N and how long the opener is.
fn opener(text: &str) -> Option<(u32, usize)> {
    let digits = text.strip_prefix("{{c")?;
    let end = digits.find(|c: char| !c.is_ascii_digit())?;
    if end == 0 || !digits[end..].starts_with("::") {
        return None;
    }
    // Too long to be a number is an index too large all the same.
    Some((digits[..end].parse().unwrap_or(u32::MAX), 3 + end + 2))
}

/// Why a cloze text does not parse (`ClozeError` in `lib/study/card-types.ts`).
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum ClozeError {
    Unterminated,
    Nested,
    Empty,
    BadIndex,
    NoDeletions,
    TooMany,
}

/// The card's text in parts; none when it does not parse, and is then shown as written.
pub fn cloze(text: &str) -> Option<Vec<Segment>> {
    cloze_checked(text).ok()
}

pub fn cloze_checked(text: &str) -> Result<Vec<Segment>, ClozeError> {
    let mut segments = Vec::new();
    let mut plain = String::new();
    let mut indices = Vec::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some((index, length)) = opener(rest) {
            let body = &rest[length..];
            let close = body.find("}}").ok_or(ClozeError::Unterminated)?;
            let body = &body[..close];
            if (0..body.len()).any(|i| body.is_char_boundary(i) && opener(&body[i..]).is_some()) {
                return Err(ClozeError::Nested);
            }
            if !(1..=999).contains(&index) {
                return Err(ClozeError::BadIndex);
            }
            let (answer, hint) = body.split_once("::").unwrap_or((body, ""));
            let (answer, hint) = (answer.trim(), hint.trim());
            if answer.is_empty() {
                return Err(ClozeError::Empty);
            }
            if !plain.is_empty() {
                segments.push(Segment::Text(std::mem::take(&mut plain)));
            }
            segments.push(Segment::Deletion {
                index,
                answer: answer.to_owned(),
                hint: (!hint.is_empty()).then(|| hint.to_owned()),
            });
            if !indices.contains(&index) {
                indices.push(index);
            }
            rest = &rest[length + close + 2..];
            continue;
        }
        plain.push(c);
        rest = &rest[c.len_utf8()..];
    }
    if !plain.is_empty() {
        segments.push(Segment::Text(plain));
    }
    match indices.len() {
        0 => Err(ClozeError::NoDeletions),
        1..=20 => Ok(segments),
        _ => Err(ClozeError::TooMany),
    }
}

pub fn cloze_html(text: &str, active: u32, reveal: bool) -> String {
    let Some(segments) = cloze(text) else { return esc(text) };
    let t = use_t("flashcard-types");
    segments
        .iter()
        .map(|segment| match segment {
            Segment::Text(text) => esc(text),
            Segment::Deletion { index, answer, .. } if *index != active => esc(answer),
            Segment::Deletion { answer, .. } if reveal => ["<strong>", &esc(answer), "</strong>"].concat(),
            Segment::Deletion { hint, .. } => {
                let (label, shown) = match hint {
                    Some(hint) => (
                        t.with("blank-hint-label", "blank, hint: {{hint}}", &[("hint", hint)]).into_owned(),
                        ["[", hint, "]"].concat(),
                    ),
                    None => (t.s("blank-label", "blank").to_owned(), t.s("mask", "[…]").to_owned()),
                };
                [r#"<span class="rv-gap" role="img" aria-label=""#, &esc(&label), r#"">"#, &esc(&shown), "</span>"]
                    .concat()
            }
        })
        .collect()
}

/// The words a side says aloud (`spokenFor`): none for a picture to look at, or a side with nothing on it.
pub fn spoken(card: &Card, back: bool, blank: &str) -> Option<String> {
    if card.occlusion.is_some() || card.kind == "occlusion" {
        return None;
    }
    let text = match card.cloze_index {
        Some(active) if card.kind == "cloze" => match cloze(&card.front) {
            None => card.front.clone(),
            Some(segments) => segments
                .iter()
                .map(|segment| match segment {
                    Segment::Text(text) => text.as_str(),
                    Segment::Deletion { index, .. } if !back && *index == active => blank,
                    Segment::Deletion { answer, .. } => answer,
                })
                .collect(),
        },
        _ if back => card.back.clone(),
        _ => card.front.clone(),
    };
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// The language a side is spoken in (`languageFor`): the deck's for the side it was written on, or the page's.
pub fn language<'a>(card: &'a Card, back: bool, site: &'a str) -> &'a str {
    let reverse = card.kind == "reversible" && card.source_id.is_some() && card.cloze_index.is_none();
    let authored_back = if card.kind == "cloze" { false } else { back != reverse };
    let chosen = if authored_back { &card.back_lang } else { &card.front_lang };
    chosen.as_deref().filter(|tag| !tag.is_empty()).unwrap_or(site)
}

// ─── A card ─────────────────────────────────────────────────────────────

/// `M:SS` (`formatSoundLength`).
fn length(ms: f64) -> String {
    let total = (ms / 1000.0).round().max(0.0) as u64;
    format!("{}:{:02}", total / 60, total % 60)
}

/// A picture-relative number as a CSS percentage, without float noise.
fn percent(n: f64) -> String {
    let p = (n * 10_000.0).round() / 100.0;
    format!("{p}%")
}

/// How large a text is set: 1 for a word, 4 for a page of it.
fn size(text: &str) -> &'static str {
    let lines = text.matches('\n').count();
    match text.chars().count() {
        n if n <= 14 && lines == 0 => "1",
        n if n <= 48 && lines < 2 => "2",
        n if n <= 160 && lines < 5 => "3",
        _ => "4",
    }
}

fn words(class: &str, text: &str, sized: &str, inner: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    [r#"<p class=""#, class, r#"" dir="auto" data-size=""#, size(sized), r#"">"#, inner, "</p>"].concat()
}

pub fn picture(picture: Option<&Picture>) -> String {
    let Some(picture) = picture else { return String::new() };
    let alt = esc(picture.alt.as_deref().unwrap_or_default());
    [
        r#"<button type="button" class="rv-picture" data-act="zoom" aria-haspopup="dialog"><img src=""#,
        &esc(&picture.url),
        r#"" alt=""#,
        &alt,
        r#"" decoding="async"></button>"#,
    ]
    .concat()
}

pub fn sound(sound: Option<&Sound>, back: bool) -> String {
    let Some(sound) = sound else { return String::new() };
    let t = use_t("card-sound");
    let (play, stop, side) = if back {
        (t.s("play-back", "Play the back’s sound"), t.s("stop-back", "Stop the back’s sound"), "back")
    } else {
        (t.s("play-front", "Play the front’s sound"), t.s("stop-front", "Stop the front’s sound"), "front")
    };
    let transcript = t.with("transcript-description", "Transcript: {{text}}", &[("text", &sound.transcript)]);
    [
        r#"<div class="rv-sound"><button type="button" class="rv-play" data-act="sound" data-side=""#,
        side,
        r#"" data-url=""#,
        &esc(&sound.url),
        r#"" aria-label=""#,
        &esc(play),
        r#"" data-play=""#,
        &esc(play),
        r#"" data-stop=""#,
        &esc(stop),
        r#"" aria-describedby="rv-said-"#,
        side,
        r#"">"#,
        &markup(Icon::Play, "h-5 w-5 rv-off"),
        &markup(Icon::Square, "h-5 w-5 rv-on"),
        r#"<span dir="ltr">"#,
        &length(sound.duration_ms),
        r#"</span></button><span class="sr-only" dir="auto" id="rv-said-"#,
        side,
        r#"">"#,
        &esc(&transcript),
        r#"</span><p class="rv-transcript" dir="auto" data-card-sound-transcript="">"#,
        &esc(&sound.transcript),
        "</p></div>",
    ]
    .concat()
}

/// The front and the back of a card. The back is in the document from the start and shown by one attribute on the
/// page, so an answer comes in the frame of the press and its picture is already there.
pub fn face(card: &Card) -> String {
    let (front, back) = match (&card.occlusion, &card.front_image, card.cloze_index) {
        (Some(hidden), Some(image), _) => occlusion(card, hidden, image),
        (_, _, Some(active)) => {
            let said = cloze(&card.front).map_or_else(
                || card.front.clone(),
                |segments| {
                    segments
                        .iter()
                        .map(|s| match s {
                            Segment::Text(text) => text.as_str(),
                            Segment::Deletion { answer, .. } => answer,
                        })
                        .collect()
                },
            );
            (
                words("rv-words", &card.front, &said, &cloze_html(&card.front, active, false)),
                [
                    words("rv-words", &card.front, &said, &cloze_html(&card.front, active, true)),
                    picture(card.back_image.as_ref()),
                    sound(card.back_sound.as_ref(), true),
                ]
                .concat(),
            )
        }
        _ => (
            [
                picture(card.front_image.as_ref()),
                sound(card.front_sound.as_ref(), false),
                words("rv-words", &card.front, &card.front, &esc(&card.front)),
            ]
            .concat(),
            [
                picture(card.back_image.as_ref()),
                words("rv-words rv-answer", &card.back, &card.back, &esc(&card.back)),
                sound(card.back_sound.as_ref(), true),
            ]
            .concat(),
        ),
    };
    [
        r#"<p class="rv-deck" dir="auto">"#,
        &esc(&card.deck_title),
        r#"</p><div class="rv-front">"#,
        &front,
        r#"</div><div class="rv-back">"#,
        &back,
        "</div>",
    ]
    .concat()
}

/// A picture with its masks, the one asked for marked, and which part is covered for a screen reader.
pub fn masked(hidden: &Occlusion, image: &Picture) -> String {
    let t = use_t("occlusion-cards");
    let at = hidden.masks.iter().position(|m| m.id == hidden.target_id);
    let mut masks = String::new();
    for mask in &hidden.masks {
        let state = if mask.id == hidden.target_id {
            "target"
        } else if hidden.mode == "hide-all" {
            "covered"
        } else {
            continue;
        };
        masks += &[
            r#"<span aria-hidden="true" data-mask=""#,
            state,
            r#"" style="left:"#,
            &percent(mask.x),
            ";top:",
            &percent(mask.y),
            ";width:",
            &percent(mask.w),
            ";height:",
            &percent(mask.h),
            r#""></span>"#,
        ]
        .concat();
    }
    let place = t.with(
        "covered-part",
        "Covered part {{n}} of {{of}}",
        &[("n", &at.map_or(0, |i| i + 1)), ("of", &hidden.masks.len())],
    );
    [
        r#"<div class="rv-occlusion"><img src=""#,
        &esc(&image.url),
        r#"" alt=""#,
        &esc(image.alt.as_deref().unwrap_or_default()),
        r#"" decoding="async">"#,
        &masks,
        r#"</div><p class="sr-only">"#,
        &esc(&place),
        "</p>",
    ]
    .concat()
}

fn occlusion(card: &Card, hidden: &Occlusion, image: &Picture) -> (String, String) {
    let t = use_t("occlusion-cards");
    let prompt = match card.front.trim() {
        "" => t.s("default-prompt", "Name the covered part"),
        _ => &card.front,
    };
    let at = hidden.masks.iter().position(|m| m.id == hidden.target_id);
    let front = [words("rv-words", prompt, prompt, &esc(prompt)), masked(hidden, image)].concat();
    let mut back = String::new();
    if let Some(label) = at.and_then(|i| hidden.masks[i].label.as_deref()) {
        let said =
            [r#"<span class="sr-only">"#, &esc(t.s("answer-prefix", "Answer: ")), "</span>", &esc(label)].concat();
        back = words("rv-words", label, label, &said);
        back += &words("rv-words rv-answer", &hidden.note, &hidden.note, &esc(&hidden.note));
    }
    back += &sound(card.back_sound.as_ref(), true);
    (front, back)
}

// ─── Where no card is ───────────────────────────────────────────────────

fn button(act: &str, label: &str, main: bool) -> String {
    let variant = if main { Variant::Primary } else { Variant::Default };
    [
        r#"<button type="button" data-slot="button" data-act=""#,
        act,
        r#"" class=""#,
        variant.class(Size::Default),
        r#"">"#,
        &esc(label),
        "</button>",
    ]
    .concat()
}

fn link(label: &str, main: bool) -> String {
    let variant = if main { Variant::Primary } else { Variant::Default };
    [
        r#"<a data-slot="button" class=""#,
        variant.class(Size::Default),
        r#"" href=""#,
        &esc(&with_locale(Locale::current().code, "/study")),
        r#"">"#,
        &esc(label),
        "</a>",
    ]
    .concat()
}

/// A blank card with what there is to say on it.
pub fn blank(title: &str, inside: &str) -> String {
    ["<h2>", &esc(title), "</h2>", inside].concat()
}

/// Nothing is due.
pub fn empty() -> String {
    let t = use_t("study-queue");
    blank(t.s("empty-title", "Nothing due. Come back tomorrow."), &link(t.s("back-to-decks", "Back to decks"), true))
}

/// The end of a batch.
pub fn finished(reviewed: usize, set_aside: usize, learn_more: &[Paced], more: bool) -> String {
    let t = use_t("study-queue");
    let big = ["<p class=\"rv-total\" aria-hidden=\"true\">", &reviewed.to_string(), "</p>"].concat();
    let mut inside = [
        big.as_str(),
        "<p>",
        &esc(&t.count("finish-reviewed", "You reviewed {{count}} card.", "You reviewed {{count}} cards.", reviewed)),
        "</p>",
    ]
    .concat();
    if set_aside > 0 {
        let line =
            t.count("finish-set-aside", "{{count}} card was set aside.", "{{count}} cards were set aside.", set_aside);
        inside += &["<p class=\"rv-quiet\">", &esc(&line), "</p>"].concat();
    }
    if !learn_more.is_empty() {
        let p = use_t("study-pace");
        inside += &["<p>", &esc(p.s("learn-more-heading", "Today's new cards are used up.")), "</p><ul>"].concat();
        let label = p.count("learn-more", "Learn {{count}} more", "Learn {{count}} more", LEARN_MORE_STEP);
        for deck in learn_more {
            inside += &[
                r#"<li><span dir="auto">"#,
                &esc(&deck.deck_title),
                r#"</span><button type="button" data-slot="button" data-act="learn" data-deck=""#,
                &esc(&deck.deck_id),
                r#"" class=""#,
                Variant::Default.class(Size::Sm),
                r#"">"#,
                &esc(&label),
                "</button></li>",
            ]
            .concat();
        }
        inside += "</ul>";
    }
    let next = if more { button("more", t.s("keep-going", "Keep going"), true) } else { String::new() };
    inside +=
        &["<div class=\"rv-row\">", &next, &link(t.s("back-to-decks", "Back to decks"), !more), "</div>"].concat();
    blank(t.s("finish-title", "Session finished"), &inside)
}

/// The queue did not come.
pub fn failed() -> String {
    let t = use_t("study-queue");
    blank(t.s("error-title", "Could not load your cards"), &button("again", t.s("retry", "Try again"), true))
}

// ─── Answers on their way ───────────────────────────────────────────────

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Act {
    Grade(u8),
    Suspend(bool),
}

/// One thing a member did that the server has not said it has.
#[derive(Deserialize, Serialize, Clone, PartialEq, Debug)]
pub struct Item {
    pub user: String,
    pub card: String,
    pub act: Act,
    /// When it was done, in ms.
    pub at: f64,
    /// It waits here while it can still be taken back.
    #[serde(default)]
    pub held: bool,
    /// When it was last sent without an answer coming back: the server may have it. 0 is never.
    #[serde(default)]
    pub unsure: f64,
}

/// Releases everything that could still be taken back, but for one card's newest.
pub fn release(items: &mut [Item]) {
    for item in items {
        item.held = false;
    }
}

/// The next to send for `user`: the oldest, unless it can still be taken back.
pub fn next<'a>(items: &'a [Item], user: &str) -> Option<&'a Item> {
    items.iter().find(|i| i.user == user).filter(|i| !i.held)
}

/// Takes back the newest held thing of `user`.
pub fn take_back(items: &mut Vec<Item>, user: &str) -> Option<Item> {
    let at = items.iter().rposition(|i| i.user == user && i.held)?;
    Some(items.remove(at))
}

/// The cards whose answer is still here: a queue asked for now still holds them.
pub fn without_answered(cards: &mut Vec<Card>, items: &[Item], user: &str) {
    cards.retain(|card| {
        !items.iter().any(|i| i.user == user && i.card == card.id && !matches!(i.act, Act::Suspend(false)))
    });
}

/// Whether the history of a card holds the grade sent at `sent`: a review of that grade no older than a moment before
/// it. `reviews` are `(reviewedAt in ms, grade)`.
pub fn saved_already(reviews: &[(f64, u8)], grade: u8, done_at: f64) -> bool {
    reviews.iter().any(|(at, g)| *g == grade && *at >= done_at - 90_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Segment {
        Segment::Text(s.to_owned())
    }

    fn gap(index: u32, answer: &str, hint: Option<&str>) -> Segment {
        Segment::Deletion { index, answer: answer.to_owned(), hint: hint.map(str::to_owned) }
    }

    #[test]
    fn cloze_reads_as_the_site_does() {
        assert_eq!(cloze("a {{c1::b::h}} c"), Some(vec![text("a "), gap(1, "b", Some("h")), text(" c")]));
        assert_eq!(cloze("{{ {{c2:: é }}}}"), Some(vec![text("{{ "), gap(2, "é", None), text("}}")]));
        for bad in ["plain", "{{c1::a", "{{c1::{{c2::a}}}}", "{{c1::}}", "{{c0::a}}", "{{c1000::a}}"] {
            assert_eq!(cloze(bad), None, "{bad}");
        }
    }

    fn item(card: &str, act: Act, held: bool) -> Item {
        Item { user: "u".to_owned(), card: card.to_owned(), act, at: 0.0, held, unsure: 0.0 }
    }

    #[test]
    fn what_is_held_waits_and_can_be_taken_back() {
        let mut items = vec![item("a", Act::Grade(2), false), item("b", Act::Grade(0), true)];
        assert_eq!(next(&items, "u").map(|i| i.card.as_str()), Some("a"));
        assert_eq!(next(&items, "v"), None);
        assert_eq!(take_back(&mut items, "u").map(|i| i.card), Some("b".to_owned()));
        assert_eq!(take_back(&mut items, "u"), None);
        items.push(item("c", Act::Grade(1), true));
        items.remove(0);
        assert_eq!(next(&items, "u"), None);
        release(&mut items);
        assert!(next(&items, "u").is_some());
    }

    #[test]
    fn a_grade_the_server_has_is_not_sent_again() {
        assert!(saved_already(&[(1_000_000.0, 2)], 2, 1_010_000.0));
        assert!(!saved_already(&[(1_000_000.0, 1)], 2, 1_010_000.0));
        assert!(!saved_already(&[(1_000_000.0, 2)], 2, 1_200_000.0));
    }
}
