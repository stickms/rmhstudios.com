//! The short things an admin publishes: the question of the day (`AdminQotdPanel.tsx`), patch notes
//! (`AdminPatchNotes.tsx`, `AdminPatchNoteList.tsx`) and release notes (`AdminReleaseNotes.tsx`). Each page is the
//! form that writes one, with what is already out under it; an empty one says what will run in its place.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::pages::{Answers, Drawn};

/// `MAX_QOTD_LENGTH` of `lib/posts-plus/constants.ts`.
const QOTD_MAX: &str = "280";

// ── Question of the day ──

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Qotd {
    queue: Vec<Prompt>,
    recent: Vec<Prompt>,
    today: Today,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Prompt {
    id: String,
    text: String,
    day_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Today {
    day_key: String,
    text: String,
    source: String,
}

pub(crate) fn qotd_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/qotd".to_owned()])
}

pub(crate) fn qotd(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-posts-plus");
    let data: Option<Qotd> = answers.found(1);
    let failed = data.is_none().then(|| {
        let said = t.s("admin-load-failed", "Could not load the prompt queue");
        view! { <p class="dk-empty" role="alert">{said}</p> }
    });
    let day = data.as_ref().map(|d| d.today.day_key.clone()).unwrap_or_default();
    let running = data.as_ref().map(|d| {
        let builtin = (d.today.source == "builtin")
            .then(|| desk::badge(t.s("admin-builtin", "(built-in list - the queue is empty)"), Tone::Warn));
        view! {
            <section class="pb-today">
                <p class="dk-line">
                    <span class="pb-label">{t.s("admin-today", "Running today")}</span>
                    {builtin}
                </p>
                <p class="pb-shout" dir="auto">{d.today.text.clone()}</p>
            </section>
        }
    });
    let form = view! {
        <form class="dk-form" data-send="POST" data-to="/api/admin/qotd" data-said=t.s("admin-added", "Prompt added")>
            <label class="dk-field">
                <span>{t.s("admin-new", "New prompt")}</span>
                <textarea
                    name="text"
                    rows="2"
                    maxlength=QOTD_MAX
                    minlength="8"
                    required
                    dir="auto"
                    placeholder=t.s("admin-placeholder", "What is the best game you played this year?")
                ></textarea>
            </label>
            <div class="dk-form__row">
                <label class="dk-field">
                    <span>{t.s("admin-day", "Pin to a day (optional)")}</span>
                    <input type="date" name="dayKey" min=day />
                </label>
            </div>
            <button type="submit" class="dk-btn dk-btn--primary">{t.s("admin-add", "Add prompt")}</button>
        </form>
    };
    let lists = data.map(|d| {
        let queue = if d.queue.is_empty() {
            view! {
                <div class="dk-empty">
                    <p>{t.s("admin-queue-empty", "Nothing queued")}</p>
                    <p class="dk-note">{t.s("admin-queue-empty-hint", "The built-in rotation will run until you add a prompt.")}</p>
                </div>
            }
            .into_any()
        } else {
            let next = t.s("admin-next-free", "Next free day");
            let remove = t.s("admin-remove", "Remove prompt");
            let rows = d
                .queue
                .into_iter()
                .map(|row| {
                    let act = Act::new(remove, "DELETE", ["/api/admin/qotd/", &segment(&row.id)].concat())
                        .done("")
                        .view();
                    view! {
                        <li>
                            <span class="pb-day">{row.day_key.unwrap_or_else(|| next.to_owned())}</span>
                            <div class="dk-rows__what"><p dir="auto">{row.text}</p></div>
                            <span class="pb-named" title=remove>
                                {act}
                            </span>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        };
        let recent = (!d.recent.is_empty()).then(|| {
            let rows = d
                .recent
                .into_iter()
                .map(|row| {
                    view! {
                        <li>
                            <span class="pb-day">{row.day_key.unwrap_or_default()}</span>
                            <div class="dk-rows__what"><p class="dk-note" dir="auto">{row.text}</p></div>
                        </li>
                    }
                })
                .collect_view();
            desk::section(t.s("admin-recent", "Recently run"), view! { <ul class="dk-rows">{rows}</ul> })
        });
        view! { {desk::section(t.s("admin-queue", "Queue and scheduled"), queue)} {recent} }
    });
    let frame = Frame::of("/admin/qotd").title(t.s("admin-title", "Question of the day")).about(t.s(
        "admin-desc",
        "Prompts run oldest first, one per UTC day. With an empty queue the built-in list covers the day.",
    ));
    desk::page(address, answers, frame, view! { {failed} {running} {form} {lists} })
}

// ── Patch notes ──

#[derive(Deserialize, Default)]
struct Publishing {
    games: Vec<(String, String)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Notes {
    notes: Vec<Note>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct Note {
    id: String,
    version: String,
    title: String,
    body: String,
}

fn chosen(address: &Address) -> String {
    address.query("game").unwrap_or_default().chars().take(64).collect()
}

pub(crate) fn patch_asks(address: &Address) -> Vec<String> {
    let game = chosen(address);
    // With none named it is the catalogue's first, which the endpoint knows by this name.
    let game = if game.is_empty() { "_first".to_owned() } else { segment(&game) };
    let list = href(&format!("/api/arcade/patch-notes/admin/{game}"), &[("cursor", address.query("cursor"))]);
    desk::asks(["/api/admin/publishing".to_owned(), list])
}

pub(crate) fn patch(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-arcade");
    let u = use_t("game-updates");
    let asked = chosen(address);
    let publishing: Publishing = answers.found(1)?;
    let game = if asked.is_empty() {
        publishing.games.first().map(|g| g.0.clone()).unwrap_or_default()
    } else {
        asked.clone()
    };
    let pick = desk::select("game", &game, publishing.games.clone());
    let picker = desk::filters("/admin/patch-notes", Vec::new(), desk::field(t.s("admin-game", "Game"), pick));
    let form = view! {
        <form
            class="dk-form"
            data-send="POST"
            data-to="/api/arcade/patch-notes"
            data-said=t.s("admin-published", "Patch note published")
        >
            <input type="hidden" name="gameId" value=game.clone() />
            <label class="dk-field">
                <span>{t.s("field-patch-version", "Version")}</span>
                <input name="version" maxlength="32" required placeholder=t.s("admin-version", "Version, e.g. 2026-10-12") />
            </label>
            <label class="dk-field">
                <span>{t.s("field-patch-headline", "Headline")}</span>
                <input name="title" maxlength="120" required dir="auto" placeholder=t.s("admin-note-title", "Headline") />
            </label>
            <label class="dk-field">
                <span>{t.s("field-patch-body", "What changed")}</span>
                <textarea name="body" rows="5" maxlength="1000" required dir="auto" placeholder=t.s("admin-body", "What changed (short)")></textarea>
            </label>
            <button type="submit" class="dk-btn dk-btn--primary">{t.s("admin-publish", "Publish")}</button>
        </form>
    };
    let list = match answers.found::<Notes>(2) {
        None => desk::empty(u.s("admin-none-listed", "No notes to list for this game")),
        Some(of) if of.notes.is_empty() => desk::empty(u.s("admin-none", "No patch notes yet")),
        Some(of) => note_list(address, &game, of),
    };
    let frame = Frame::of("/admin/patch-notes").title(t.s("admin-title", "Patch notes"));
    let body = view! { {picker} {form} {desk::section(u.s("admin-existing", "Published notes"), list)} };
    desk::page(address, answers, frame, body)
}

fn note_list(address: &Address, game: &str, of: Notes) -> AnyView {
    let u = use_t("game-updates");
    let editing = address.query("edit").map(str::to_owned);
    let cursor = address.query("cursor");
    let here = |edit: Option<&str>| {
        localized(&href("/admin/patch-notes", &[("game", Some(game)), ("cursor", cursor), ("edit", edit)]))
    };
    let rows = of
        .notes
        .into_iter()
        .map(|n| {
            let api = ["/api/arcade/patch-notes/", &segment(&n.id)].concat();
            if editing.as_deref() == Some(&n.id) {
                let gone = here(None);
                return view! {
                    <li>
                        <form class="dk-form pb-wide" data-send="PATCH" data-to=api data-then=["go:", &gone].concat() data-said=u.s("admin-saved", "Patch note saved")>
                            <input name="title" maxlength="120" required dir="auto" value=n.title aria-label=u.s("admin-note-title", "Headline") />
                            <textarea name="body" rows="5" maxlength="1000" required dir="auto" aria-label=u.s("admin-body", "What changed") prop:value=n.body.clone()>{n.body.clone()}</textarea>
                            <span class="dk-rows__do">
                                <button type="submit" class="dk-btn dk-btn--primary">{u.s("admin-save", "Save")}</button>
                                <a class="dk-btn dk-btn--quiet" href=gone.clone()>{u.s("admin-cancel", "Cancel")}</a>
                            </span>
                        </form>
                    </li>
                }
                .into_any();
            }
            let delete = Act::new(u.s("admin-delete", "Delete"), "DELETE", api)
                .ask(
                    u.s("admin-delete-title", "Delete this patch note?"),
                    u.with(
                        "admin-delete-body",
                        "Version {{version}} disappears from the updates page. Players keep any notification they have.",
                        &[("version", &n.version)],
                    ),
                )
                .danger()
                .done("")
                .view();
            let edit = here(Some(&n.id));
            view! {
                <li>
                    <div class="dk-rows__what">
                        <p class="pb-head" dir="auto">{n.title}</p>
                        <p class="dk-note">{n.version}</p>
                        <p class="pb-body" dir="auto">{n.body}</p>
                    </div>
                    <span class="dk-rows__do">
                        <a class="dk-btn" href=edit>{u.s("admin-edit", "Edit")}</a>
                        {delete}
                    </span>
                </li>
            }
            .into_any()
        })
        .collect_view();
    let older = of.next_cursor.map(|next| {
        let to = localized(&href("/admin/patch-notes", &[("game", Some(game)), ("cursor", Some(&next))]));
        view! { <a class="dk-btn" href=to>{u.s("load-more", "Load more")}</a> }
    });
    view! { <ul class="dk-rows">{rows}</ul> {older} }.into_any()
}

// ── Release notes ──

#[derive(Deserialize)]
struct Releases {
    notes: Vec<Release>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Release {
    id: String,
    version: String,
    title: String,
    body: String,
    published_at: Option<String>,
}

pub(crate) fn release_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/release-notes".to_owned()])
}

/// `parseNoteBody` of `lib/developer/release-notes.ts`: bullets and paragraphs, never HTML.
fn note_body(body: &str) -> AnyView {
    let lines = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| match line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            Some(rest) => view! { <p class="pb-li" dir="auto">{rest.to_owned()}</p> }.into_any(),
            None => view! { <p dir="auto">{line.to_owned()}</p> }.into_any(),
        })
        .collect_view();
    view! { <div class="pb-body">{lines}</div> }.into_any()
}

pub(crate) fn release(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-devplatform");
    let notes = answers.found::<Releases>(1);
    let pasted = t.s("admin-pasteTitle", "Merged pull requests");
    let draft_form = view! {
        <section class="dk-form" data-release-draft="" data-failed=t.s("admin-draftFailed", "Drafting failed")>
            <h2>{pasted}</h2>
            <textarea
                data-prs=""
                rows="6"
                maxlength="12000"
                dir="auto"
                aria-label=pasted
                placeholder=t.s("admin-pastePlaceholder", "Paste PR titles and descriptions, one per line or block")
            ></textarea>
            <button type="button" class="dk-btn" data-draft="" disabled>
                {icon(Icon::Sparkles, "size-4")}
                {t.s("admin-draft", "Draft with AI")}
            </button>
        </section>
    };
    let save = |label: &'static str, publish: bool, primary: bool| {
        let act = Act::post(label, "/api/admin/release-notes")
            .body(json!({ "publish": publish }))
            .failed(t.s("admin-saveFailed", "Could not save the note"))
            .done("")
            .off(true)
            .view();
        view! { <span class=if primary { "pb-primary" } else { "pb-plain" }>{act}</span> }
    };
    let note_form = view! {
        <section class="dk-form" data-fields="" data-needs="version,title,body">
            <h2>{t.s("admin-editTitle", "Release note")}</h2>
            <div class="dk-form__row">
                <input name="version" maxlength="40" aria-label=t.s("admin-version", "Version") placeholder=t.s("admin-version", "Version") />
                <input name="title" maxlength="160" dir="auto" aria-label=t.s("admin-title", "Title") placeholder=t.s("admin-title", "Title") />
            </div>
            <textarea
                name="body"
                rows="8"
                maxlength="8000"
                dir="auto"
                aria-label=t.s("admin-body", "Body")
                placeholder=t.s("admin-bodyPlaceholder", "Body (one bullet per line, starting with -)")
            ></textarea>
            <span class="dk-rows__do">
                {save(t.s("admin-saveDraft", "Save draft"), false, false)}
                {save(t.s("admin-publish", "Publish"), true, true)}
            </span>
        </section>
    };
    let list = match notes {
        None => desk::trouble(),
        Some(of) if of.notes.is_empty() => desk::empty(
            use_t("admin")
                .s("pub-release-empty", "No release notes yet. Paste the merged work above and draft the first one."),
        ),
        Some(of) => {
            let rows = of
                .notes
                .into_iter()
                .map(|n| {
                    let api = ["/api/admin/release-notes/", &segment(&n.id)].concat();
                    let live = n.published_at.is_some();
                    let badge = if live {
                        desk::badge(t.s("admin-live", "Live"), Tone::Good)
                    } else {
                        desk::badge(t.s("admin-draftLabel", "Draft"), Tone::Plain)
                    };
                    let toggle = Act::new(
                        if live { t.s("admin-unpublish", "Unpublish") } else { t.s("admin-publish", "Publish") },
                        "PATCH",
                        api.clone(),
                    )
                    .body(json!({ "publish": !live }))
                    .done("")
                    .view();
                    let delete = Act::new(t.s("admin-delete", "Delete note"), "DELETE", api).danger().done("").view();
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <p class="dk-line"><b class="pb-head" dir="auto">{format!("{} · {}", n.version, n.title)}</b>{badge}</p>
                                {note_body(&n.body)}
                            </div>
                            <span class="dk-rows__do">{toggle} {delete}</span>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    let frame = Frame::of("/admin/release-notes").title("Release notes");
    desk::page(address, answers, frame, view! { {draft_form} {note_form} {list} })
}
