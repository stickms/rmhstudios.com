//! /study/:deckId (`DeckStudyColumn`) and its editor (`DeckEditor`). The deck is one pile, as thick as its cards, with
//! what is due set huge on its top leaf; its cards are leaves under it. `browser/deck.rs` does what is pressed and asks
//! `/api/rs/study-deck` for the parts again after a change.

use leptos::prelude::*;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::calc::deck::{self, Note};
use crate::calc::deck_form::{self, button};
use crate::calc::html::{apart, esc, isolated};
use crate::calc::review::{self, Batch};
use crate::calc::store::coins as figure;
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, markup};
use crate::link::localized;
use crate::ui::button::{DEFAULT, PRIMARY, Size, Variant};
use crate::ui::history::{switch_class, thumb_class};
use crate::viewer::Viewer;

/// `DECK_LANGUAGE_TAGS` (`lib/study/listen.ts`).
const LANGUAGES: [&str; 36] = [
    "ar", "zh-CN", "zh-TW", "cs", "da", "nl", "en-US", "en-GB", "fi", "fr-FR", "fr-CA", "de", "el", "he", "hi", "hu",
    "id", "it", "ja", "ko", "no", "fa", "pl", "pt-BR", "pt-PT", "ro", "ru", "es-ES", "es-MX", "sv", "th", "tr", "uk",
    "ur", "vi", "ca",
];

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Detail {
    deck: Deck,
    invitation: Option<Invitation>,
    updates: Option<Updates>,
    cards: Vec<Card>,
    review_count: i64,
    row_count: i64,
    due_count: i64,
    signed_in: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Deck {
    id: String,
    title: String,
    description: Option<String>,
    is_public: bool,
    removed_by_moderator: bool,
    is_owner: bool,
    role: Option<String>,
    card_count: i64,
    is_copy: bool,
    notify_updates: bool,
    accepts_suggestions: bool,
    front_lang: Option<String>,
    back_lang: Option<String>,
    folder_id: Option<String>,
    byline: Option<Byline>,
    rating: Option<Rating>,
    copy_count: i64,
}

#[derive(Deserialize)]
struct Byline {
    owner: Person,
    editors: usize,
}

#[derive(Deserialize)]
struct Person {
    name: Option<String>,
}

#[derive(Deserialize, Clone, Copy)]
struct Rating {
    count: usize,
    average: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Invitation {
    deck_id: String,
    title: String,
    owner: Person,
}

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct Updates {
    state: String,
    changed: usize,
    conflicts: usize,
    added: usize,
    removed: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    #[serde(flatten)]
    note: Note,
    #[serde(default)]
    suspended: Option<String>,
    #[serde(default)]
    front_sound: Option<Sound>,
    #[serde(default)]
    back_sound: Option<Sound>,
    #[serde(default)]
    suggest_target: Option<Value>,
    #[serde(default)]
    highlight_source: Option<Source>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sound {
    url: String,
    #[serde(default)]
    duration_ms: f64,
    #[serde(default)]
    transcript: String,
}

#[derive(Deserialize)]
struct Source {
    title: String,
    href: String,
}

/// What a deck page asks for besides the deck, by who reads it.
#[derive(Clone, Copy, PartialEq)]
enum Extra {
    Rating,
    Editors,
    Stats,
    Pace,
    Tests,
    Suggestions,
}

fn number(n: i64) -> String {
    figure(Locale::current().code, n)
}

fn member() -> Option<String> {
    use_context::<StoredValue<Viewer>>()?.with_value(|v| v.user.as_ref().map(|u| u.id.clone()))
}

fn id(address: &Address) -> &str {
    let id = address.param("deckId");
    if id.is_empty() { address.query("id").unwrap_or_default() } else { id }
}

fn editing(address: &Address) -> bool {
    address.path.ends_with("/edit") || address.query("edit").is_some()
}

fn reviewing(address: &Address) -> bool {
    !editing(address) && address.query("review").is_some()
}

fn api(address: &Address, tail: &str) -> String {
    ["/api/study/decks/", &segment(id(address)), tail].concat()
}

pub(super) fn asks(address: &Address) -> Vec<String> {
    vec![api(address, "")]
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    if reviewing(address) { vec![api(address, "/review")] } else { Vec::new() }
}

fn extras(address: &Address, detail: &Detail) -> Vec<(Extra, String)> {
    let deck = &detail.deck;
    let mut out = Vec::new();
    let mut ask = |extra, tail: &str| out.push((extra, api(address, tail)));
    if editing(address) {
        if deck.is_owner {
            ask(Extra::Suggestions, "/suggestions?scope=author");
        }
        return out;
    }
    if reviewing(address) {
        return out;
    }
    if detail.signed_in && deck.role.is_none() && deck.is_public && deck.rating.is_some() {
        ask(Extra::Rating, "/rating");
    }
    if (deck.is_owner && !deck.is_copy) || deck.role.as_deref() == Some("editor") {
        ask(Extra::Editors, "/editors");
    }
    let tz = address.query("tz").map(segment);
    if deck.is_owner {
        ask(Extra::Pace, &tz.as_ref().map_or_else(|| "/pace".to_owned(), |tz| ["/pace?tz=", tz].concat()));
    }
    // A member who is only invited to a private deck reads the invitation and nothing else of it.
    if detail.signed_in && (deck.role.is_some() || deck.is_public) {
        ask(Extra::Tests, "/tests");
        let zone = tz.map_or_else(String::new, |tz| ["&tz=", &tz].concat());
        out.push((Extra::Stats, ["/api/study/stats?deckId=", &segment(id(address)), &zone].concat()));
    }
    out
}

pub(super) fn then(address: &Address, answers: &Answers) -> Vec<String> {
    match answers.said::<Detail>(0) {
        Some(Said::Found(detail)) => extras(address, &detail).into_iter().map(|(_, path)| path).collect(),
        _ => Vec::new(),
    }
}

/// One of the extras. None when it was not asked for; Some(None) when it was and did not come.
fn extra<T: DeserializeOwned>(address: &Address, answers: &Answers, detail: &Detail, want: Extra) -> Option<Option<T>> {
    let asked = extras(address, detail);
    let at = asked.iter().position(|(extra, _)| *extra == want)?;
    let before = answers.0.len().checked_sub(asked.len())?;
    let answer = answers.0.get(before + at)?;
    Some((200..300).contains(&answer.status).then(|| serde_json::from_slice(&answer.body).ok()).flatten())
}

// ─── The head of the page ───────────────────────────────────────────────

fn tool(act: &str, icon: Icon, label: &str, more: &str) -> String {
    [
        r#"<button type="button" class="dk-tool" data-act=""#,
        act,
        r#"" aria-label=""#,
        &esc(label),
        r#"" title=""#,
        &esc(label),
        r#"""#,
        more,
        ">",
        &markup(icon, "h-5 w-5"),
        "</button>",
    ]
    .concat()
}

fn export_button() -> String {
    let t = use_t("study-editor");
    let words = [
        (" data-tsv=\"", t.s("export-tsv", "Tab-separated (Anki, Quizlet)")),
        (" data-csv=\"", t.s("export-csv", "CSV (spreadsheet)")),
        (" data-json=\"", t.s("export-json", "JSON")),
        (" data-menu=\"", t.s("export-format", "Export format")),
    ]
    .iter()
    .map(|(name, text)| [*name, esc(text).as_str(), "\""].concat())
    .collect::<String>();
    button(
        Variant::Default,
        Size::Default,
        "export",
        &[&markup(Icon::Download, "h-4 w-4"), " ", &esc(t.s("export", "Export"))].concat(),
        &[r#" aria-haspopup="menu" aria-expanded="false""#, &words].concat(),
    )
}

fn head(detail: &Detail) -> String {
    let deck = &detail.deck;
    let description = deck
        .description
        .as_deref()
        .filter(|d| !d.is_empty())
        .map(|d| [r#"<p class="dk-about" dir="auto">"#, &esc(d), "</p>"].concat())
        .unwrap_or_default();
    let byline = deck.byline.as_ref().map_or_else(String::new, |by| {
        let t = use_t("deck-coeditors");
        let editors = if by.editors > 0 {
            let line = t.count("byline-editors", "with {{count}} editor", "with {{count}} editors", by.editors);
            [" ", &esc(&line)].concat()
        } else {
            String::new()
        };
        let name = by.owner.name.as_deref().unwrap_or_default();
        [
            r#"<p class="dk-meta">"#,
            &esc(t.s("byline", "By")),
            r#" <bdi dir="auto">"#,
            &esc(name),
            "</bdi>",
            &editors,
            "</p>",
        ]
        .concat()
    });
    let length = deck.title.chars().count().clamp(6, 16);
    [
        r#"<h1 class="dk-title" dir="auto" style="--w:"#,
        &length.to_string(),
        r#"">"#,
        &esc(&deck.title),
        "</h1>",
        &description,
        &byline,
    ]
    .concat()
}

fn tools(detail: &Detail) -> String {
    let deck = &detail.deck;
    let role = deck.role.is_some();
    let t = use_t("feed");
    let mut out = String::new();
    if role {
        let label = esc(use_t("study-editor").s("edit-deck", "Edit deck"));
        out += &[
            r#"<a class="dk-tool" href=""#,
            &esc(&localized(&["/study/", &segment(&deck.id), "/edit"].concat())),
            r#"" aria-label=""#,
            &label,
            r#"" title=""#,
            &label,
            r#"">"#,
            &markup(Icon::Pencil, "h-5 w-5"),
            "</a>",
        ]
        .concat();
    }
    if deck.is_owner {
        let f = use_t("deck-folders");
        out += &button(
            Variant::Ghost,
            Size::Default,
            "move",
            &[
                &markup(Icon::FolderInput, "h-4 w-4"),
                r#" <span class="dk-word">"#,
                &esc(f.s("move-to-folder", "Move to folder")),
                "</span>",
            ]
            .concat(),
            &[
                r#" aria-haspopup="menu" aria-expanded="false" data-folder=""#,
                &esc(deck.folder_id.as_deref().unwrap_or_default()),
                r#"""#,
            ]
            .concat(),
        );
    }
    // Anyone may export a public deck; the owner and editors export from the editor.
    if !role && !detail.cards.is_empty() {
        out += &export_button();
    }
    if detail.signed_in && !role && deck.is_public {
        out += &tool("report", Icon::Flag, use_t("member-reports").s("report-deck", "Report this deck"), "");
    }
    if deck.is_owner {
        out += &tool("delete-deck", Icon::Trash2, t.s("delete-deck", "Delete deck"), "");
    }
    out
}

// ─── The pile ───────────────────────────────────────────────────────────

fn hero(detail: &Detail) -> String {
    let t = use_t("feed");
    let id = segment(&detail.deck.id);
    let cards = detail.cards.len();
    let due = detail.due_count.max(0);
    let count = t.count("card-count", "{{count}} card", "{{count}} cards", cards);
    let big = number(if due > 0 { due } else { cards as i64 });
    let review = if detail.signed_in {
        let words = if due > 0 {
            t.count("study-due-cards", "Study {{count}} due card", "Study {{count}} due card", due as usize)
                .into_owned()
        } else {
            t.s("review-deck", "Review deck").to_owned()
        };
        let inside = [&markup(Icon::GraduationCap, ""), " ", &esc(&words)].concat();
        if detail.review_count == 0 {
            [r#"<span class="dk-go" aria-disabled="true">"#, &inside, "</span>"].concat()
        } else {
            [
                r#"<a class="dk-go" href=""#,
                &esc(&localized(&["/study/", &id, "?review=1"].concat())),
                r#"">"#,
                &inside,
                "</a>",
            ]
            .concat()
        }
    } else {
        String::new()
    };
    let practice = if cards > 0 {
        [
            r#"<a class="dk-test" href=""#,
            &esc(&localized(&["/study/", &id, "/practice"].concat())),
            r#"">"#,
            &markup(Icon::ClipboardCheck, "h-5 w-5"),
            " ",
            &esc(use_t("study-tests").s("practice-test", "Practice test")),
            "</a>",
        ]
        .concat()
    } else {
        String::new()
    };
    let reviewable = use_t("flashcard-types").count(
        "review-count",
        "{{count}} to review",
        "{{count}} to review",
        detail.review_count.max(0) as usize,
    );
    [
        r#"<div class="dk-pile" style="--n:"#,
        &cards.min(260).to_string(),
        r#""><div class="dk-top"><b aria-hidden="true" style="--d:"#,
        &big.chars().count().to_string(),
        r#"">"#,
        &big,
        r#"</b><div class="dk-say"><p>"#,
        &esc(&count),
        "</p><p>",
        &esc(&reviewable),
        "</p></div>",
        &review,
        &practice,
        "</div></div>",
    ]
    .concat()
}

// ─── What has happened ──────────────────────────────────────────────────

fn invitation(invitation: &Invitation) -> String {
    let t = use_t("deck-coeditors");
    [
        r#"<div class="dk-note" data-invite=""#,
        &esc(&invitation.deck_id),
        r#""><p><bdi dir="auto">"#,
        &esc(invitation.owner.name.as_deref().unwrap_or_default()),
        "</bdi> ",
        &esc(t.s("invited-you", "invited you to edit")),
        r#" <bdi dir="auto">"#,
        &esc(&invitation.title),
        r#"</bdi></p><div class="dk-acts">"#,
        &button(Variant::Default, Size::Default, "decline", &esc(t.s("decline", "Decline")), ""),
        &button(Variant::Primary, Size::Default, "accept", &esc(t.s("accept", "Accept")), ""),
        "</div></div>",
    ]
    .concat()
}

fn updates(updates: &Updates) -> String {
    let t = use_t("deck-updates");
    let cards = |count: usize| t.count("n-cards", "{{count}} card", "{{count}} cards", count).into_owned();
    let changed = updates.changed + updates.conflicts;
    let (text, action) = match updates.state.as_str() {
        "unavailable" => (t.s("unavailable", "The original is no longer shared.").to_owned(), None),
        "needs-link" => (
            t.s("needs-link", "This deck was added before updates were tracked.").to_owned(),
            Some(("link", t.s("link-original", "Link to the original"))),
        ),
        _ => {
            let (c, a, r) = (cards(changed), cards(updates.added), cards(updates.removed));
            let text = if changed > 0 && updates.added > 0 {
                t.with(
                    "line-both",
                    "The author changed {{changed}} and added {{added}}.",
                    &[("changed", &c), ("added", &a)],
                )
            } else if changed > 0 {
                t.with("line-changed", "The author changed {{changed}}.", &[("changed", &c)])
            } else if updates.added > 0 {
                t.with("line-added", "The author added {{added}}.", &[("added", &a)])
            } else {
                t.with("line-removed", "The author removed {{removed}}.", &[("removed", &r)])
            };
            (text.into_owned(), Some(("updates", t.s("review-updates", "Review updates"))))
        }
    };
    let action =
        action.map(|(act, label)| button(Variant::Default, Size::Sm, act, &esc(label), "")).unwrap_or_default();
    [r#"<div class="dk-note"><p>"#, &esc(&text), "</p>", &action, "</div>"].concat()
}

fn notes(detail: &Detail) -> String {
    let deck = &detail.deck;
    let mut out = String::new();
    if deck.removed_by_moderator {
        let line = use_t("member-reports").s(
            "removed-deck",
            "Removed by a moderator. It is private and cannot be made public again; you can still study it.",
        );
        out += &[r#"<div class="dk-note"><p>"#, &esc(line), "</p></div>"].concat();
    }
    if let Some(open) = detail.invitation.as_ref().filter(|_| deck.role.is_none()) {
        out += &invitation(open);
    }
    if let Some(found) = detail.updates.as_ref().filter(|_| deck.is_owner) {
        out += &updates(found);
    }
    out
}

// ─── Beside the cards ───────────────────────────────────────────────────

fn section(title: &str, inside: &str) -> String {
    [r#"<section class="dk-box"><h2>"#, &esc(title), "</h2>", inside, "</section>"].concat()
}

#[derive(Deserialize)]
struct RatingView {
    summary: Rating,
    copies: i64,
    stars: Option<u32>,
    eligibility: String,
    reviews: i64,
    needed: i64,
}

fn rating(rating: Rating, copies: i64, view: Option<&RatingView>) -> String {
    let t = use_t("deck-ratings");
    let (rating, copies) = view.map_or((rating, copies), |v| (v.summary, v.copies));
    let mut line = match rating.average {
        None => t.s("rating-none", "Not enough ratings yet").to_owned(),
        Some(average) => t
            .count(
                "rating-average",
                "{{average}} out of 5 from {{count}} rating",
                "{{average}} out of 5 from {{count}} ratings",
                rating.count,
            )
            .replace("{{average}}", &format!("{average:.1}")),
    };
    if copies > 0 {
        line += " · ";
        line += &t.count("copies", "{{count}} copy", "{{count}} copies", copies as usize);
    }
    let mut out = [r#"<section class="dk-rating"><p>"#, &esc(&line), "</p>"].concat();
    if let Some(view) = view {
        if view.eligibility == "not-studied" {
            let line = t.with(
                "rate-study-more",
                "Study your copy of this deck to rate it: {{reviews}} of {{needed}} reviews so far.",
                &[("reviews", &view.reviews), ("needed", &view.needed)],
            );
            out += &[r#"<p class="dk-meta">"#, &esc(&line), "</p>"].concat();
        } else if view.eligibility == "ok" {
            out += &[r#"<fieldset class="dk-stars"><legend>"#, &esc(t.s("rate-title", "Rate this deck")), "</legend>"]
                .concat();
            for n in 1..=5u32 {
                let label = t.count("stars-n", "{{count}} star", "{{count}} stars", n as usize);
                out += &[
                    r#"<label><input type="radio" name="stars" value=""#,
                    &n.to_string(),
                    r#"""#,
                    if view.stars == Some(n) { " checked" } else { "" },
                    "> ",
                    &esc(&label),
                    "</label>",
                ]
                .concat();
            }
            if view.stars.is_some() {
                out +=
                    &button(Variant::Ghost, Size::Default, "unrate", &esc(t.s("rate-remove", "Remove my rating")), "");
            }
            out += "</fieldset>";
        }
    }
    out + "</section>"
}

#[derive(Deserialize)]
#[serde(tag = "role", rename_all = "lowercase")]
enum Editors {
    Owner { editors: Vec<Editor>, max: usize },
    Editor { owner: Person, count: usize },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Editor {
    user_id: String,
    name: String,
    handle: Option<String>,
    status: String,
}

fn editors(view: Option<Editors>) -> String {
    let t = use_t("deck-coeditors");
    let title = t.s("editors-title", "Editors");
    let inside = match view {
        None => [
            r#"<p class="dk-meta">"#,
            &esc(t.s("editors-load-failed", "Could not load the editors")),
            "</p>",
            &button(Variant::Default, Size::Default, "reload", &esc(t.s("retry", "Try again")), ""),
        ]
        .concat(),
        Some(Editors::Editor { owner, count }) => {
            let others = count.saturating_sub(1);
            let others = if others > 0 {
                let line = t.count("other-editors", "{{count}} other editor", "{{count}} other editors", others);
                [r#" <span class="dk-meta">· "#, &esc(&line), "</span>"].concat()
            } else {
                String::new()
            };
            [
                "<p>",
                &esc(t.s("editor-of", "You edit this deck with")),
                r#" <bdi dir="auto">"#,
                &esc(owner.name.as_deref().unwrap_or_default()),
                "</bdi>",
                &others,
                "</p>",
                &button(
                    Variant::Default,
                    Size::Default,
                    "leave",
                    &[&markup(Icon::UserMinus, "h-4 w-4"), " ", &esc(t.s("leave", "Leave deck"))].concat(),
                    "",
                ),
            ]
            .concat()
        }
        Some(Editors::Owner { editors, max }) => {
            let hint = t.s(
                "editors-hint",
                "Editors add, edit, delete and reorder cards and study the deck on their own schedule. Settings, sounds and deleting the deck stay with you.",
            );
            let list = if editors.is_empty() {
                [r#"<p class="dk-meta">"#, &esc(t.s("editors-empty", "No editors yet")), "</p>"].concat()
            } else {
                let used = t
                    .count(
                        "editors-used",
                        "{{count}} of {{max}} places used",
                        "{{count}} of {{max}} places used",
                        editors.len(),
                    )
                    .replace("{{max}}", &max.to_string());
                let rows: String = editors
                    .iter()
                    .map(|editor| {
                        let handle = editor.handle.as_deref().map_or_else(String::new, |h| {
                            [r#" <bdi dir="auto" class="dk-meta">@"#, &esc(h), "</bdi>"].concat()
                        });
                        let (status, remove) = if editor.status == "accepted" {
                            (
                                t.s("status-accepted", "Editor"),
                                t.with("remove-editor", "Remove {{name}}", &[("name", &editor.name)]),
                            )
                        } else {
                            (
                                t.s("status-pending", "Invited, waiting for an answer"),
                                t.with(
                                    "withdraw-invite",
                                    "Withdraw the invitation to {{name}}",
                                    &[("name", &editor.name)],
                                ),
                            )
                        };
                        [
                            r#"<li><div><p><bdi dir="auto">"#,
                            &esc(&editor.name),
                            "</bdi>",
                            &handle,
                            r#"</p><p class="dk-meta">"#,
                            &esc(status),
                            "</p></div>",
                            &tool(
                                "remove-editor",
                                Icon::X,
                                &remove,
                                &[
                                    r#" data-user=""#,
                                    &esc(&editor.user_id),
                                    r#"" data-name=""#,
                                    &esc(&editor.name),
                                    r#"" data-status=""#,
                                    &esc(&editor.status),
                                    r#"""#,
                                ]
                                .concat(),
                            ),
                            "</li>",
                        ]
                        .concat()
                    })
                    .collect();
                [r#"<p class="dk-meta">"#, &esc(&used), r#"</p><ul class="dk-rows dk-people">"#, &rows, "</ul>"]
                    .concat()
            };
            let label = esc(t.s("invite-label", "Invite by handle"));
            [
                r#"<p class="dk-meta">"#,
                &esc(hint),
                r#"</p><form data-invite-form><label class="dk-field"><span>"#,
                &label,
                r#"</span><input name="handle" dir="auto" autocomplete="off" autocapitalize="none" spellcheck="false" maxlength="41" placeholder=""#,
                &esc(t.s("invite-placeholder", "@handle")),
                r#""></label><button type="submit" data-slot="button" class=""#,
                DEFAULT,
                r#"">"#,
                &esc(t.s("invite", "Invite")),
                "</button></form>",
                &list,
            ]
            .concat()
        }
    };
    section(title, &inside)
}

#[derive(Deserialize)]
struct Stats {
    decks: Vec<DeckStat>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeckStat {
    id: String,
    cards: f64,
    mature: f64,
    due_today: i64,
}

fn stats(deck: &str, stats: Option<Stats>) -> String {
    let Some(row) = stats.and_then(|s| s.decks.into_iter().find(|d| d.id == deck)) else { return String::new() };
    let t = use_t("study-stats");
    let share = if row.cards > 0.0 { row.mature / row.cards } else { 0.0 };
    let percent = [number((share * 100.0).round() as i64), "%".to_owned()].concat();
    let due = t.count("summary-due", "Due today: {{count}}", "Due today: {{count}}", row.due_today.max(0) as usize);
    let mature = t.with("summary-mature", "Mature: {{share}}", &[("share", &percent)]);
    [
        r#"<p class="dk-stats"><span>"#,
        &esc(&due),
        "</span><span>",
        &esc(&mature),
        r#"</span><a href=""#,
        &esc(&localized(&["/study/stats?deck=", &segment(deck)].concat())),
        r#"">"#,
        &esc(t.s("summary-link", "Statistics")),
        "</a></p>",
    ]
    .concat()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pace {
    new_per_day: Option<u32>,
    test_date: Option<String>,
    today: String,
    introduced_today: i64,
    extra_today: u32,
    test_state: Option<TestState>,
    forecast: Vec<Coming>,
}

#[derive(Deserialize)]
struct TestState {
    kind: String,
    #[serde(default)]
    suggested: u32,
}

#[derive(Deserialize)]
struct Coming {
    date: String,
    scheduled: i64,
    fresh: i64,
}

fn day(key: &str) -> String {
    let at = [&key[..key.len().min(10)], "T12:00:00.000Z"].concat();
    Moment::read(&at).map_or_else(|| key.to_owned(), |m| m.day(Day::Medium))
}

fn pace(view: Option<Pace>) -> String {
    let t = use_t("study-pace");
    let Some(view) = view else { return String::new() };
    let per_day = view.new_per_day.map(|n| n.to_string()).unwrap_or_default();
    let line = match view.new_per_day {
        // `NEW_PER_SESSION` (`lib/study/queue.ts`).
        None => t
            .count(
                "unpaced-line",
                "No daily limit: each review session adds up to {{count}} new card across your decks",
                "No daily limit: each review session adds up to {{count}} new cards across your decks",
                20,
            )
            .into_owned(),
        Some(limit) => t
            .count(
                "paced-line",
                "{{used}} of {{count}} new card used today",
                "{{used}} of {{count}} new cards used today",
                (limit + view.extra_today) as usize,
            )
            .replace("{{used}}", &number(view.introduced_today)),
    };
    let saved_date = view.test_date.clone().unwrap_or_default();
    let clear = if view.test_date.is_some() {
        button(Variant::Ghost, Size::Default, "clear-date", &esc(t.s("clear-date", "Clear")), "")
    } else {
        String::new()
    };
    let state = match (&view.test_state, &view.test_date) {
        (Some(state), Some(date)) if state.kind == "upcoming" => {
            let date = day(date);
            if state.suggested == 0 {
                let line = t.with("suggest-none", "You have already seen every card in this deck.", &[("date", &date)]);
                ["<p>", &esc(&line), "</p>"].concat()
            } else {
                let line = t
                    .count(
                        "suggest-line",
                        "To see every card by {{date}}, learn {{count}} a day",
                        "To see every card by {{date}}, learn {{count}} a day",
                        state.suggested as usize,
                    )
                    .replace("{{date}}", &date);
                let take = if Some(state.suggested) == view.new_per_day {
                    String::new()
                } else {
                    let label =
                        t.count("use-pace", "Use {{count}} a day", "Use {{count}} a day", state.suggested as usize);
                    button(
                        Variant::Default,
                        Size::Sm,
                        "use-pace",
                        &esc(&label),
                        &[r#" data-count=""#, &state.suggested.to_string(), r#"""#].concat(),
                    )
                };
                ["<p>", &esc(&line), "</p>", &take].concat()
            }
        }
        (Some(state), _) if state.kind == "today" => {
            ["<p>", &esc(t.s("test-today", "The test is today.")), "</p>"].concat()
        }
        (Some(state), _) if state.kind == "passed" => {
            ["<p>", &esc(t.s("test-passed", "The test date has passed")), "</p>"].concat()
        }
        _ => String::new(),
    };
    let totals: Vec<i64> = view.forecast.iter().map(|f| f.scheduled + f.fresh).collect();
    let most = totals.iter().copied().max().unwrap_or(0).max(0);
    let bars: String = totals
        .iter()
        .map(|&value| {
            if value == 0 {
                "<i data-none></i>".to_owned()
            } else {
                [r#"<i style="--h:"#, &(value * 100 / most.max(1)).to_string(), r#""></i>"#].concat()
            }
        })
        .collect();
    let rows: String = view
        .forecast
        .iter()
        .zip(&totals)
        .map(|(f, total)| ["<tr><th>", &esc(&day(&f.date)), "</th><td>", &number(*total), "</td></tr>"].concat())
        .collect();
    let label = t.s("forecast-label", "Cards due");
    let summary = t.with(
        "forecast-summary",
        "{{label}}: {{total}} in total, up to {{max}} in one day.",
        &[("label", &label), ("total", &number(totals.iter().sum())), ("max", &number(most))],
    );
    let note = if view.new_per_day.is_none() {
        t.s("forecast-note-unpaced", "Scheduled cards only. Overdue cards count on today.")
    } else {
        t.s("forecast-note-paced", "Scheduled cards plus the new cards your pace adds. Overdue cards count on today.")
    };
    let ends = match (view.forecast.first(), view.forecast.last()) {
        (Some(a), Some(b)) => [
            r#"<div class="ss-ends"><span>"#,
            &esc(&day(&a.date)),
            "</span><span>",
            &esc(&day(&b.date)),
            "</span></div>",
        ]
        .concat(),
        _ => String::new(),
    };
    let inside = [
        r#"<form data-pace><label class="dk-field"><span>"#,
        &esc(t.s("per-day-label", "New cards a day")),
        r#"</span><input type="number" inputmode="numeric" min="0" max="200" name="perDay" value=""#,
        &per_day,
        r#"" data-was=""#,
        &per_day,
        r#"" placeholder=""#,
        &esc(t.s("per-day-placeholder", "No daily limit")),
        r#""></label>"#,
        &button(Variant::Default, Size::Default, "save-pace", &esc(t.s("save-pace", "Save pace")), " disabled"),
        r#"</form><p class="dk-meta">"#,
        &esc(&line),
        r#"</p><form data-pace-date><label class="dk-field"><span>"#,
        &esc(t.s("test-date-label", "Test date")),
        r#"</span><input type="date" name="testDate" min=""#,
        &esc(&view.today),
        r#"" value=""#,
        &esc(&saved_date),
        r#"" data-was=""#,
        &esc(&saved_date),
        r#""></label>"#,
        &button(Variant::Default, Size::Default, "save-date", &esc(t.s("save-date", "Save date")), " disabled"),
        &clear,
        "</form>",
        &state,
        "<h3>",
        &esc(t.s("forecast-heading", "Next seven days")),
        r#"</h3><div class="ss-bars" aria-hidden="true">"#,
        &bars,
        "</div>",
        &ends,
        r#"<p class="sr-only">"#,
        &esc(&summary),
        r#"</p><table class="sr-only"><caption>"#,
        &esc(label),
        "</caption><thead><tr><th>",
        &esc(t.s("table-day", "Day")),
        "</th><th>",
        &esc(t.s("table-value", "Cards")),
        "</th></tr></thead><tbody>",
        &rows,
        r#"</tbody></table><p class="dk-meta">"#,
        &esc(note),
        "</p>",
    ]
    .concat();
    section(t.s("heading", "Pace"), &inside)
}

#[derive(Deserialize)]
struct Tests {
    results: Vec<Test>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Test {
    correct: i64,
    total: i64,
    duration_ms: f64,
    created_at: String,
}

fn tests(tests: Option<Tests>) -> String {
    let results = tests.map(|t| t.results).unwrap_or_default();
    if results.is_empty() {
        return String::new();
    }
    let t = use_t("study-tests");
    let rows: String = results
        .iter()
        .take(5)
        .map(|r| {
            let share = if r.total > 0 { r.correct as f64 / r.total as f64 } else { 0.0 };
            let percent = [number((share * 100.0).round() as i64), "%".to_owned()].concat();
            let score = t.with(
                "history-score",
                "{{correct}} of {{total}} · {{percent}}",
                &[("correct", &r.correct), ("total", &r.total), ("percent", &percent)],
            );
            let seconds = (r.duration_ms / 1000.0).round().max(0.0) as u64;
            let took = format!("{}:{:02}", seconds / 60, seconds % 60);
            [
                "<li><span>",
                &esc(&score),
                r#"</span><span class="dk-meta"><time data-at=""#,
                &esc(&r.created_at),
                r#"">"#,
                &esc(&day(&r.created_at)),
                r#"</time> · <span dir="ltr">"#,
                &took,
                "</span></span></li>",
            ]
            .concat()
        })
        .collect();
    section(t.s("history-title", "Recent practice tests"), &[r#"<ol class="dk-rows">"#, &rows, "</ol>"].concat())
}

fn side(address: &Address, answers: &Answers, detail: &Detail) -> String {
    let mut out = String::new();
    if let Some(shown) = detail.deck.rating.filter(|_| detail.deck.is_public) {
        let view = extra::<RatingView>(address, answers, detail, Extra::Rating).flatten();
        out += &rating(shown, detail.deck.copy_count, view.as_ref());
    }
    if let Some(view) = extra::<Editors>(address, answers, detail, Extra::Editors) {
        out += &editors(view);
    }
    if let Some(view) = extra::<Stats>(address, answers, detail, Extra::Stats) {
        out += &stats(&detail.deck.id, view);
    }
    if let Some(view) = extra::<Pace>(address, answers, detail, Extra::Pace) {
        out += &pace(view);
    }
    if let Some(view) = extra::<Tests>(address, answers, detail, Extra::Tests) {
        out += &tests(view);
    }
    out
}

// ─── The cards ──────────────────────────────────────────────────────────

fn picture(note: &Note, back: bool) -> String {
    let image = if back { &note.back_image } else { &note.front_image };
    image.as_ref().map_or_else(String::new, |p| {
        [
            r#"<button type="button" class="rv-picture" data-act="zoom" aria-haspopup="dialog"><img src=""#,
            &esc(&p.url),
            r#"" alt=""#,
            &esc(&p.alt),
            r#"" loading="lazy" decoding="async"></button>"#,
        ]
        .concat()
    })
}

fn sound(sound: Option<&Sound>, card: &str, back: bool) -> String {
    let Some(sound) = sound else { return String::new() };
    let t = use_t("card-sound");
    let (play, stop, side) = if back {
        (t.s("play-back", "Play the back’s sound"), t.s("stop-back", "Stop the back’s sound"), "back")
    } else {
        (t.s("play-front", "Play the front’s sound"), t.s("stop-front", "Stop the front’s sound"), "front")
    };
    let described = esc(&["said-", side, "-", card].concat());
    let seconds = (sound.duration_ms / 1000.0).round().max(0.0) as u64;
    [
        r#"<div class="dk-sound"><button type="button" class="rv-play" data-act="sound" data-url=""#,
        &esc(&sound.url),
        r#"" aria-label=""#,
        &esc(play),
        r#"" data-play=""#,
        &esc(play),
        r#"" data-stop=""#,
        &esc(stop),
        r#"" aria-describedby=""#,
        &described,
        r#"">"#,
        &markup(Icon::Play, "h-4 w-4 rv-off"),
        &markup(Icon::Square, "h-4 w-4 rv-on"),
        r#"<span dir="ltr">"#,
        &format!("{}:{:02}", seconds / 60, seconds % 60),
        r#"</span></button><p class="dk-meta" dir="auto" id=""#,
        &described,
        r#"">"#,
        &esc(&sound.transcript),
        "</p></div>",
    ]
    .concat()
}

/// A card's two sides. `editor` says the extra lines the editor's row has.
fn sides(card: &Card, editor: bool) -> (String, String) {
    let note = &card.note;
    let words = |text: &str, class: &str| [r#"<p class=""#, class, r#"" dir="auto">"#, &esc(text), "</p>"].concat();
    let front_sound = sound(card.front_sound.as_ref(), &note.id, false);
    let back_sound = sound(card.back_sound.as_ref(), &note.id, true);
    match note.kind.as_str() {
        "cloze" => {
            let count = deck::indices(&note.front).len();
            let t = use_t("flashcard-types");
            let kind = if editor && count > 0 {
                let line = t.count("type-cloze-count", "Cloze, {{count}} card", "Cloze, {{count}} cards", count);
                [r#"<p class="dk-meta">"#, &esc(&line), "</p>"].concat()
            } else {
                String::new()
            };
            // Every deletion written out, and marked as one.
            let front =
                [r#"<p class="dk-front" dir="auto">"#, &review::cloze_html(&note.front, u32::MAX, true), "</p>"]
                    .concat();
            ([picture(note, false), front_sound, front].concat(), [picture(note, true), back_sound, kind].concat())
        }
        "occlusion" => {
            let masks = note.occlusion.as_ref().map_or(0, |o| o.masks.len());
            let line = use_t("occlusion-cards").count(
                "type-occlusion-count",
                "Picture occlusion, {{count}} card",
                "Picture occlusion, {{count}} cards",
                masks,
            );
            let front = if note.front.trim().is_empty() { String::new() } else { words(&note.front, "dk-front") };
            (
                [picture(note, false), front].concat(),
                [r#"<p class="dk-meta">"#, &esc(&line), "</p>", &back_sound].concat(),
            )
        }
        kind => {
            let both = if editor && kind == "reversible" {
                let line = use_t("flashcard-types").s("type-reversible-note", "Reversible, studied both ways");
                [r#"<p class="dk-meta">"#, &esc(line), "</p>"].concat()
            } else {
                String::new()
            };
            (
                [picture(note, false), front_sound, words(&note.front, "dk-front")].concat(),
                [picture(note, true), words(&note.back, "dk-back"), back_sound, both].concat(),
            )
        }
    }
}

fn label(note: &Note) -> String {
    let masks = note.occlusion.as_ref().map(deck::Masks::labels).unwrap_or_default();
    deck::label(&note.kind, &note.front, &masks)
}

/// What a row carries for the browser: the card, and where a suggestion about it goes.
fn carried(card: &Card) -> String {
    let note = serde_json::to_string(&card.note).unwrap_or_default();
    let suggest = card
        .suggest_target
        .as_ref()
        .map_or_else(String::new, |target| [r#" data-suggest=""#, &esc(&target.to_string()), r#"""#].concat());
    [r#" data-id=""#, &esc(&card.note.id), r#"" data-json=""#, &esc(&note), r#"""#, &suggest].concat()
}

/// A row of the deck page's list.
fn row(card: &Card, signed_in: bool) -> String {
    let t = use_t("study-queue");
    let (front, back) = sides(card, false);
    let marked = card.suspended.as_deref().map_or_else(String::new, |reason| {
        let line = if reason == "leech" {
            t.s("marked-leech", "Suspended: leech")
        } else {
            t.s("marked-suspended", "Suspended")
        };
        [r#"<p class="dk-mark">"#, &esc(line), "</p>"].concat()
    });
    let mut acts = String::new();
    if signed_in {
        let words = if card.suspended.is_some() { t.s("unsuspend", "Unsuspend") } else { t.s("suspend", "Suspend") };
        acts += &button(
            Variant::Ghost,
            Size::Sm,
            "suspend",
            &esc(words),
            if card.suspended.is_some() { r#" data-on="1""# } else { "" },
        );
        if card.suggest_target.is_some() {
            let words = use_t("deck-suggestions").s("suggest-fix", "Suggest a fix");
            acts += &button(Variant::Ghost, Size::Sm, "suggest", &esc(words), "");
        }
    }
    [
        r#"<li class="dk-card""#,
        &carried(card),
        if card.suspended.is_some() { " data-suspended" } else { "" },
        r#"><div class="dk-face">"#,
        &front,
        r#"</div><div class="dk-face">"#,
        &back,
        &marked,
        r#"</div><div class="dk-row-acts">"#,
        &acts,
        "</div></li>",
    ]
    .concat()
}

fn cards(detail: &Detail) -> String {
    let t = use_t("study-queue");
    let shown = detail.cards.len();
    let count = use_t("feed").count("card-count", "{{count}} card", "{{count}} cards", shown);
    let mut out = [r#"<h2>"#, &esc(&count), "</h2>"].concat();
    if detail.signed_in {
        let suspended = detail.cards.iter().filter(|c| c.suspended.is_some()).count();
        out += &[
            r#"<div class="dk-filter" role="group" aria-label=""#,
            &esc(t.s("filter-label", "Card filter")),
            r#""><button type="button" data-act="filter" data-filter="all" aria-pressed="true">"#,
            &esc(t.s("filter-all", "All cards")),
            r#"</button><button type="button" data-act="filter" data-filter="suspended" aria-pressed="false">"#,
            &esc(t.s("filter-suspended", "Suspended")),
            " <span>",
            &number(suspended as i64),
            "</span></button></div>",
        ]
        .concat();
        let leeches: Vec<&Card> = detail.cards.iter().filter(|c| c.suspended.as_deref() == Some("leech")).collect();
        if !leeches.is_empty() {
            let title = t.count(
                "leeches-title",
                "Leech: {{count}} card set aside after repeated misses",
                "Leeches: {{count}} cards set aside after repeated misses",
                leeches.len(),
            );
            let edit = if detail.deck.role.is_some() {
                [
                    r#"<a class="dk-link" href=""#,
                    &esc(&localized(&["/study/", &segment(&detail.deck.id), "/edit"].concat())),
                    r#"">"#,
                    &esc(t.s("leech-edit", "Edit")),
                    "</a>",
                ]
                .concat()
            } else {
                String::new()
            };
            let rows: String = leeches
                .iter()
                .map(|c| {
                    [
                        r#"<li data-id=""#,
                        &esc(&c.note.id),
                        r#""><span dir="auto">"#,
                        &esc(&label(&c.note)),
                        "</span>",
                        &edit,
                        &button(
                            Variant::Ghost,
                            Size::Sm,
                            "suspend",
                            &esc(t.s("unsuspend", "Unsuspend")),
                            r#" data-on="1""#,
                        ),
                        "</li>",
                    ]
                    .concat()
                })
                .collect();
            out += &[
                r#"<div class="dk-note dk-leeches"><p>"#,
                &esc(&title),
                r#"</p><ul class="dk-rows">"#,
                &rows,
                "</ul></div>",
            ]
            .concat();
        }
        out += &[
            r#"<p class="dk-meta" data-none-suspended hidden>"#,
            &esc(t.s("none-suspended", "No suspended cards.")),
            "</p>",
        ]
        .concat();
    }
    let rows: String = detail.cards.iter().map(|c| row(c, detail.signed_in)).collect();
    out + r#"<ol class="dk-cards">"# + &rows + "</ol>"
}

// ─── The deck page ──────────────────────────────────────────────────────

fn back_link(href: &str, words: &str) -> String {
    [
        r#"<a class="dk-home" href=""#,
        &esc(&localized(href)),
        r#"">"#,
        &markup(Icon::ArrowLeft, "h-5 w-5 rtl:-scale-x-100"),
        " ",
        &esc(words),
        "</a>",
    ]
    .concat()
}

fn part(name: &str, class: &str, inside: &str) -> String {
    [r#"<div data-part=""#, name, r#"" class=""#, class, r#"">"#, inside, "</div>"].concat()
}

fn whole(address: &Address, answers: &Answers, detail: &Detail) -> String {
    let deck = &detail.deck;
    let t = use_t("feed");
    let tools = [
        r#"<header class="dk-bar">"#,
        &back_link("/study", use_t("site").s("study-tab-decks", "My decks")),
        r#"<div data-part="tools" class="dk-tools">"#,
        &tools(detail),
        "</div></header>",
    ]
    .concat();
    let data = [
        r#"<div data-deck-page="" data-id=""#,
        &esc(&deck.id),
        r#"" data-title=""#,
        &esc(&deck.title),
        r#"" data-about=""#,
        &esc(deck.description.as_deref().unwrap_or_default()),
        r#"">"#,
    ]
    .concat();
    // Invited to edit a private deck: its title, who asks, and the answer. Nothing else of it is here.
    if let Some(open) = detail.invitation.as_ref().filter(|_| deck.role.is_none() && !deck.is_public) {
        return [
            r#"<header class="dk-bar">"#,
            &back_link("/study", t.s("back-to-decks", "Back to decks")),
            "</header>",
            &data,
            &part("head", "dk-head", &head(detail)),
            &part("notes", "dk-notes", &invitation(open)),
            "</div>",
        ]
        .concat();
    }
    let add = if deck.role.is_some() {
        let form = deck_form::form(&deck_form::Form {
            uid: "add",
            note: None,
            submit: t.s("add", "Add"),
            editor: &localized(&["/study/", &segment(&deck.id), "/edit"].concat()),
            sounds: deck.is_owner,
        });
        [
            r#"<section class="dk-add"><h2>"#,
            &markup(Icon::Plus, "h-5 w-5"),
            " ",
            &esc(t.s("add-a-card", "Add a card")),
            "</h2>",
            &form,
            "</section>",
        ]
        .concat()
    } else {
        String::new()
    };
    let aside = side(address, answers, detail);
    [
        tools,
        data,
        part("head", "dk-head", &head(detail)),
        part("hero", "dk-hero", &hero(detail)),
        part("notes", "dk-notes", &notes(detail)),
        [
            r#"<div class="dk-cols"><aside data-part="side" class="dk-aside">"#,
            &aside,
            r#"</aside><div class="dk-main">"#,
            &add,
            r#"<section data-part="cards" class="dk-list">"#,
            &cards(detail),
            "</section></div></div></div>",
        ]
        .concat(),
    ]
    .concat()
}

fn frame(class: &'static str, html: String) -> AnyView {
    view! {
        <div data-slot="site-main-column" class=["st-page dk-page w-full min-w-0 pb-dock ", class].concat()>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <div inner_html=html></div>
        </div>
    }
    .into_any()
}

/// A deck that is not there for this reader: what a private one and a missing one both say.
fn missing() -> Option<Drawn> {
    let t = use_t("feed");
    let html = [
        r#"<div class="dk-none"><h1>"#,
        &esc(t.s("deck-not-found", "Deck not found")),
        r#"</h1><a data-slot="button" class=""#,
        DEFAULT,
        r#"" href=""#,
        &esc(&localized("/study")),
        r#"">"#,
        &esc(t.s("back-to-decks", "Back to decks")),
        "</a></div>",
    ]
    .concat();
    Some(drawn(frame("", html))?.with_head(Head {
        title: "Deck | RMHStudy".to_owned(),
        description: "A flashcard deck on RMHStudy that only its owner can open.".to_owned(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    }))
}

fn deck_head(detail: &Detail) -> Head {
    let deck = &detail.deck;
    Head {
        title: [deck.title.as_str(), " — flashcards | RMHStudy"].concat(),
        description: deck.description.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| {
            format!(
                "A {}-card flashcard deck on RMHStudy. Study it with spaced repetition, or clone it into your own library.",
                deck.card_count
            )
        }),
        path: ["/study/", &segment(&deck.id)].concat(),
        ..Head::default()
    }
}

/// The deck's own review: the reviewer of /study/review over this deck's due cards.
fn reviewer(address: &Address, answers: &Answers, detail: &Detail, user: &str) -> Option<Drawn> {
    #[derive(Deserialize)]
    struct Due {
        due: Vec<Value>,
    }
    let due: Due = answers.found(1)?;
    let deck = &detail.deck;
    let mut all = Vec::with_capacity(due.due.len());
    for mut card in due.due {
        let fields = card.as_object_mut()?;
        fields.insert("deckTitle".to_owned(), Value::from(deck.title.clone()));
        if let Some(lang) = &deck.front_lang {
            fields.insert("frontLang".to_owned(), Value::from(lang.clone()));
        }
        if let Some(lang) = &deck.back_lang {
            fields.insert("backLang".to_owned(), Value::from(lang.clone()));
        }
        if let Some(occlusion) = fields.remove("occlusionReview") {
            fields.insert("occlusion".to_owned(), occlusion);
        }
        all.push(serde_json::from_value(card).ok()?);
    }
    let batch = Batch { cards: all, next: None, learn_more: Vec::new() };
    let home = ["/study/", &segment(id(address))].concat();
    let table = super::review::table(user, &batch, Some(&localized(&home)))?;
    let html = [
        r#"<header class="rv-head">"#,
        &back_link(&home, use_t("study-editor").s("back-to-deck", "Back to deck")),
        r#"<h1 dir="auto">"#,
        &esc(&deck.title),
        "</h1></header>",
        &table,
    ]
    .concat();
    Some(drawn(frame("rv-page", html))?.with_head(deck_head(detail)))
}

pub(super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let detail = match answers.said::<Detail>(0)? {
        Said::Found(detail) => detail,
        Said::Missing => return missing(),
    };
    if reviewing(address)
        && (detail.invitation.is_none() || detail.deck.is_public)
        && let Some(user) = member()
    {
        return reviewer(address, answers, &detail, &user);
    }
    Some(drawn(frame("", whole(address, answers, &detail)))?.with_head(deck_head(&detail)))
}

/// `/api/rs/study-deck` and `/api/rs/study-editor`: the page again, for the browser to take the parts that changed.
pub(super) fn again(address: &Address, answers: &Answers) -> Option<Drawn> {
    let detail: Detail = answers.found(0)?;
    let html = if editing(address) {
        detail.deck.role.as_ref()?;
        editor(address, answers, &detail)
    } else {
        whole(address, answers, &detail)
    };
    drawn(view! { <div inner_html=html></div> })
}

// ─── The editor ─────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Suggestions {
    author: Vec<Suggestion>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Suggestion {
    id: String,
    kind: String,
    current_front: String,
    current_back: String,
    front: String,
    back: String,
    note: Option<String>,
    stale: bool,
    suggester: Suggester,
}

#[derive(Deserialize)]
struct Suggester {
    id: String,
    name: String,
}

fn switch(name: &str, label: &str, hint: &str, on: bool, more: &str) -> String {
    let id = ["dk-", name].concat();
    let hint = if hint.is_empty() { String::new() } else { [r#"<small>"#, &esc(hint), "</small>"].concat() };
    [
        r#"<div class="dk-toggle""#,
        more,
        r#"><div><span id=""#,
        &id,
        r#"">"#,
        &esc(label),
        "</span>",
        &hint,
        r#"</div><button type="button" role="switch" data-act="switch" data-name=""#,
        name,
        r#"" aria-labelledby=""#,
        &id,
        r#"" aria-checked=""#,
        if on { "true" } else { "false" },
        r#"" data-was=""#,
        if on { "true" } else { "false" },
        r#"" data-slot="switch" class=""#,
        &switch_class(on),
        r#""><span aria-hidden="true" class=""#,
        thumb_class(on),
        r#""></span></button></div>"#,
    ]
    .concat()
}

fn settings(detail: &Detail) -> String {
    let t = use_t("study-editor");
    let s = use_t("deck-suggestions");
    let listen = use_t("card-listen");
    let deck = &detail.deck;
    let about = deck.description.as_deref().unwrap_or_default();
    let select = |name: &str, label: &str, value: Option<&str>| {
        let mut options =
            [r#"<option value="">"#, &esc(listen.s("lang-same", "Same as the site")), "</option>"].concat();
        for tag in LANGUAGES {
            let chosen = if value == Some(tag) { " selected" } else { "" };
            options += &[r#"<option value=""#, tag, r#"""#, chosen, ">", tag, "</option>"].concat();
        }
        [
            r#"<label class="dk-field"><span>"#,
            &esc(label),
            r#"</span><select data-slot="select" data-lang name=""#,
            name,
            r#"" data-was=""#,
            value.unwrap_or_default(),
            r#"">"#,
            &options,
            "</select></label>",
        ]
        .concat()
    };
    let notify = if deck.is_copy {
        let u = use_t("deck-updates");
        switch(
            "notifyUpdates",
            u.s("notify-updates", "Tell me about updates"),
            u.s("notify-updates-hint", "Show on the deck page when the author changes or adds cards."),
            deck.notify_updates,
            "",
        )
    } else {
        String::new()
    };
    [
        r#"<form class="dk-settings" data-settings><label class="dk-field"><span>"#,
        &esc(t.s("deck-title", "Title")),
        r#"</span><input name="title" dir="auto" maxlength="100" value=""#,
        &esc(&deck.title),
        r#"" data-was=""#,
        &esc(&deck.title),
        r#""></label><label class="dk-field"><span>"#,
        &esc(t.s("deck-description", "Description")),
        r#"</span><textarea name="description" dir="auto" rows="3" maxlength="500" data-was=""#,
        &esc(about),
        r#"">"#,
        "\n",
        &esc(about),
        "</textarea></label>",
        &switch(
            "isPublic",
            t.s("deck-public", "Public deck"),
            t.s("deck-public-hint", "Anyone with the link can study, clone and export it."),
            deck.is_public,
            "",
        ),
        &switch(
            "acceptsSuggestions",
            s.s("accepts-suggestions", "Let people who study this deck suggest fixes"),
            s.s("accepts-suggestions-hint", "You decide each one. Nothing changes a card until you accept it."),
            deck.accepts_suggestions,
            if deck.is_public { " data-if-public" } else { " data-if-public hidden" },
        ),
        r#"<p class="dk-meta">"#,
        &esc(listen.s("lang-hint", "Listen reads each side of a card in the language you choose for it.")),
        "</p>",
        &select("frontLang", listen.s("front-language", "Front language"), deck.front_lang.as_deref()),
        &select("backLang", listen.s("back-language", "Back language"), deck.back_lang.as_deref()),
        &notify,
        r#"<div><button type="submit" data-slot="button" disabled class=""#,
        PRIMARY,
        r#"">"#,
        &esc(t.s("save-deck", "Save deck")),
        "</button></div></form>",
    ]
    .concat()
}

fn import() -> String {
    let t = use_t("study-editor");
    let types = use_t("flashcard-types");
    let separators: String = [
        ("tab", t.s("sep-tab", "Tab")),
        ("semicolon", t.s("sep-semicolon", "Semicolon")),
        ("dash", t.s("sep-dash", "Dash ( - )")),
        ("equals", t.s("sep-equals", "Equals (=)")),
        ("colon", t.s("sep-colon", "Colon (:)")),
        ("comma", t.s("sep-comma", "Comma")),
    ]
    .iter()
    .map(|(value, label)| [r#"<option value=""#, value, r#"">"#, &esc(label), "</option>"].concat())
    .collect();
    let types_hint = types.s(
        "import-types-hint",
        "A third column reading reverse makes a reversible card. A front with {{syntax}} makes a cloze card.",
    );
    [
        r#"<div class="dk-import" data-import><div><label class="dk-field"><span>"#,
        &esc(t.s("paste-label", "Paste cards")),
        r#"</span><textarea data-paste dir="auto" rows="8" placeholder=""#,
        &esc(t.s("paste-placeholder", "One card per line: term, then a tab, comma, dash, = or : and the definition")),
        r#""></textarea></label><div class="dk-acts"><input type="file" accept=".txt,.tsv,.csv,text/plain,text/csv,text/tab-separated-values" class="sr-only" tabindex="-1" data-import-file aria-label=""#,
        &esc(t.s("file-input", "Choose a .txt, .tsv or .csv file")),
        r#"">"#,
        &button(
            Variant::Default,
            Size::Default,
            "pick-file",
            &[&markup(Icon::Upload, "h-4 w-4"), " ", &esc(t.s("choose-file", "Choose file"))].concat(),
            "",
        ),
        r#"<span class="dk-meta">"#,
        &esc(t.s("file-hint", ".txt, .tsv or .csv, up to 1 MB")),
        r#"</span></div><p class="dk-meta">"#,
        &esc(&types_hint.replace("{{syntax}}", "{{c1::answer}}")),
        r#"</p></div><div><label class="dk-field"><span>"#,
        &esc(t.s("separator", "Separator")),
        r#"</span><select data-slot="select" data-separator><option value="">"#,
        &esc(t.s("sep-auto", "Detect")),
        "</option>",
        &separators,
        "</select></label>",
        &switch("hasHeader", t.s("has-header", "First row is a header"), "", false, ""),
        &switch("swap", t.s("swap-sides", "Swap front and back"), "", false, ""),
        &switch("skip", t.s("skip-duplicates", "Skip cards already in the deck"), "", true, ""),
        r#"</div><div class="dk-preview" data-preview-list aria-live="polite"></div><div>"#,
        &button(
            Variant::Primary,
            Size::Default,
            "import",
            &esc(&t.count("import-cards", "Import {{count}} card", "Import {{count}} cards", 0)),
            " disabled",
        ),
        "</div></div>",
    ]
    .concat()
}

fn diff_side(label: &str, before: &str, after: &str) -> String {
    let t = use_t("deck-suggestions");
    let parts = deck::diff(before, after);
    let html: String = parts
        .iter()
        .map(|(op, value)| {
            let marked = |tag: &str, said: &str| {
                ["<", tag, r#"><span class="sr-only">"#, &esc(said), " </span>", &esc(value), "</", tag, ">"].concat()
            };
            match op {
                deck::Op::Insert => marked("ins", t.s("diff-added", "added:")),
                deck::Op::Delete => marked("del", t.s("diff-removed", "removed:")),
                deck::Op::Equal => esc(value),
            }
        })
        .collect();
    let changed = deck::changed(&parts);
    let said = if changed == 0 {
        t.s("no-words-changed", "No words changed").to_owned()
    } else {
        t.count("words-changed", "{{count}} word changed", "{{count}} words changed", changed).into_owned()
    };
    [
        r#"<div><p class="dk-label">"#,
        &esc(label),
        r#"</p><p class="dk-diff" dir="auto">"#,
        &html,
        r#"</p><p class="dk-meta">"#,
        &esc(&said),
        "</p></div>",
    ]
    .concat()
}

fn suggestions(accepts: bool, found: Option<&Suggestions>) -> String {
    let t = use_t("deck-suggestions");
    let Some(found) = found else {
        return [
            r#"<div class="dk-empty"><h3>"#,
            &esc(t.s("load-failed", "Could not load suggestions")),
            "</h3>",
            &button(Variant::Default, Size::Default, "reload", &esc(t.s("retry", "Try again")), ""),
            "</div>",
        ]
        .concat();
    };
    let off = if accepts {
        String::new()
    } else {
        let line = t.s("off-note", "Suggestions are off for this deck. Open ones stay here until you decide them.");
        [r#"<p class="dk-meta">"#, &esc(line), "</p>"].concat()
    };
    if found.author.is_empty() {
        return [
            off,
            [
                r#"<div class="dk-empty"><h3>"#,
                &esc(t.s("empty", "No open suggestions")),
                "</h3><p>",
                &esc(t.s(
                    "empty-hint",
                    "When someone suggests a fix to a card, it appears here for you to accept or decline.",
                )),
                "</p></div>",
            ]
            .concat(),
        ]
        .concat();
    }
    let rows: String = found
        .author
        .iter()
        .map(|row| {
            let cloze = row.kind == "cloze";
            let front_name = if cloze { t.s("field-text", "Text") } else { t.s("field-front", "Front") };
            let back_name = t.s("field-back", "Back");
            let from = isolated(&[t.s("from", "From"), " ", &apart(&row.suggester.name)].concat());
            let note = row
                .note
                .as_deref()
                .filter(|n| !n.is_empty())
                .map(|n| [r#"<p class="dk-meta" dir="auto">"#, &esc(n), "</p>"].concat())
                .unwrap_or_default();
            let stale = if row.stale {
                [r#"<p class="dk-mark">"#, &esc(t.s("stale", "The card changed since")), "</p>"].concat()
            } else {
                String::new()
            };
            let back = if cloze {
                String::new()
            } else {
                [
                    r#"<label class="dk-field"><span>"#,
                    &esc(back_name),
                    r#"</span><textarea name="back" dir="auto" rows="3" maxlength="500">"#,
                    "\n",
                    &esc(&row.back),
                    "</textarea></label>",
                ]
                .concat()
            };
            [
                r#"<li data-suggestion=""#,
                &esc(&row.id),
                r#"" data-suggester=""#,
                &esc(&row.suggester.id),
                r#""><p class="dk-meta">"#,
                &from,
                r#"</p><div class="dk-diffs">"#,
                &diff_side(front_name, &row.current_front, &row.front),
                &if cloze { String::new() } else { diff_side(back_name, &row.current_back, &row.back) },
                "</div>",
                &note,
                &stale,
                r#"<form data-edit hidden><label class="dk-field"><span>"#,
                &esc(front_name),
                r#"</span><textarea name="front" dir="auto" rows="3" maxlength=""#,
                if cloze { "1000" } else { "500" },
                r#"">"#,
                "\n",
                &esc(&row.front),
                "</textarea></label>",
                &back,
                r#"<div class="dk-acts"><button type="submit" data-slot="button" class=""#,
                DEFAULT,
                r#"">"#,
                &esc(t.s("accept-edited", "Accept this text")),
                "</button>",
                &button(Variant::Ghost, Size::Default, "edit-cancel", &esc(t.s("cancel", "Cancel")), ""),
                r#"</div></form><div class="dk-acts" data-decide>"#,
                &button(Variant::Default, Size::Sm, "accept-fix", &esc(t.s("accept", "Accept")), ""),
                &button(
                    Variant::Default,
                    Size::Sm,
                    "edit-fix",
                    &esc(t.s("accept-with-edits", "Accept with edits")),
                    "",
                ),
                &button(Variant::Default, Size::Sm, "decline-fix", &esc(t.s("decline", "Decline")), ""),
                &button(Variant::Ghost, Size::Sm, "block-fix", &esc(t.s("decline-and-block", "Decline and block")), ""),
                "</div></li>",
            ]
            .concat()
        })
        .collect();
    off + r#"<ul class="dk-suggestions">"# + &rows + "</ul>"
}

fn editor_row(card: &Card) -> String {
    let t = use_t("study-editor");
    let note = &card.note;
    let name = label(note);
    let (front, back) = sides(card, true);
    let from = card.highlight_source.as_ref().map_or_else(String::new, |source| {
        [
            r#"<p class="dk-meta">"#,
            &esc(use_t("highlight-cards").s("from-document", "From:")),
            r#" <a class="dk-link" href=""#,
            &esc(&source.href),
            r#"">"#,
            &esc(&source.title),
            "</a></p>",
        ]
        .concat()
    });
    let named = |key: &str, english: &'static str| t.with(key, english, &[("front", &name)]).into_owned();
    let mut acts = String::new();
    if card.suggest_target.is_some() {
        let words = use_t("deck-suggestions").with(
            "suggest-fix-card",
            "Suggest a fix to the author for {{front}}",
            &[("front", &name)],
        );
        acts += &tool("suggest", Icon::MessageSquarePlus, &words, "");
    }
    // Cloze and occlusion rows are never reviewed; the cards made from them are.
    if !matches!(note.kind.as_str(), "cloze" | "occlusion") {
        let words = use_t("card-history").with("card-history", "History of card {{front}}", &[("front", &name)]);
        acts += &tool("history", Icon::History, &words, "");
    }
    acts += &tool("edit", Icon::Pencil, &named("edit-card", "Edit card {{front}}"), "");
    acts += &tool("delete", Icon::Trash2, &named("delete-card", "Delete card {{front}}"), "");
    let item = esc(&name);
    let spaced = [" ", &name].concat();
    [
        r#"<li class="dk-card""#,
        &carried(card),
        r#" data-label=""#,
        &item,
        r#""><div class="dk-order"><span class="dk-grip" aria-hidden="true">"#,
        &markup(Icon::GripVertical, "h-5 w-5"),
        "</span>",
        &tool("up", Icon::ArrowUp, &use_t("c-ui").with("move-up", "Move up{{name}}", &[("name", &spaced)]), ""),
        &tool("down", Icon::ArrowDown, &use_t("c-ui").with("move-down", "Move down{{name}}", &[("name", &spaced)]), ""),
        r#"</div><div class="dk-face">"#,
        &front,
        r#"</div><div class="dk-face">"#,
        &back,
        &from,
        r#"</div><div class="dk-row-acts">"#,
        &acts,
        "</div></li>",
    ]
    .concat()
}

fn editor(address: &Address, answers: &Answers, detail: &Detail) -> String {
    let t = use_t("study-editor");
    let types = use_t("flashcard-types");
    let deck = &detail.deck;
    let found = extra::<Suggestions>(address, answers, detail, Extra::Suggestions).flatten();
    let open = found.as_ref().map_or(0, |f| f.author.len());
    // The tab is there for a public deck, and for any deck that still has suggestions to decide.
    let suggests = deck.is_owner && (deck.is_public || open > 0);
    let count = detail.cards.len();
    let room = (deck::DECK_MAX as i64 - detail.row_count).max(0) as usize;
    let line = [
        types.count("card-count", "{{count}} card", "{{count}} cards", count).into_owned(),
        types
            .count("review-count", "{{count}} to review", "{{count}} to review", detail.review_count.max(0) as usize)
            .into_owned(),
        types.count("rows-left", "Room for {{count}} more card", "Room for {{count}} more cards", room).into_owned(),
    ]
    .join(" · ");
    let tab = |id: &str, label: &str, count: Option<usize>, selected: bool| {
        let count = count.map_or_else(String::new, |n| [" <span>", &number(n as i64), "</span>"].concat());
        [
            r#"<button type="button" role="tab" id="dk-tab-"#,
            id,
            r#"" aria-controls="dk-panel-"#,
            id,
            r#"" data-act="tab" data-tab=""#,
            id,
            r#"" aria-selected=""#,
            if selected { r#"true" tabindex="0"# } else { r#"false" tabindex="-1"# },
            r#"">"#,
            &esc(label),
            &count,
            "</button>",
        ]
        .concat()
    };
    let panel = |id: &str, inside: &str, hidden: bool| {
        [
            r#"<section role="tabpanel" data-panel=""#,
            id,
            r#"" id="dk-panel-"#,
            id,
            r#"" aria-labelledby="dk-tab-"#,
            id,
            r#"""#,
            if hidden { " hidden" } else { "" },
            ">",
            inside,
            "</section>",
        ]
        .concat()
    };
    let mut tabs = tab("cards", t.s("tab-cards", "Cards"), Some(count), true);
    if suggests {
        tabs += &tab("suggestions", use_t("deck-suggestions").s("tab-suggestions", "Suggestions"), Some(open), false);
    }
    tabs += &tab("import", t.s("tab-import", "Import"), None, false);
    if deck.is_owner {
        tabs += &tab("settings", t.s("tab-settings", "Settings"), None, false);
    }
    let add = deck_form::form(&deck_form::Form {
        uid: "add",
        note: None,
        submit: types.s("add-card-submit", "Add card"),
        editor: &localized(&["/study/", &segment(&deck.id), "/edit"].concat()),
        sounds: deck.is_owner,
    });
    let list = if detail.cards.is_empty() {
        [
            r#"<div class="dk-empty"><h3>"#,
            &esc(t.s("no-cards", "No cards yet")),
            "</h3><p>",
            &esc(t.s("no-cards-hint", "Paste a list in Import, or add cards one at a time from the deck page.")),
            "</p>",
            &button(Variant::Default, Size::Default, "go-import", &esc(t.s("go-import", "Import cards")), ""),
            "</div>",
        ]
        .concat()
    } else {
        let rows: String = detail.cards.iter().map(editor_row).collect();
        [r#"<ol class="dk-cards dk-sortable">"#, &rows, "</ol>"].concat()
    };
    let cards_panel = [
        part("count", "dk-meta", &esc(&line)),
        [r#"<div class="dk-add"><h2>"#, &esc(types.s("add-card", "Add a card")), "</h2>", &add, "</div>"].concat(),
        part("list", "", &list),
    ]
    .concat();
    let fronts: Vec<&str> = detail.cards.iter().map(|c| c.note.front.as_str()).collect();
    let mut out = [
        r#"<header class="dk-bar">"#,
        &back_link(&["/study/", &segment(&deck.id)].concat(), t.s("back-to-deck", "Back to deck")),
        r#"<div class="dk-tools">"#,
        &export_button(),
        r#"</div></header><div data-deck-editor="" data-id=""#,
        &esc(&deck.id),
        r#"" data-title=""#,
        &esc(&deck.title),
        r#"" data-about=""#,
        &esc(deck.description.as_deref().unwrap_or_default()),
        r#"" data-rows=""#,
        &detail.row_count.to_string(),
        r#"" data-fronts=""#,
        &esc(&serde_json::to_string(&fronts).unwrap_or_default()),
        r#""><h1 class="dk-title dk-small">"#,
        &esc(t.s("title", "Edit deck")),
        "</h1>",
        &part("name", "dk-about", &["<p dir=\"auto\">", &esc(&deck.title), "</p>"].concat()),
        r#"<div data-part="tabs" class="dk-tabs" role="tablist" aria-label=""#,
        &esc(t.s("sections", "Deck sections")),
        r#"">"#,
        &tabs,
        "</div>",
    ]
    .concat();
    out += &panel("cards", &cards_panel, false);
    if deck.is_owner {
        let inside = part("suggestions", "", &suggestions(deck.accepts_suggestions, found.as_ref()));
        out += &panel("suggestions", &inside, true);
    }
    out += &panel("import", &import(), true);
    if deck.is_owner {
        out += &panel("settings", &settings(detail), true);
    }
    out + "</div>"
}

pub(super) fn draw_editor(address: &Address, answers: &Answers) -> Option<Drawn> {
    // A signed-out visitor, someone else's deck and a missing one are React's to refuse, as it does.
    member()?;
    let detail: Detail = answers.found(0)?;
    detail.deck.role.as_ref()?;
    // The mask editor and the sound recorder are React's: a deck that has such a card, or a reader after one.
    let theirs = |c: &Card| c.note.kind == "occlusion" || c.front_sound.is_some() || c.back_sound.is_some();
    if address.query("tool").is_some() || detail.cards.iter().any(theirs) {
        return None;
    }
    Some(drawn(frame("dk-editor", editor(address, answers, &detail)))?.with_head(Head {
        title: "Edit deck | RMHStudy".to_owned(),
        path: ["/study/", &segment(&detail.deck.id), "/edit"].concat(),
        noindex: true,
        no_canonical: true,
        ..Head::default()
    }))
}
