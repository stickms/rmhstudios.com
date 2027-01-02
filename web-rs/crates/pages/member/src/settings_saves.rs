//! /settings/cloud-saves (`components/settings/CloudSaves.tsx`, `SaveHistory.tsx`). The history of one game at a time
//! is asked for by the address, so it opens without a script.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::settings;
use super::settings_acts::{Act, acts, empty, encoded, signed_out, unread};
use super::{Answers, Drawn, drawn};
use crate::address::{Address, href};
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::link::localized;
use crate::titles;
use crate::viewer::use_user;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Save {
    game_id: String,
    saved_at: Option<String>,
    size_bytes: Option<f64>,
    snapshot_count: usize,
}

#[derive(Deserialize)]
struct Saves {
    saves: Vec<Save>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Snapshot {
    id: String,
    created_at: String,
    reason: String,
    size_bytes: f64,
}

#[derive(Deserialize)]
struct Snapshots {
    snapshots: Vec<Snapshot>,
}

fn open(address: &Address) -> Option<&str> {
    address.query("open").filter(|id| id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
}

pub fn asks(address: &Address) -> Vec<String> {
    let mut asks = vec!["/api/game-saves".to_owned()];
    if let Some(game) = open(address) {
        asks.push(["/api/game-saves/", game, "/snapshots"].concat());
    }
    asks
}

/// `formatSize`.
fn size(bytes: f64) -> String {
    let bytes = bytes.max(0.0) as u64;
    if bytes < 1000 {
        format!("{bytes} B")
    } else if bytes < 10_000 {
        format!("{}.{} KB", (bytes + 50) / 1000, (bytes + 50) / 100 % 10)
    } else {
        format!("{} KB", (bytes + 500) / 1000)
    }
}

fn title_of(id: &str) -> String {
    titles::title_of(id).map_or_else(
        || {
            let mut chars = id.chars();
            chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
        },
        str::to_owned,
    )
}

/// A moment, which the browser rewrites with the reader's own clock.
fn when(at: &str) -> impl IntoView + use<> {
    let day = Moment::read(at).map(|m| m.day(Day::Medium)).unwrap_or_default();
    view! { <time datetime=at.to_owned() data-when="">{day}</time> }
}

/// The words for restoring from a file, which the browser reads and checks.
fn file_input(t: T, game: &str, name: &str, saved: Option<&str>) -> impl IntoView + use<> {
    let id = encoded(game);
    let title = t.with("restore-file-title", "Restore the {{game}} save from this file?", &[("game", &name)]);
    let body = match saved {
        Some(_) => t.with(
            "restore-file-description",
            "The backup is from {{backup}}. Your current save is from {{current}} and is kept in version history first.",
            &[("backup", &"%s"), ("current", &"%t")],
        ),
        None => t.with(
            "restore-file-description-none",
            "The backup is from {{backup}}. There is no current cloud save, so nothing is replaced.",
            &[("backup", &"%s")],
        ),
    };
    view! {
        <input
            type="file"
            accept="application/json,.json"
            hidden=""
            data-restore=id
            data-now=saved.map(str::to_owned)
            data-ask=title.into_owned()
            data-ask-body=body.into_owned()
            data-ask-ok=t.s("restore", "Restore")
            data-done=t.s("restored", "Restored. Reload the game if it is open in another tab, and it will load this save.")
            data-fail=t.s("restore-failed", "Could not restore this version. Try again.")
            data-unreadable=t.s("file-unreadable", "Could not read this file.")
            data-not-json=t.s("error-not-json", "This file is not valid JSON.")
            data-wrong-format=t.s("error-wrong-format", "This file is not a cloud save backup.")
            data-wrong-version=t.s("error-wrong-version", "This backup was made by a version that is not supported.")
            data-wrong-game=t.s("error-wrong-game", "This backup is for a different game.")
            data-bad-date=t.s("error-bad-date", "This backup has no valid save date.")
            data-bad-save=t.s("error-bad-save", "This backup does not contain a save.")
            data-too-large=t.s("error-too-large", "This backup is too large to restore.")
            aria-label=t.with("file-input-aria", "Backup file for {{game}}", &[("game", &name)]).into_owned()
        />
    }
}

fn history(t: T, game: &str, name: &str, current: Option<&str>, found: Option<Snapshots>) -> impl IntoView + use<> {
    let Some(found) = found else {
        return view! { {unread(t.s("history-error", "Could not load the version history."))} }.into_any();
    };
    if found.snapshots.is_empty() {
        let words = t.s(
            "history-empty",
            "No earlier versions yet. One is kept when a save is replaced after six hours, and before a restore or a delete.",
        );
        return view! { <p class="desk-note">{words}</p> }.into_any();
    }
    let id = encoded(game);
    let rows = found
        .snapshots
        .into_iter()
        .map(|snap| {
            let reason = match snap.reason.as_str() {
                "before-restore" => t.s("reason-before-restore", "Before a restore"),
                "before-delete" => t.s("reason-before-delete", "Before a delete"),
                _ => t.s("reason-auto", "Automatic"),
            };
            let day = Moment::read(&snap.created_at).map(|m| m.day(Day::Medium)).unwrap_or_default();
            let at = ["/api/game-saves/", &id, "/snapshots/", &encoded(&snap.id)].concat();
            let described = match current {
                Some(_) => t.with(
                    "restore-snapshot-description",
                    "Your current save, from {{current}}, is kept in this history first.",
                    &[("current", &"%t")],
                ),
                None => t.s("restore-snapshot-description-none", "There is no current cloud save, so nothing is replaced.").into(),
            };
            let restore = Act {
                at: ["POST /api/game-saves/", &id, "/restore"].concat(),
                body: Some(json!({ "snapshotId": snap.id })),
                label: t.s("restore", "Restore"),
                aria: Some(t.with("restore-aria", "Restore the version from {{date}}", &[("date", &"%s")]).into_owned()),
                ask: Some((
                    t.with(
                        "restore-snapshot-title",
                        "Restore the {{game}} save from {{date}}?",
                        &[("game", &name), ("date", &"%s")],
                    )
                    .into_owned(),
                    Some(described.into_owned()),
                    t.s("restore", "Restore"),
                )),
                done: Some(
                    t.s("restored", "Restored. Reload the game if it is open in another tab, and it will load this save.")
                        .to_owned(),
                ),
                fail: Some(t.s("restore-failed", "Could not restore this version. Try again.")),
                key: ["restore-", &snap.id].concat(),
                ..Act::default()
            };
            view! {
                <li class="desk-item" data-at=snap.created_at.clone() data-now=current.map(str::to_owned)>
                    <span class="desk-row__text">
                        <span class="desk-row__name">{when(&snap.created_at)}</span>
                        <span class="desk-item__meta">{reason}" · "{size(snap.size_bytes)}</span>
                    </span>
                    <span class="desk-item__do">
                        {restore.view()}
                        <a
                            class=crate::ui::button::DEFAULT_SM
                            href=at
                            download=""
                            aria-label=t.with("download-aria", "Download the version from {{date}}", &[("date", &day)]).into_owned()
                        >
                            {t.s("download", "Download")}
                        </a>
                        <span class="desk-row__said" role="status" data-said=""></span>
                    </span>
                </li>
            }
        })
        .collect_view();
    let label = t.with("history-label", "{{game}} version history", &[("game", &name)]).into_owned();
    view! { <ul class="desk-list desk-history" aria-label=label>{rows}</ul> }.into_any()
}

fn saves(address: &Address, answers: &Answers) -> impl IntoView + use<> {
    let t = use_t("cloud-saves");
    let opened = open(address).map(str::to_owned);
    let Some(found) = answers.found::<Saves>(0) else {
        return view! {
            {unread(t.s("error-title", "Could not load your saves."))}
        }
        .into_any();
    };
    let mut snapshots = opened.as_ref().and_then(|_| answers.found::<Snapshots>(1));
    let list = if found.saves.is_empty() {
        view! { {empty(t.s("empty-title", "No games save to your account yet."), None)} }.into_any()
    } else {
        let rows = found
            .saves
            .into_iter()
            .map(|save| {
                let name = title_of(&save.game_id);
                let id = encoded(&save.game_id);
                let is_open = opened.as_deref() == Some(save.game_id.as_str());
                let saved = save.saved_at.clone();
                let facts = match (&saved, save.size_bytes) {
                    (Some(at), Some(bytes)) => view! {
                        <span class="desk-item__meta">{when(at)}" · "{size(bytes)}</span>
                    }
                    .into_any(),
                    _ => view! { <span class="desk-item__meta">{t.s("no-save", "No cloud save")}</span> }.into_any(),
                };
                let download = saved.is_some().then(|| {
                    let aria = t.with("download-backup-aria", "Download a backup of {{game}}", &[("game", &name)]);
                    view! {
                        <button
                            type="button"
                            class=crate::ui::button::DEFAULT_SM
                            data-backup=id.clone()
                            aria-label=aria.into_owned()
                            data-none=t.s("download-none", "There is no cloud save to download.")
                            data-fail=t.s("download-failed", "Could not download this save. Try again.")
                        >
                            {t.s("download-backup", "Download backup")}
                        </button>
                    }
                });
                let remove = saved.is_some().then(|| {
                    let body = t.with(
                        "delete-description",
                        "The save from {{date}} is removed from your account. A copy stays in version history, so you can restore it while it is among the last 10.",
                        &[("date", &"%s")],
                    );
                    Act {
                        at: ["DELETE /api/game-saves/", &id].concat(),
                        label: t.s("delete", "Delete save"),
                        aria: Some(t.with("delete-aria", "Delete the {{game}} cloud save", &[("game", &name)]).into_owned()),
                        ask: Some((
                            t.with("delete-title", "Delete the {{game}} cloud save?", &[("game", &name)]).into_owned(),
                            Some(body.into_owned()),
                            t.s("delete", "Delete save"),
                        )),
                        fail: Some(t.s("delete-failed", "Could not delete this save. Try again.")),
                        key: ["delete-", &save.game_id].concat(),
                        ..Act::default()
                    }
                    .view()
                });
                let count = t.count("history", "History ({{count}})", "History ({{count}})", save.snapshot_count);
                let to = if is_open {
                    "/settings/cloud-saves".to_owned()
                } else {
                    href("/settings/cloud-saves", &[("open", Some(&save.game_id))])
                };
                let versions = is_open.then(|| {
                    history(t, &save.game_id, &name, saved.as_deref(), snapshots.take())
                });
                let restore_aria = t.with("restore-file-aria", "Restore {{game}} from a backup file", &[("game", &name)]);
                view! {
                    <li class="desk-item" data-at=saved.clone()>
                        <span class="desk-row__text">
                            <span class="desk-row__name"><bdi>{name.clone()}</bdi></span>
                            {facts}
                        </span>
                        <span class="desk-item__do">
                            {download}
                            <button
                                type="button"
                                class=crate::ui::button::DEFAULT_SM
                                data-pick=""
                                data-key=["pick-", &save.game_id].concat()
                                aria-label=restore_aria.into_owned()
                            >
                                {t.s("restore-file", "Restore from file")}
                            </button>
                            {file_input(t, &save.game_id, &name, saved.as_deref())}
                            {remove}
                            <a
                                class=crate::ui::button::GHOST_SM
                                href=localized(&to)
                                aria-expanded=if is_open { "true" } else { "false" }
                            >
                                {count.into_owned()}
                            </a>
                            <span class="desk-row__said" role="status" data-said=""></span>
                        </span>
                        {versions.map(|versions| view! { <div class="desk-item__more">{versions}</div> })}
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="desk-list">{rows}</ul> }.into_any()
    };
    let note = t.s(
        "description",
        "Progress from games that save to your account. Earlier versions are kept so a bad save is never final.",
    );
    view! {
        <section class="desk-module" aria-labelledby="desk-m-saves">
            <h2 id="desk-m-saves" class="desk-module__name">{t.s("title", "Your saves")}</h2>
            <p class="desk-note">{note}</p>
            {list}
        </section>
    }
    .into_any()
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("cloud-saves");
    let body = match use_user() {
        None => {
            view! { {signed_out(t.s("signed-out", "Sign in to manage your cloud saves."), "/settings/cloud-saves")} }
                .into_any()
        }
        Some(_) => view! { {acts("/api/rs/desk-saves", saves(address, answers))} }.into_any(),
    };
    settings::private("/settings/cloud-saves", settings::page("cloud-saves", t.s("page-title", "Cloud saves"), body))
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    use_user()?;
    drawn(saves(address, answers))
}
