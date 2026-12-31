//! /study/review (`ReviewAll`): every due card, one at a time. The card is the page. The first is drawn here with the
//! whole batch beside it, so nothing is waited for between two cards; `browser/review.rs` does the rest.

use leptos::prelude::*;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::html::esc;
use crate::calc::review::{self, Batch};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::layout::early;
use crate::link::localized;
use crate::ui::button::{PRIMARY, Variant};
use crate::ui::history::{switch_class, thumb_class};
use crate::viewer::Viewer;

fn folder(address: &Address) -> Option<&str> {
    address
        .query("folder")
        .filter(|f| (1..=64).contains(&f.len()) && f.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    vec![match folder(address) {
        Some(folder) => ["/api/study/review?folder=", folder].concat(),
        None => "/api/study/review".to_owned(),
    }]
}

fn member() -> Option<String> {
    use_context::<StoredValue<Viewer>>()?.with_value(|v| v.user.as_ref().map(|u| u.id.clone()))
}

/// The words the browser says, on the page's element.
fn words() -> String {
    let t = use_t("study-queue");
    let listen = use_t("card-listen");
    let attr = |name: &str, text: &str| [" data-", name, r#"=""#, &esc(text), r#"""#].concat();
    [
        attr("leech", t.s("leech-line-named", "Set aside after {{count}} misses: {{card}}")),
        attr("suspended", t.s("suspended-line", "Card suspended. Unsuspend it from the deck page.")),
        attr("unsuspended", t.s("unsuspended", "Card is back in your reviews")),
        attr("suspend-failed", t.s("suspend-failed", "Could not change that card")),
        attr("grade-failed", t.s("grade-failed", "Could not save that answer")),
        attr("undo", t.s("undo", "Undo")),
        attr("undone", t.s("answer-undone", "Answer taken back")),
        attr("waiting-one", t.s("waiting_one", "{{count}} answer is kept on this device and not sent yet.")),
        attr("waiting-many", t.s("waiting_other", "{{count}} answers are kept on this device and not sent yet.")),
        attr("signed-out", t.s("sign-in-again", "Sign in again to send your saved answers.")),
        attr("folder-missing", use_t("deck-folders").s("review-folder-missing", "That folder was not found")),
        attr("learn-failed", use_t("study-pace").s("learn-more-failed", "Could not add more cards")),
        attr("blank", listen.s("blank", "blank")),
        attr("picture", listen.s("picture-card", "This card has a picture; look to answer")),
    ]
    .concat()
}

fn act(name: &str, label: &str, keys: &str) -> String {
    [
        r#"<button type="button" class="rv-tool" data-act=""#,
        name,
        r#"""#,
        &if keys.is_empty() { String::new() } else { [r#" aria-keyshortcuts=""#, keys, "\""].concat() },
        r#">"#,
        &esc(label),
        if keys.is_empty() { "" } else { "<kbd aria-hidden=\"true\">" },
        &keys.to_lowercase(),
        if keys.is_empty() { "" } else { "</kbd>" },
        "</button>",
    ]
    .concat()
}

fn keys() -> String {
    let t = use_t("study-queue");
    let grades =
        [t.s("grade-again", "Again"), t.s("grade-hard", "Hard"), t.s("grade-good", "Good"), t.s("grade-easy", "Easy")];
    let mut html = [
        r#"<div class="rv-keys"><button type="button" class="rv-show" data-act="show" aria-keyshortcuts="Space Enter">"#,
        &esc(t.s("show-answer", "Show answer")),
        r#"</button><div class="rv-grades">"#,
    ]
    .concat();
    for (i, label) in grades.iter().enumerate() {
        let (grade, key) = (i.to_string(), (i + 1).to_string());
        html += &[
            r#"<button type="button" class="rv-grade" data-act="grade" data-grade=""#,
            &grade,
            r#"" aria-keyshortcuts=""#,
            &key,
            r#""><b>"#,
            &esc(label),
            "</b><kbd aria-hidden=\"true\">",
            &key,
            "</kbd></button>",
        ]
        .concat();
    }
    html += "</div></div>";
    html
}

fn listening() -> String {
    let t = use_t("card-listen");
    let mut delays = String::new();
    for (value, key, english) in [
        ("3", "delay-3", "3 seconds"),
        ("5", "delay-5", "5 seconds"),
        ("8", "delay-8", "8 seconds"),
        ("0", "delay-wait", "Wait for me"),
    ] {
        delays += &[r#"<option value=""#, value, r#"">"#, &esc(t.s(key, english)), "</option>"].concat();
    }
    let rates: String = ["0.75", "1", "1.25", "1.5", "1.75", "2"]
        .iter()
        .map(|r| [r#"<option value=""#, r, r#"">"#, r, "×</option>"].concat())
        .collect();
    [
        r#"<div class="rv-listen"><span class="rv-switch">"#,
        &markup(Icon::Volume2, "h-4 w-4"),
        r#"<span id="rv-listen">"#,
        &esc(t.s("listen", "Listen")),
        r#"</span><button type="button" role="switch" data-act="listen" aria-checked="false" aria-labelledby="rv-listen" data-slot="switch" class=""#,
        &switch_class(false),
        r#""><span aria-hidden="true" class=""#,
        thumb_class(false),
        r#""></span></button></span><span class="rv-listening" hidden><select data-delay aria-label=""#,
        &esc(t.s("delay-label", "Show the answer after")),
        r#"">"#,
        &delays,
        r#"</select><select data-rate aria-label=""#,
        &esc(t.s("speed-label", "Speed")),
        r#"">"#,
        &rates,
        "</select>",
        &act("replay", t.s("replay", "Play again"), "a"),
        r#"</span><p class="rv-quiet" data-unsupported hidden>"#,
        &esc(t.s("unsupported", "Your browser cannot read aloud")),
        "</p></div>",
    ]
    .concat()
}

/// `deck` is the address of the deck under review, when it is one deck's.
pub(super) fn table(user: &str, batch: &Batch, deck: Option<&str>) -> Option<String> {
    let t = use_t("study-queue");
    let first = batch.cards.first();
    let count = ["1 / ", &batch.cards.len().to_string()].concat();
    // Card text is the member's, and `</script>` must not end the list it stands in.
    let data = serde_json::to_string(batch).ok()?.replace('<', "\\u003c");
    let tools = [
        act("info", use_t("card-history").s("card-info", "Card info"), "i"),
        act("suspend", t.s("suspend-card", "Suspend this card"), ""),
    ]
    .concat();
    Some(
        [
            r#"<div class="rv-table" data-review="" data-user=""#,
            &esc(user),
            r#"""#,
            &deck.map_or_else(String::new, |d| [r#" data-home=""#, &esc(d), r#"""#].concat()),
            if first.is_none() { r#" data-mode="blank""# } else { "" },
            &words(),
            r#"><div class="rv-progress"><p class="rv-count" dir="ltr">"#,
            if first.is_some() { &count } else { "" },
            r#"</p><div class="rv-bar" aria-hidden="true"><span></span></div>"#,
            r#"<button type="button" class="rv-tool" data-act="undo" aria-keyshortcuts="u" hidden>"#,
            &markup(Icon::Undo2, "h-4 w-4 rtl:-scale-x-100"),
            &esc(t.s("undo", "Undo")),
            r#"</button></div><div class="rv-notices"><p role="status" data-notice hidden></p><p role="status" data-waiting hidden></p></div>"#,
            r#"<div class="rv-card" data-card>"#,
            &first.map(review::face).unwrap_or_default(),
            r#"</div><div class="rv-card rv-blank" data-blank aria-live="polite">"#,
            &if first.is_none() { review::empty() } else { String::new() },
            "</div>",
            &keys(),
            r#"<div class="rv-tools">"#,
            &listening(),
            r#"<div class="rv-row">"#,
            &tools,
            r#"</div></div><script type="application/json" data-batch>"#,
            &data,
            "</script></div>",
        ]
        .concat(),
    )
}

/// The door for a reader who is not signed in: a card that asks.
fn door() -> String {
    let t = use_t("study-queue");
    [
        r#"<div class="rv-table" data-mode="blank"><div class="rv-card rv-blank"><h2>"#,
        &esc(t.s("signed-out-title", "Sign in to review your cards")),
        r#"</h2><a data-slot="button" class=""#,
        PRIMARY,
        r#"" href=""#,
        &esc(&localized(&["/login?callbackURL=", &segment("/study/review")].concat())),
        r#"">"#,
        &esc(use_t("common").s("sign-in", "Sign in")),
        "</a></div></div>",
    ]
    .concat()
}

fn missing() -> String {
    let t = use_t("deck-folders");
    [
        r#"<div class="rv-table" data-mode="blank"><div class="rv-card rv-blank"><h2>"#,
        &esc(t.s("review-folder-missing", "That folder was not found")),
        r#"</h2><a data-slot="button" class=""#,
        Variant::Default.class(crate::ui::button::Size::Default),
        r#"" href=""#,
        &esc(&localized("/study")),
        r#"">"#,
        &esc(use_t("study-queue").s("back-to-decks", "Back to decks")),
        "</a></div></div>",
    ]
    .concat()
}

pub(super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("study-queue");
    let title = t.s("title", "Review all");
    let body = match member() {
        None => door(),
        Some(_) if early() => {
            r#"<div class="rv-table"><div class="rv-card rv-wait" data-slot="skeleton"></div></div>"#.to_owned()
        }
        Some(user) => match answers.said::<Batch>(0)? {
            super::Said::Found(batch) => table(&user, &batch, None)?,
            super::Said::Missing if folder(address).is_some() => missing(),
            super::Said::Missing => return None,
        },
    };
    let site = use_t("site");
    let view = view! {
        <div data-slot="site-main-column" class="st-page rv-page w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="rv-head">
                <a class="rv-home" href=localized("/study")>
                    <span inner_html=markup(Icon::ArrowLeft, "h-5 w-5 rtl:-scale-x-100")></span>
                    {site.s("study-tab-decks", "My decks")}
                </a>
                <h1>{title}</h1>
            </header>
            <div inner_html=body></div>
        </div>
    };
    Some(drawn(view)?.with_head(Head {
        title: "Review all".to_owned(),
        description: "Every flashcard due today, from all of your decks, in one session.".to_owned(),
        path: "/study/review".to_owned(),
        hidden: true,
        ..Head::default()
    }))
}
