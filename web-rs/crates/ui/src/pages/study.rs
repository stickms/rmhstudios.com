//! /study, /study/browse and /study/stats (`FlashcardsColumn`, `DeckMarketplaceColumn`, `StatsPage`): the piles, the
//! ranking and the year. A deck's own page, its editor, its test and the reviewer are still React's.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::html::{apart, esc, isolated};
use crate::calc::store::coins as figure;
use crate::calc::study::{self, Heat};
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, markup};
use crate::layout::{Waiting, early, poster};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::history::{switch_class, thumb_class};
use crate::ui::{PageTabs, Tab};
use crate::viewer::Viewer;

const FIELD: &str = "surface-field w-full min-h-11 rounded-site-sm border px-3 py-2 text-base text-site-text";

fn signed_in() -> bool {
    use_context::<StoredValue<Viewer>>().is_some_and(|v| v.with_value(|v| v.user.is_some()))
}

fn rtl() -> bool {
    Locale::current().dir() == "rtl"
}

fn number(n: i64) -> String {
    figure(Locale::current().code, n)
}

/// How many characters wide a figure is, for the sheet to set it as large as it fits.
fn wide(figure: &str) -> String {
    [r#" style="--d:"#, &figure.chars().count().to_string(), "\""].concat()
}

fn medium(key: &str) -> String {
    let at = [&key[..key.len().min(10)], "T12:00:00.000Z"].concat();
    Moment::read(&at).map_or_else(|| esc(key), |m| m.day(Day::Medium))
}

/// The page: its title, the three study tabs and what stands under them.
fn page(class: &'static str, path: &str, title: &'static str, actions: String, body: AnyView) -> AnyView {
    let site = use_t("site");
    let tabs = [
        ("/study", site.s("study-tab-decks", "My decks")),
        ("/study/browse", site.s("study-tab-browse", "Browse decks")),
        ("/study/stats", use_t("study-stats").s("study-tab-stats", "Statistics")),
    ]
    .into_iter()
    .map(|(to, label)| Tab { label: label.to_owned(), to: localized(to), current: to == path })
    .collect();
    view! {
        <div data-slot="site-main-column" class=["st-page w-full min-w-0 pb-dock ", class].concat()>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="st-head">
                <h1 class="st-title" style=poster(title)>{title}</h1>
                <div inner_html=actions></div>
            </header>
            <div class="st-tabs">
                <PageTabs label=site.s("study-tabs-aria-label", "Flashcards").to_owned() tabs=tabs />
            </div>
            {body}
        </div>
    }
    .into_any()
}

fn sign_in(path: &str, title: &str) -> String {
    // The year nobody has filled in yet, so the door says what is behind it.
    [
        r#"<div class="st-body"><section class="ss-none"><div class="ss-ghost" aria-hidden="true">"#,
        &study::wheel(&Heat::empty("2027-01-01"), 0, &[], rtl()),
        r#"</div><div class="ss-say"><h2>"#,
        &esc(title),
        r#"</h2><a data-slot="button" class=""#,
        crate::ui::button::PRIMARY,
        r#"" href=""#,
        &esc(&localized(&["/login?callbackURL=", &segment(path)].concat())),
        r#"">"#,
        &esc(use_t("common").s("sign-in", "Sign in")),
        "</a></div></section></div>",
    ]
    .concat()
}

/// A button as `ui/button` draws it.
fn button(variant: Variant, size: Size, act: &str, label: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant.name(),
        r#"" data-size=""#,
        size.name(),
        r#"" data-act=""#,
        act,
        r#"" class=""#,
        variant.class(size),
        r#""><span data-slot="button-label" class="contents">"#,
        label,
        "</span></button>",
    ]
    .concat()
}

// ─── Reminders ──────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Reminders {
    reminder: Option<Reminder>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reminder {
    enabled: bool,
    time: String,
    time_zone: String,
    next_at: Option<String>,
    paused: bool,
}

/// The reminder row. The zone's list and the next time in that zone are the browser's: it has the zones.
fn reminders(answer: Option<Reminders>) -> String {
    let t = use_t("study-reminders");
    let title = esc(t.s("title", "Reminders"));
    let Some(answer) = answer else {
        return [
            r#"<section class="st-remind" aria-label=""#,
            &title,
            r#""><p>"#,
            &esc(t.s("load-failed", "Could not load your reminder")),
            "</p>",
            &button(Variant::Default, Size::Sm, "reload", &esc(t.s("retry", "Try again"))),
            "</section>",
        ]
        .concat();
    };
    let saved = answer.reminder;
    let is_new = saved.is_none();
    let now = saved.unwrap_or(Reminder {
        enabled: false,
        time: "18:00".to_owned(),
        time_zone: "UTC".to_owned(),
        next_at: None,
        paused: false,
    });
    let lang = Locale::current().code;
    let mut times = String::new();
    for quarter in 0..96u32 {
        let (h, m) = (quarter / 4, quarter % 4 * 15);
        let value = format!("{h:02}:{m:02}");
        let chosen = if value == now.time { r#"" selected=""# } else { "" };
        times += &[r#"<option value=""#, &value, chosen, r#"">"#, &study::clock(lang, h, m), "</option>"].concat();
    }
    let far = now.time_zone.starts_with("Pacific/") || now.time_zone == "Antarctica/McMurdo";
    let next = if now.paused {
        [
            r#"<div class="st-paused"><p>"#,
            &esc(t.s("paused", "Paused because you have not reviewed in two weeks")),
            "</p>",
            &button(Variant::Default, Size::Sm, "resume", &esc(t.s("resume", "Resume"))),
            "</div>",
        ]
        .concat()
    } else if let Some(at) = now.next_at.as_deref().and_then(Moment::read) {
        let iso = at.iso();
        // What the browser would say too (`local_next`): it puts right the few zones this cannot know.
        let there = study::there(at, &now.time, far).unwrap_or(at);
        let clock = there.iso();
        let said =
            [there.day(Day::Medium).as_str(), ", ", &study::clock(lang, hour(&clock, 11), hour(&clock, 14))].concat();
        let line = t.with("next", "Next reminder: {{when}}", &[("when", &apart("\u{1}"))]);
        let when = [r#"<time data-next=""#, &iso, r#"">"#, &esc(&said), "</time>"].concat();
        [r#"<p class="st-next">"#, &isolated(&line).replace('\u{1}', &when), "</p>"].concat()
    } else {
        [r#"<p class="st-next">"#, &esc(t.s("off", "Turn on to get a reminder when cards are due.")), "</p>"].concat()
    };
    let zone = esc(&now.time_zone);
    [
        r#"<section class="st-remind" data-reminder"#,
        if is_new { " data-new" } else { "" },
        r#" aria-labelledby="study-reminder-title" data-failed=""#,
        &esc(t.s("save-failed", "Could not save your reminder")),
        r#"" data-line=""#,
        &esc(t.s("next", "Next reminder: {{when}}")),
        r#""><h2 id="study-reminder-title">"#,
        &title,
        r#"</h2><button type="button" role="switch" data-switch aria-labelledby="study-reminder-title" aria-checked=""#,
        if now.enabled { "true" } else { "false" },
        r#"" data-slot="switch" class=""#,
        &switch_class(now.enabled),
        r#""><span aria-hidden="true" class=""#,
        thumb_class(now.enabled),
        r#""></span></button><select data-slot="select" data-time aria-label=""#,
        &esc(t.s("time-label", "Reminder time")),
        r#"">"#,
        &times,
        r#"</select><span class="st-zone"><span data-zone=""#,
        &zone,
        r#""><bdi>"#,
        &zone,
        "</bdi></span>",
        &button(Variant::Ghost, Size::Sm, "zone", &esc(t.s("zone-change", "Change"))),
        r#"<select data-slot="select" data-zones hidden aria-label=""#,
        &esc(t.s("zone-label", "Time zone")),
        r#""></select></span>"#,
        &next,
        "</section>",
    ]
    .concat()
}

fn hour(iso: &str, at: usize) -> u32 {
    iso.get(at..at + 2).and_then(|n| n.parse().ok()).unwrap_or(0)
}

// ─── The piles ──────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Decks {
    mine: Vec<Deck>,
    #[serde(default)]
    popular: Vec<Deck>,
    #[serde(default)]
    shared: Vec<Deck>,
    #[serde(default)]
    invitations: Vec<Invitation>,
    #[serde(default)]
    folders: Vec<Folder>,
    #[serde(default)]
    signed_in: bool,
    #[serde(default)]
    review_all_count: i64,
    #[serde(default)]
    paced: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Deck {
    id: String,
    title: String,
    description: Option<String>,
    #[serde(default)]
    is_public: bool,
    folder_id: Option<String>,
    card_count: i64,
    #[serde(default)]
    due_count: i64,
    user: Option<Person>,
    owner: Option<Person>,
    #[serde(default)]
    editor_count: usize,
}

#[derive(Deserialize)]
struct Person {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Invitation {
    deck_id: String,
    title: String,
    owner: Person,
}

#[derive(Deserialize)]
struct Folder {
    id: String,
    name: String,
    position: i64,
    collapsed: bool,
}

/// One deck: a pile as thick as it has cards, standing on the shelf of its row.
fn deck(deck: &Deck, owner: bool, movable: bool) -> String {
    let t = use_t("feed");
    let n = deck.card_count.max(0) as usize;
    let mut meta = esc(&t.count("card-count", "{{count}} card", "{{count}} cards", n));
    if let Some(by) = deck.user.as_ref().or(deck.owner.as_ref()).filter(|_| owner) {
        let someone = t.s("someone", "Someone");
        let name = by.name.as_deref().filter(|n| !n.is_empty()).or(by.handle.as_deref()).unwrap_or(someone);
        meta += " ";
        meta += &isolated(&t.with("deck-by-owner", "· by {{owner}}", &[("owner", &apart(name))]));
        if deck.editor_count > 0 {
            meta += " ";
            meta += &esc(&use_t("deck-coeditors").count(
                "deck-with-editors",
                "with {{count}} editor",
                "with {{count}} editors",
                deck.editor_count,
            ));
        }
    }
    if deck.is_public {
        meta += " ";
        meta += &esc(t.s("deck-public-suffix", "· public"));
    }
    let due = if deck.due_count > 0 {
        let due = use_t("study-queue").count("deck-due", "· {{count}} due", "· {{count}} due", deck.due_count as usize);
        meta += " ";
        meta += &esc(&due);
        [r#"<b class="sd-due" aria-hidden="true">"#, &number(deck.due_count), "</b>"].concat()
    } else {
        String::new()
    };
    let about = deck
        .description
        .as_deref()
        .filter(|d| !d.is_empty())
        .map(|d| [r#"<span class="sd-about" dir="auto">"#, &esc(d), "</span>"].concat());
    let id = esc(&deck.id);
    let cards = number(deck.card_count);
    let menu = if movable {
        [
            r#"<button type="button" class="sd-move" data-act="move" aria-haspopup="menu" aria-expanded="false" data-folder=""#,
            &esc(deck.folder_id.as_deref().unwrap_or_default()),
            r#"" aria-label=""#,
            &esc(use_t("deck-folders").s("move-to-folder", "Move to folder")),
            r#"">"#,
            &markup(Icon::FolderInput, "h-4 w-4"),
            "</button>",
        ]
        .concat()
    } else {
        String::new()
    };
    [
        r#"<li class="sd-deck" data-deck=""#,
        &id,
        r#"" style="--n:"#,
        &n.min(260).to_string(),
        r#""><a data-n=""#,
        &cards,
        r#"""#,
        &wide(&cards),
        r#" href=""#,
        &esc(&localized(&["/study/", &segment(&deck.id)].concat())),
        r#""><span class="sd-name" dir="auto">"#,
        &esc(&deck.title),
        "</span>",
        &about.unwrap_or_default(),
        r#"<span class="sd-meta">"#,
        &meta,
        "</span>",
        &due,
        "</a>",
        &menu,
        "</li>",
    ]
    .concat()
}

fn list(decks: &[&Deck], owner: bool, movable: bool) -> String {
    let rows: String = decks.iter().map(|d| deck(d, owner, movable)).collect();
    [r#"<ul class="sd-grid">"#, &rows, "</ul>"].concat()
}

fn folder(folder: &Folder, decks: &[&Deck], first: bool, last: bool) -> String {
    let t = use_t("deck-folders");
    let due: i64 = decks.iter().map(|d| d.due_count).sum();
    let id = esc(&folder.id);
    let toggle = |key: &str, english: &'static str| esc(&t.with(key, english, &[("name", &folder.name)]));
    let (expand, collapse) =
        (toggle("expand-folder", "Expand {{name}}"), toggle("collapse-folder", "Collapse {{name}}"));
    let counts = t
        .count("folder-counts", "{{count}} deck · {{due}} due", "{{count}} decks · {{due}} due", decks.len())
        .replace("{{due}}", &number(due));
    let review = if due > 0 {
        [
            r#"<a data-slot="button" class=""#,
            crate::ui::button::DEFAULT_SM,
            r#"" href=""#,
            &esc(&localized(&["/study/review?folder=", &segment(&folder.id)].concat())),
            r#"">"#,
            &esc(t.s("review-folder", "Review")),
            "</a>",
        ]
        .concat()
    } else {
        String::new()
    };
    let body = if decks.is_empty() {
        [r#"<p class="sd-none">"#, &esc(t.s("folder-empty", "No decks yet")), "</p>"].concat()
    } else {
        list(decks, false, true)
    };
    [
        r#"<section class="sd-folder" data-id=""#,
        &id,
        r#"" data-name=""#,
        &esc(&folder.name),
        r#"""#,
        if first { " data-first" } else { "" },
        if last { " data-last" } else { "" },
        r#"><div class="sd-bar"><button type="button" class="sd-turn" data-act="toggle" aria-expanded=""#,
        if folder.collapsed { "false" } else { "true" },
        r#"" aria-controls="deck-folder-"#,
        &id,
        r#"" data-expand=""#,
        &expand,
        r#"" data-collapse=""#,
        &collapse,
        r#"" aria-label=""#,
        if folder.collapsed { &expand } else { &collapse },
        r#"">"#,
        &markup(Icon::ChevronDown, "h-4 w-4"),
        r#"</button><div><h3 dir="auto">"#,
        &esc(&folder.name),
        "</h3><span>",
        &esc(&counts),
        "</span></div>",
        &review,
        r#"<button type="button" class="sd-turn" data-act="folder" aria-haspopup="menu" aria-expanded="false" aria-label=""#,
        &toggle("folder-menu", "Options for {{name}}"),
        r#"">"#,
        &markup(Icon::MoreHorizontal, "h-4 w-4"),
        r#"</button></div><div id="deck-folder-"#,
        &id,
        r#"""#,
        if folder.collapsed { " hidden" } else { "" },
        ">",
        &body,
        "</div></section>",
    ]
    .concat()
}

/// Everything under the reminders: what `/api/rs/study-decks` draws again after a change.
fn shelves(mut all: Decks) -> String {
    let t = use_t("feed");
    let f = use_t("deck-folders");
    let co = use_t("deck-coeditors");
    let mut out = String::new();
    if !(all.mine.is_empty() && all.folders.is_empty() && all.shared.is_empty() && all.invitations.is_empty()) {
        out += &[r#"<section><div class="sd-title"><h2>"#, &esc(t.s("your-decks", "Your decks")), "</h2>"].concat();
        if !(all.mine.is_empty() && all.folders.is_empty()) {
            out += &button(
                Variant::Default,
                Size::Sm,
                "new-folder",
                &[&markup(Icon::FolderPlus, "h-4 w-4"), " ", &esc(f.s("new-folder", "New folder"))].concat(),
            );
        }
        out += "</div>";
        for invitation in &all.invitations {
            out += &[
                r#"<div class="sd-invite" data-invite=""#,
                &esc(&invitation.deck_id),
                r#""><p><bdi dir="auto">"#,
                &esc(invitation.owner.name.as_deref().unwrap_or_default()),
                "</bdi> ",
                &esc(co.s("invited-you", "invited you to edit")),
                r#" <bdi dir="auto">"#,
                &esc(&invitation.title),
                "</bdi></p><div>",
                &button(Variant::Default, Size::Default, "decline", &esc(co.s("decline", "Decline"))),
                &button(Variant::Primary, Size::Default, "accept", &esc(co.s("accept", "Accept"))),
                "</div></div>",
            ]
            .concat();
        }
        all.folders.sort_by_key(|f| f.position);
        let count = all.folders.len();
        for (at, one) in all.folders.iter().enumerate() {
            let inside: Vec<&Deck> =
                all.mine.iter().filter(|d| d.folder_id.as_deref() == Some(one.id.as_str())).collect();
            out += &folder(one, &inside, at == 0, at + 1 == count);
        }
        let loose: Vec<&Deck> = all
            .mine
            .iter()
            .filter(|d| !all.folders.iter().any(|f| d.folder_id.as_deref() == Some(f.id.as_str())))
            .collect();
        if !loose.is_empty() {
            if count > 0 {
                out += &[r#"<h3 class="sd-sub">"#, &esc(f.s("no-folder", "No folder")), "</h3>"].concat();
            }
            out += &list(&loose, false, true);
        }
        if !all.shared.is_empty() {
            out += &[r#"<h3 class="sd-sub">"#, &esc(co.s("shared-with-you", "Shared with you")), "</h3>"].concat();
            out += &list(&all.shared.iter().collect::<Vec<_>>(), true, false);
        }
        out += "</section>";
    }
    out += &[
        r#"<section class="sd-public"><div class="sd-title"><h2>"#,
        &esc(t.s("public-decks", "Public decks")),
        "</h2></div>",
    ]
    .concat();
    if all.popular.is_empty() {
        out +=
            &[r#"<div class="st-empty"><h3>"#, &esc(t.s("no-public-decks", "No public decks yet")), "</h3>"].concat();
        if all.signed_in {
            out += &button(
                Variant::Default,
                Size::Default,
                "new",
                &[&markup(Icon::Plus, "h-4 w-4"), " ", &esc(t.s("new-deck", "New deck"))].concat(),
            );
        }
        out += "</div>";
    } else {
        out += &list(&all.popular.iter().collect::<Vec<_>>(), true, false);
    }
    out + "</section>"
}

/// A new deck. Open from the start for a member who has none: it is the only thing to do.
fn form(open: bool) -> String {
    let t = use_t("feed");
    let field = |name: &str, max: &str, label: &str, hint: &str| {
        [
            r#"<input name=""#,
            name,
            r#"" maxlength=""#,
            max,
            r#"" autocomplete="off" aria-label=""#,
            &esc(label),
            r#"" placeholder=""#,
            &esc(hint),
            r#"" class=""#,
            FIELD,
            r#"">"#,
        ]
        .concat()
    };
    let public = esc(t.s("public", "Public"));
    let private = esc(t.s("private", "Private"));
    [
        r#"<form class="sd-form" id="study-new""#,
        if open { "" } else { " hidden" },
        r#" aria-labelledby="study-new-title" data-failed=""#,
        &esc(t.s("could-not-create", "Could not create")),
        r#""><div class="sd-title"><h2 id="study-new-title">"#,
        &esc(t.s("new-deck", "New deck")),
        r#"</h2><button type="button" class="sd-turn" data-act="close" aria-label=""#,
        &esc(t.s("close", "Close")),
        r#"">"#,
        &markup(Icon::X, "h-4 w-4"),
        "</button></div>",
        &field("title", "100", t.s("field-deck-title", "Deck title"), t.s("deck-title-placeholder", "Deck title")),
        &field(
            "description",
            "500",
            t.s("field-deck-description", "Deck description"),
            t.s("description-placeholder", "Description (optional)"),
        ),
        r#"<label class="sd-ai" for="flashcards-generate-topic">"#,
        &markup(Icon::Sparkles, "h-4 w-4"),
        " ",
        &esc(t.s("ai-tutor-label", "AI tutor — auto-generate cards")),
        r#"</label><input id="flashcards-generate-topic" name="topic" maxlength="200" autocomplete="off" placeholder=""#,
        &esc(t.s("generate-topic-placeholder", "Topic, e.g.'French Revolution causes'(optional)")),
        r#"" class=""#,
        FIELD,
        r#""><div class="sd-send"><button type="button" class="sd-who" data-act="who" data-public=""#,
        &public,
        r#"" data-private=""#,
        &private,
        r#""><span data-icon="lock">"#,
        &markup(Icon::Lock, "h-4 w-4"),
        r#"</span><span data-icon="globe" hidden>"#,
        &markup(Icon::Globe, "h-4 w-4"),
        "</span><span data-word>",
        &private,
        r#"</span></button><p role="alert" data-error></p><button type="submit" data-slot="button" disabled class=""#,
        crate::ui::button::PRIMARY,
        r#"">"#,
        &esc(t.s("create-deck", "Create deck")),
        "</button></div></form>",
    ]
    .concat()
}

pub(super) fn asks(address: &Address) -> Vec<String> {
    vec![match zone_of(address) {
        Some(zone) => ["/api/study/decks?tz=", &segment(zone)].concat(),
        None => "/api/study/decks".to_owned(),
    }]
}

pub(super) fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/study/reminders".to_owned()]
}

fn words() -> String {
    let t = use_t("deck-folders");
    let attr = |name: &str, key: &str, english: &'static str| {
        [" data-", name, r#"=""#, &esc(t.s(key, english)), r#"""#].concat()
    };
    [
        attr("new-title", "new-folder-title", "New folder"),
        attr("name", "folder-name-label", "Folder name"),
        attr("create", "create-folder", "Create folder"),
        attr("invalid", "folder-name-invalid", "Use 1 to 40 characters"),
        attr("too-many", "too-many-folders", "You can have up to 30 folders"),
        attr("taken", "name-taken", "You already have a folder with that name"),
        attr("failed", "folder-failed", "Could not change the folder"),
        attr("move-failed", "move-failed", "Could not move the deck"),
        attr("move-label", "move-to-folder", "Move to folder"),
        attr("no-folder", "no-folder", "No folder"),
        attr("new-item", "new-folder-item", "New folder…"),
        attr("options", "folder-options", "Folder options"),
        attr("rename", "rename-folder", "Rename"),
        attr("rename-title", "rename-folder-title", "Rename folder"),
        attr("up", "move-folder-up", "Move up"),
        attr("down", "move-folder-down", "Move down"),
        attr("delete", "delete-folder", "Delete"),
        attr("delete-title", "delete-folder-title", "Delete {{name}}?"),
        attr("delete-body", "delete-folder-body", "Delete the folder; its decks move to No folder."),
        [
            r#" data-answer-failed=""#,
            &esc(use_t("deck-coeditors").s("answer-failed", "Could not answer the invitation")),
            r#"""#,
        ]
        .concat(),
    ]
    .concat()
}

/// The pile the page stands on: what is due today, larger than anything else and as wide as the page.
fn hero(all: &Decks) -> String {
    let due = all.review_all_count.max(0);
    // A member with no deck yet has nothing to be told about what is due.
    if due == 0 && all.mine.is_empty() {
        return String::new();
    }
    let words = if due > 0 {
        use_t("study-queue").count(
            "review-all-due",
            "Review all · {{count}} due",
            "Review all · {{count}} due",
            due as usize,
        )
    } else {
        use_t("study-queue").s("empty-title", "Nothing due. Come back tomorrow.").into()
    };
    let arrow = if due > 0 { &*markup(Icon::ArrowRight, "rtl:-scale-x-100") } else { "" };
    let figure = number(due);
    let inside = ["<b", &wide(&figure), ">", &figure, "</b><span>", &esc(&words), arrow, "</span>"].concat();
    let top = if due > 0 {
        [r#"<a class="sd-top" href=""#, &esc(&localized("/study/review")), r#"">"#, &inside, "</a>"].concat()
    } else {
        [r#"<div class="sd-top">"#, &inside, "</div>"].concat()
    };
    [r#"<div class="sd-pile""#, if due > 0 { " data-due" } else { "" }, "><i></i><i></i><i></i>", &top, "</div>"]
        .concat()
}

fn inside(answers: &Answers) -> Option<String> {
    let all: Decks = answers.found(0)?;
    Some(shelves(all))
}

pub(super) fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let html = inside(answers)?;
    let hero = hero(&answers.found(0)?);
    drawn(view! { <div inner_html=[hero, html].concat()></div> })
}

pub(super) fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let title = t.s("flashcards-title", "Flashcards");
    let member = signed_in();
    let mut start = false;
    let body = if early() {
        view! { <Waiting count=5 class="st-body sd-wait" height="12rem" /> }.into_any()
    } else {
        let all: Decks = answers.found(0)?;
        let paced = all.paced;
        let mut top = String::new();
        if member {
            start =
                all.mine.is_empty() && all.folders.is_empty() && all.shared.is_empty() && all.invitations.is_empty();
            top += &[r#"<div class="sd-hero">"#, &hero(&all), "</div>"].concat();
            top += &form(start);
            top += &reminders(answers.found(1));
        }
        let shelves = [r#"<div class="sd-shelves">"#, &shelves(all), "</div>"].concat();
        let attrs = words();
        let html = [
            r#"<div class="st-body" data-study="decks""#,
            if paced { " data-paced" } else { "" },
            &attrs,
            ">",
            &top,
            &shelves,
            "</div>",
        ]
        .concat();
        view! { <div inner_html=html></div> }.into_any()
    };
    let new = if member {
        [
            r#"<button type="button" data-slot="button" data-act="new" aria-expanded=""#,
            if start { "true" } else { "false" },
            r#"" aria-controls="study-new" class=""#,
            crate::ui::button::PRIMARY,
            r#"">"#,
            &markup(Icon::Plus, "h-4 w-4"),
            r#"<span class="st-word">"#,
            &esc(t.s("new-deck", "New deck")),
            "</span></button>",
        ]
        .concat()
    } else {
        String::new()
    };
    drawn(page("sd-page", "/study", title, new, body))
}

// ─── The ranking ────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Market {
    decks: Vec<Listed>,
    signed_in: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    title: String,
    description: Option<String>,
    card_count: i64,
    user: Person,
    is_own: bool,
    already_cloned: bool,
    #[serde(default)]
    editor_count: usize,
    preview: Option<Preview>,
    rating: Rating,
    #[serde(default)]
    copy_count: usize,
}

#[derive(Deserialize)]
struct Preview {
    image: Picture,
}

#[derive(Deserialize)]
struct Picture {
    url: String,
    alt: Option<String>,
}

#[derive(Deserialize)]
struct Rating {
    count: usize,
    average: Option<f64>,
}

fn sort_of(address: &Address) -> &'static str {
    match address.query("sort") {
        Some("rated") => "rated",
        Some("copied") => "copied",
        _ => "cards",
    }
}

fn ranked(sort: &str, decks: Vec<Listed>) -> String {
    let t = use_t("feed");
    if decks.is_empty() {
        return [
            r#"<div class="st-empty"><h2>"#,
            &esc(t.s("deck-empty-title", "No public decks found")),
            "</h2><p>",
            &esc(t.s("deck-empty-desc", "Try a different search, or publish one of your own decks.")),
            "</p></div>",
        ]
        .concat();
    }
    let r = use_t("deck-ratings");
    let lang = Locale::current().code;
    let mut out = [
        r#"<ol class="sm-rank" role="tabpanel" id="deck-sort-panel-"#,
        sort,
        r#"" aria-labelledby="deck-sort-tab-"#,
        sort,
        r#"">"#,
    ]
    .concat();
    let worth = |d: &Listed| match sort {
        "rated" => d.rating.average.unwrap_or(0.0),
        "copied" => d.copy_count as f64,
        _ => d.card_count as f64,
    };
    let most = worth(&decks[0]).max(1.0);
    for (at, d) in decks.iter().enumerate() {
        // The figure is as large as what it says, beside the first one's.
        let size = ((worth(d) / most).clamp(0.0, 1.0).sqrt() * 100.0).round() as i64;
        let average = d.rating.average.map(|a| study::tenth(lang, a));
        // Hidden from readers: the line beside it says each figure with its unit, and the tab says which this is.
        let big = match sort {
            "rated" => average.clone().unwrap_or_else(|| "–".to_owned()),
            "copied" => number(d.copy_count as i64),
            _ => number(d.card_count),
        };
        let mut meta = esc(&t.count("deck-card-count", "{{n}} card", "{{n}} cards", d.card_count.max(0) as usize))
            .replace("{{n}}", &number(d.card_count));
        let by = d
            .user
            .name
            .as_deref()
            .filter(|n| !n.is_empty())
            .map(str::to_owned)
            .or_else(|| d.user.handle.as_deref().filter(|h| !h.is_empty()).map(|h| ["@", h].concat()));
        if let Some(by) = by {
            meta += &[" · ", &esc(t.s("deck-by", "by")), " <bdi>", &esc(&by), "</bdi>"].concat();
        }
        if d.editor_count > 0 {
            meta += " ";
            meta += &esc(&use_t("deck-coeditors").count(
                "deck-with-editors",
                "with {{count}} editor",
                "with {{count}} editors",
                d.editor_count,
            ));
        }
        let mut rated = match average {
            None => r.s("rating-none", "Not enough ratings yet").to_owned(),
            Some(average) => r
                .count(
                    "rating-average",
                    "{{average}} out of 5 from {{count}} rating",
                    "{{average}} out of 5 from {{count}} ratings",
                    d.rating.count,
                )
                .replace("{{average}}", &average),
        };
        if d.copy_count > 0 {
            rated += " · ";
            rated += &r.count("copies", "{{count}} copy", "{{count}} copies", d.copy_count);
        }
        let picture = d.preview.as_ref().map(|p| {
            [
                r#"<div><button type="button" class="sm-pic" data-act="picture" aria-haspopup="dialog"><img src=""#,
                &esc(&p.image.url),
                r#"" alt=""#,
                &esc(p.image.alt.as_deref().unwrap_or_default()),
                r#"" loading=""#,
                if at < 3 { "eager" } else { "lazy" },
                r#"" decoding="async"></button></div>"#,
            ]
            .concat()
        });
        let act = if d.is_own {
            [r#"<span class="sm-own">"#, &esc(t.s("deck-your-deck", "Your deck")), "</span>"].concat()
        } else {
            let added = [markup(Icon::Check, "h-4 w-4").as_str(), " ", &esc(t.s("deck-added", "Added"))].concat();
            if d.already_cloned {
                [r#"<span class="sm-added">"#, &added, "</span>"].concat()
            } else {
                [
                    r#"<button type="button" data-slot="button" data-act="clone" data-id=""#,
                    &esc(&d.id),
                    r#"" class=""#,
                    crate::ui::button::DEFAULT,
                    r#"">"#,
                    &markup(Icon::Plus, "h-4 w-4"),
                    " ",
                    &esc(t.s("deck-add", "Add to my decks")),
                    r#"</button><template>"#,
                    &added,
                    "</template>",
                ]
                .concat()
            }
        };
        out += &[
            r#"<li style="--s:"#,
            &size.to_string(),
            r#""><p class="sm-figure" aria-hidden="true"><b"#,
            &wide(&big),
            ">",
            &big,
            r#"</b></p><div class="sm-words"><a href=""#,
            &esc(&localized(&["/study/", &segment(&d.id)].concat())),
            r#""><h2 dir="auto">"#,
            &esc(&d.title),
            "</h2></a>",
            &picture.unwrap_or_default(),
            &d.description
                .as_deref()
                .filter(|x| !x.is_empty())
                .map_or_else(String::new, |x| [r#"<p class="sm-about" dir="auto">"#, &esc(x), "</p>"].concat()),
            "<p>",
            &meta,
            "</p><p>",
            &esc(&rated),
            r#"</p><div class="sm-act">"#,
            &act,
            "</div></div></li>",
        ]
        .concat();
    }
    out + "</ol>"
}

fn marketplace(sort: &str, q: &str) -> String {
    ["/api/study/marketplace?q=", &segment(q), "&sort=", sort].concat()
}

pub(super) fn browse_asks(address: &Address) -> Vec<String> {
    vec![marketplace(sort_of(address), "")]
}

/// `/api/rs/study-market?q=&sort=`: the ranking again, for a search or another order.
pub(super) fn market_asks(address: &Address) -> Vec<String> {
    let q: String = address.query("q").unwrap_or_default().chars().take(100).collect();
    vec![marketplace(sort_of(address), &q)]
}

pub(super) fn market(address: &Address, answers: &Answers) -> Option<Drawn> {
    let found: Market = answers.found(0)?;
    let html = ranked(sort_of(address), found.decks);
    drawn(view! { <div inner_html=html></div> })
}

pub(super) fn browse(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let r = use_t("deck-ratings");
    let title = t.s("deck-marketplace", "Browse decks");
    let sort = sort_of(address);
    let body = if early() {
        view! { <Waiting count=5 class="sm-wait" height="9rem" /> }.into_any()
    } else {
        let found: Market = answers.found(0)?;
        let orders: String = [
            ("cards", r.s("sort-cards", "Most cards")),
            ("rated", r.s("sort-rated", "Best rated")),
            ("copied", r.s("sort-copied", "Most copied")),
        ]
        .into_iter()
        .map(|(id, label)| {
            let query = if id == "cards" { String::new() } else { ["?sort=", id].concat() };
            [
                r#"<a role="tab" id="deck-sort-tab-"#,
                id,
                r#"" data-sort=""#,
                id,
                r#"" aria-selected=""#,
                if id == sort { "true" } else { r#"false" tabindex="-1"# },
                r#"" href=""#,
                &esc(&localized(&["/study/browse", &query].concat())),
                r#"">"#,
                &esc(label),
                "</a>",
            ]
            .concat()
        })
        .collect();
        let html = [
            r#"<div class="st-body" data-study="browse" data-signed=""#,
            if found.signed_in { "1" } else { "" },
            r#"" data-signin=""#,
            &esc(t.s("deck-clone-signin", "Sign in to add decks.")),
            r#"" data-added=""#,
            &esc(t.s("deck-clone-added", "Added to your decks.")),
            r#"" data-failed=""#,
            &esc(t.s("deck-clone-failed", "Could not add deck.")),
            r#""><div class="sm-bar"><label class="sm-search">"#,
            &markup(Icon::Search, ""),
            r#"<input type="search" data-search autocomplete="off" maxlength="100" placeholder=""#,
            &esc(t.s("deck-search-placeholder", "Search public decks…")),
            r#"" aria-label=""#,
            &esc(t.s("deck-search-label", "Search public decks")),
            r#""></label><div class="sm-orders" role="tablist" aria-label=""#,
            &esc(r.s("sort-label", "Order decks by")),
            r#"">"#,
            &orders,
            r#"</div></div><div data-ranking>"#,
            &ranked(sort, found.decks),
            "</div></div>",
        ]
        .concat();
        view! { <div inner_html=html></div> }.into_any()
    };
    drawn(page("sm-page", "/study/browse", title, String::new(), body))
}

// ─── The year ───────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Stats {
    today: String,
    since: Option<String>,
    days: Vec<Count>,
    streak: Streak,
    forecast: Vec<Count>,
    retention: Retention,
    decks: Vec<DeckRow>,
}

#[derive(Deserialize)]
struct Count {
    date: String,
    count: i64,
}

#[derive(Deserialize)]
struct Streak {
    current: usize,
    longest: usize,
}

#[derive(Deserialize)]
struct Retention {
    young: Rate,
    mature: Rate,
}

#[derive(Deserialize)]
struct Rate {
    rate: Option<f64>,
    samples: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeckRow {
    id: String,
    title: String,
    cards: i64,
    new_cards: i64,
    learning: i64,
    young: i64,
    mature: i64,
    due_today: i64,
    last_studied: Option<String>,
}

fn deck_of(address: &Address) -> Option<&str> {
    address.query("deck").filter(|d| !d.is_empty() && d.len() <= 64)
}

fn zone_of(address: &Address) -> Option<&str> {
    address.query("tz").filter(|z| !z.is_empty() && z.len() <= 64)
}

fn stats_ask(address: &Address) -> String {
    let mut ask = "/api/study/stats?".to_owned();
    if let Some(deck) = deck_of(address) {
        ask += &["deckId=", &segment(deck), "&"].concat();
    }
    if let Some(zone) = zone_of(address) {
        ask += &["tz=", &segment(zone)].concat();
    }
    ask
}

pub(super) fn stats_asks(address: &Address) -> Vec<String> {
    vec![stats_ask(address), "/api/study/reminders".to_owned()]
}

fn figure_of(label: &str, value: &str) -> String {
    ["<div><dt>", &esc(label), "</dt><dd>", value, "</dd></div>"].concat()
}

/// The year with its meta row, and what stands under the reminder: the month ahead, retention and the decks.
fn year_and_rest(stats: Stats, chosen: Option<&str>) -> (String, String) {
    let t = use_t("study-stats");
    let lang = Locale::current().code;
    let since = match &stats.since {
        Some(since) => isolated(&t.with("history-since", "History since {{date}}", &[("date", &apart(medium(since)))])),
        None => esc(t.s("history-none", "No reviews recorded yet")),
    };
    let mut out = [r#"<div class="ss-meta"><p>"#, &since, "</p>"].concat();
    if !stats.decks.is_empty() || chosen.is_some() {
        let mut options = [r#"<option value="">"#, &esc(t.s("all-decks", "All decks")), "</option>"].concat();
        for d in &stats.decks {
            let selected = if chosen == Some(d.id.as_str()) { r#"" selected=""# } else { "" };
            options += &[r#"<option value=""#, &esc(&d.id), selected, r#"">"#, &esc(&d.title), "</option>"].concat();
        }
        out += &[
            r#"<select data-slot="select" data-deck aria-label=""#,
            &esc(t.s("deck-filter", "Deck")),
            r#"">"#,
            &options,
            "</select>",
        ]
        .concat();
    }
    out += "</div>";
    if stats.since.is_none() && stats.decks.is_empty() {
        out += &[
            r#"<div class="ss-none"><div class="ss-ghost" aria-hidden="true">"#,
            &study::wheel(&Heat::empty(&stats.today), week_start(lang), &[], rtl()),
            r#"</div><div class="ss-say"><h2>"#,
            &esc(t.s("empty-title", "Nothing to show yet")),
            "</h2><p>",
            &esc(t.s("empty-description", "Review some cards and your statistics appear here.")),
            r#"</p><a data-slot="button" class=""#,
            crate::ui::button::PRIMARY,
            r#"" href=""#,
            &esc(&localized("/study")),
            r#"">"#,
            &esc(t.s("empty-action", "Go to decks")),
            "</a></div></div>",
        ]
        .concat();
        return (out, String::new());
    }

    let counts: Vec<(&str, i64)> = stats.days.iter().map(|d| (d.date.as_str(), d.count)).collect();
    let heat = Heat::filled(&stats.today, &counts);
    let first = week_start(lang);
    let today = heat.counts.last().copied().unwrap_or(0);
    let week = heat.since_week_start(first);
    let label = t.s("heatmap-label", "Reviews per day, last 365 days");
    let total: i64 = heat.counts.iter().sum();
    let (busiest, max) = heat.busiest();
    let summary = if max > 0 {
        t.count(
            "heatmap-summary",
            "{{label}}: {{total}} in {{days}} day. Busiest day {{date}} with {{max}}.",
            "{{label}}: {{total}} in {{days}} days. Busiest day {{date}} with {{max}}.",
            heat.counts.len(),
        )
        .replace("{{label}}", label)
        .replace("{{total}}", &number(total))
        .replace("{{days}}", &heat.counts.len().to_string())
        .replace("{{date}}", &medium(&heat.date(busiest)))
        .replace("{{max}}", &number(max))
    } else {
        t.count(
            "heatmap-summary-empty",
            "{{label}}: nothing in {{days}} day.",
            "{{label}}: nothing in {{days}} days.",
            heat.counts.len(),
        )
        .replace("{{label}}", label)
        .replace("{{days}}", &heat.counts.len().to_string())
    };
    let days = |n: usize| esc(&t.count("streak-days", "{{count}} day", "{{count}} days", n));
    let names: Vec<String> = (0..heat.counts.len())
        .map(|i| [medium(&heat.date(i)).as_str(), ": ", &number(heat.counts[i])].concat())
        .collect();
    let mut table = [
        r#"<div class="sr-only"><table><caption>"#,
        &esc(label),
        r#"</caption><thead><tr><th scope="col">"#,
        &esc(t.s("table-date", "Date")),
        r#"</th><th scope="col">"#,
        &esc(t.s("table-count", "Count")),
        "</th></tr></thead><tbody>",
    ]
    .concat();
    for i in 0..heat.counts.len() {
        table +=
            &[r#"<tr><th scope="row">"#, &medium(&heat.date(i)), "</th><td>", &number(heat.counts[i]), "</td></tr>"]
                .concat();
    }
    table += "</tbody></table></div>";
    out += &[
        r#"<section class="ss-year" aria-labelledby="stats-reviews"><h2 id="stats-reviews">"#,
        &esc(t.s("reviews-heading", "Reviews")),
        r#"</h2><figure><figcaption class="sr-only">"#,
        &esc(&summary),
        "</figcaption>",
        &study::wheel(&heat, first, &names, rtl()),
        r#"<p class="ss-streak" aria-hidden="true"><b>"#,
        &number(stats.streak.current as i64),
        "</b><span>",
        &esc(t.s("streak-current", "Current streak")),
        "</span></p></figure>",
        &table,
        r#"<dl class="ss-figures">"#,
        &figure_of(t.s("reviews-today", "Reviews today"), &number(today)),
        &figure_of(t.s("reviews-week", "Reviews this week"), &number(week)),
        &figure_of(t.s("streak-current", "Current streak"), &days(stats.streak.current)),
        &figure_of(t.s("streak-longest", "Longest streak"), &days(stats.streak.longest)),
        "</dl></section>",
    ]
    .concat();

    // The month ahead.
    let ahead = t.s("forecast-label", "Cards due per day, next 30 days");
    let sum: i64 = stats.forecast.iter().map(|f| f.count).sum();
    let top = stats.forecast.iter().map(|f| f.count).max().unwrap_or(0);
    let chart = t
        .s("chart-summary", "{{label}}: {{total}} in total, up to {{max}} in one bar.")
        .replace("{{label}}", ahead)
        .replace("{{total}}", &number(sum))
        .replace("{{max}}", &number(top));
    let short =
        |key: &str| Moment::read(&[key, "T12:00:00.000Z"].concat()).map_or_else(|| esc(key), |m| m.day(Day::Short));
    let mut bars = String::new();
    let mut rows = String::new();
    for f in &stats.forecast {
        let day = short(&f.date);
        let share = if top > 0 { f.count * 100 / top } else { 0 };
        bars += &[
            r#"<i style="--h:"#,
            &share.to_string(),
            r#"" title=""#,
            &day,
            ": ",
            &number(f.count),
            r#"""#,
            if f.count > 0 { "" } else { " data-none" },
            "></i>",
        ]
        .concat();
        rows += &[r#"<tr><th scope="row">"#, &day, "</th><td>", &number(f.count), "</td></tr>"].concat();
    }
    let ends = match (stats.forecast.first(), stats.forecast.last()) {
        (Some(a), Some(b)) => [
            r#"<div class="ss-ends" aria-hidden="true"><span>"#,
            &short(&a.date),
            "</span><span>",
            &short(&b.date),
            "</span></div>",
        ]
        .concat(),
        _ => String::new(),
    };
    let year = out;
    let mut out = [
        r#"<section class="ss-ahead" aria-labelledby="stats-forecast"><h2 id="stats-forecast">"#,
        &esc(t.s("forecast-heading", "Due in the next 30 days")),
        r#"</h2><p class="ss-sum" aria-hidden="true">"#,
        &number(sum),
        r#"</p><figure><figcaption class="sr-only">"#,
        &esc(&chart),
        r#"</figcaption><div class="ss-bars" aria-hidden="true">"#,
        &bars,
        "</div>",
        &ends,
        r#"<div class="sr-only"><table><caption>"#,
        &esc(ahead),
        r#"</caption><thead><tr><th scope="col">"#,
        &esc(t.s("table-day", "Day")),
        r#"</th><th scope="col">"#,
        &esc(t.s("table-value", "Value")),
        "</th></tr></thead><tbody>",
        &rows,
        r#"</tbody></table></div></figure><p class="ss-note">"#,
        &esc(t.s("forecast-note", "Overdue cards count on today.")),
        "</p></section>",
    ]
    .concat();

    // Retention: two linked rings.
    let ring = |label: &str, r: &Rate| {
        let value = match r.rate {
            None => esc(t.s("retention-too-few", "Not enough reviews yet")),
            Some(rate) => isolated(
                &t.count("retention-value", "{{rate}} of {{count}} review", "{{rate}} of {{count}} reviews", r.samples)
                    .replace("{{rate}}", &apart(study::percent(lang, rate))),
            ),
        };
        let filled = r.rate.map_or(0, |rate| (rate.clamp(0.0, 1.0) * 100.0).round() as i64);
        let big = r.rate.map_or_else(|| "–".to_owned(), |rate| study::percent(lang, rate));
        [
            r#"<div><div class="ss-ring" aria-hidden="true"><svg viewBox="0 0 120 120"><circle cx="60" cy="60" r="52"/><circle cx="60" cy="60" r="52" pathLength="100" stroke-dasharray=""#,
            &filled.to_string(),
            r#" 100"/></svg><b>"#,
            &big,
            "</b></div><dl><dt>",
            &esc(label),
            "</dt><dd>",
            &value,
            "</dd></dl></div>",
        ]
        .concat()
    };
    out += &[
        r#"<section class="ss-keep" aria-labelledby="stats-retention"><h2 id="stats-retention">"#,
        &esc(t.s("retention-heading", "Retention, last 30 days")),
        r#"</h2><div class="ss-rings">"#,
        &ring(t.s("retention-young", "Young cards (1 to 20 days)"), &stats.retention.young),
        &ring(t.s("retention-mature", "Mature cards (21 days or more)"), &stats.retention.mature),
        r#"</div><p class="ss-note">"#,
        &esc(t.s("retention-note", "Reviews not graded Again, on cards already scheduled at that age.")),
        "</p></section>",
    ]
    .concat();

    out += &[
        r#"<section class="ss-decks" aria-labelledby="stats-decks"><h2 id="stats-decks">"#,
        &esc(t.s("decks-heading", "Decks")),
        "</h2>",
    ]
    .concat();
    let listed: Vec<&DeckRow> = stats.decks.iter().filter(|d| chosen.is_none_or(|c| c == d.id)).collect();
    if listed.is_empty() {
        out += &["<p>", &esc(t.s("decks-none", "No decks to show.")), "</p></section>"].concat();
        return (year, out);
    }
    out += r#"<div class="ss-scroll" tabindex="0"><table><thead><tr>"#;
    let heads = [
        t.s("col-deck", "Deck"),
        t.s("col-cards", "Cards"),
        t.s("col-new", "New"),
        t.s("col-learning", "Learning"),
        t.s("col-young", "Young"),
        t.s("col-mature", "Mature"),
        t.s("col-due", "Due today"),
        t.s("col-last", "Last studied"),
    ];
    for head in heads {
        out += &[r#"<th scope="col">"#, &esc(head), "</th>"].concat();
    }
    out += "</tr></thead><tbody>";
    for d in listed {
        out += &[
            r#"<tr><th scope="row"><a href=""#,
            &esc(&localized(&["/study/", &segment(&d.id)].concat())),
            r#"" dir="auto">"#,
            &esc(&d.title),
            "</a></th>",
        ]
        .concat();
        for (n, label) in
            [d.cards, d.new_cards, d.learning, d.young, d.mature, d.due_today].into_iter().zip(&heads[1..])
        {
            out += &[r#"<td data-label=""#, &esc(label), r#"">"#, &number(n), "</td>"].concat();
        }
        let last = d.last_studied.as_deref().map_or_else(|| esc(t.s("never-studied", "Never")), medium);
        out += &[r#"<td data-label=""#, &esc(heads[7]), r#"">"#, &last, "</td></tr>"].concat();
    }
    (year, out + "</tbody></table></div></section>")
}

fn halves(stats: Stats, address: &Address, between: &str) -> String {
    let (year, rest) = year_and_rest(stats, deck_of(address));
    ["<div data-year>", &year, "</div>", between, "<div data-rest>", &rest, "</div>"].concat()
}

/// The first day of the week, as `Date#getUTCDay` numbers (`lib/locale-week.ts`).
fn week_start(lang: &str) -> u32 {
    match lang {
        "ar" | "fa" => 6,
        "en" | "hi" | "ja" | "zh" | "pt" | "he" | "ur" => 0,
        _ => 1,
    }
}

pub(super) fn stats_part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let html = halves(answers.found(0)?, address, "");
    drawn(view! { <div inner_html=html></div> })
}

pub(super) fn stats(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("study-stats");
    let title = t.s("title", "Study statistics");
    let body = if !signed_in() {
        let door = sign_in("/study/stats", t.s("signed-out-title", "Sign in to see your study statistics"));
        view! { <div inner_html=door></div> }.into_any()
    } else if early() {
        view! { <Waiting count=4 class="ss-wait" height="11rem" /> }.into_any()
    } else {
        let stats: Stats = answers.found(0)?;
        let html = [
            r#"<div class="st-body" data-study="stats">"#,
            &halves(stats, address, &reminders(answers.found(1))),
            "</div>",
        ]
        .concat();
        view! { <div inner_html=html></div> }.into_any()
    };
    let head = Head {
        title: "Study statistics | RMH Studios".to_owned(),
        description: "Your study statistics, with reviews a day for the last year and the cards due next month."
            .to_owned(),
        path: "/study/stats".to_owned(),
        hidden: true,
        ..Head::default()
    };
    drawn(page("ss-page", "/study/stats", title, String::new(), body)).map(|d| d.with_head(head))
}
