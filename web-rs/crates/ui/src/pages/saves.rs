//! /saves (`app/routes/_site/saves/`, `components/saves/SavesHub.tsx`, `wishlist/WishlistView.tsx`), drawn as a box of
//! files: the folders are the tabs standing up out of it, and what was kept is filed inside. `browser/saves.rs` turns
//! to a folder, searches the notes and writes them.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early, poster};
use crate::link::localized;
use crate::ui::{EmptyState, PageTabs, Size, Tab, Variant};

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Save {
    id: String,
    entity_type: String,
    entity_id: String,
    title: String,
    subtitle: Option<String>,
    href: Option<String>,
    thumbnail: Option<String>,
    tombstone: bool,
    note: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Folder {
    id: String,
    name: String,
    count: usize,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Saves {
    items: Vec<Save>,
    next_cursor: Option<String>,
    folders: Vec<Folder>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Wish {
    entity_type: String,
    entity_id: String,
    target_price: Option<i64>,
    title: String,
    href: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Wishes {
    items: Vec<Wish>,
}

fn wishlist(address: &Address) -> bool {
    address.query("tab") == Some("wishlist")
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![if wishlist(address) { "/api/wishlist" } else { "/api/saves" }.to_owned()]
}

/// The rows of one folder, or the next page of them.
pub fn part_asks(address: &Address) -> Vec<String> {
    let mut query = Vec::new();
    for name in ["folder", "cursor", "q"] {
        if let Some(value) = address.query(name).filter(|value| !value.is_empty()) {
            query.push([name, "=", &segment(value)].concat());
        }
    }
    vec![match query.is_empty() {
        true => "/api/saves".to_owned(),
        false => ["/api/saves?", &query.join("&")].concat(),
    }]
}

pub fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let saves: Saves = answers.found(0)?;
    drawn(view! {
        <ul data-rows>{saves.items.iter().map(row).collect_view()}</ul>
        {saves.next_cursor.map(|cursor| view! { <div data-next=cursor></div> })}
    })
}

fn remove_button(words: &str) -> impl IntoView + use<> {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant="ghost"
            class=Variant::Ghost.class(Size::IconSm)
            data-act="remove"
            aria-label=words.to_owned()
            title=words.to_owned()
        >
            {icon(Icon::Trash2, "")}
        </button>
    }
}

fn row(save: &Save) -> AnyView {
    let t = use_t("c-saves");
    let remove = t.s("remove", "Remove");
    let attrs = (save.entity_type.clone(), save.entity_id.clone());
    if save.tombstone {
        return view! {
            <li class="file file-gone" data-type=attrs.0 data-id=attrs.1>
                <div class="file-top">
                    <span class="file-thumb" aria-hidden="true">{icon(Icon::FileX, "")}</span>
                    <span class="file-words">{t.s("unavailable", "This item is no longer available")}</span>
                    {remove_button(remove)}
                </div>
            </li>
        }
        .into_any();
    }
    let notes = use_t("f-posts-plus");
    let thumb = match save.thumbnail.as_deref().filter(|src| !src.is_empty()) {
        Some(src) => {
            view! { <img class="file-thumb" src=src.to_owned() alt="" width="56" height="56" loading="lazy" /> }
                .into_any()
        }
        None => view! {
            <span class="file-thumb" aria-hidden="true">{icon(Icon::Bookmark, "")}</span>
        }
        .into_any(),
    };
    let words = view! {
        <span class="file-words">
            <b dir="auto">{save.title.clone()}</b>
            {save
                .subtitle
                .clone()
                .filter(|s| !s.is_empty())
                .map(|s| view! { <span class="t-meta" dir="auto">{s}</span> })}
        </span>
    };
    let main = match save.href.as_deref().filter(|href| !href.is_empty()) {
        Some(href) => view! { <a class="file-open" href=localized(href)>{thumb} {words}</a> }.into_any(),
        None => view! { <span class="file-open">{thumb} {words}</span> }.into_any(),
    };
    let note = save.note.clone().filter(|note| !note.is_empty());
    let has = note.is_some();
    let written = note.clone().unwrap_or_default();
    view! {
        <li class="file" data-type=attrs.0 data-id=attrs.1>
            <div class="file-top">{main} {remove_button(remove)}</div>
            <button type="button" class="file-note" data-act="note" data-note=written>
                {icon(Icon::NotebookPen, "")}
                <span data-note-words class=has.then_some("has") dir="auto">
                    {note.unwrap_or_else(|| notes.s("note-add", "Add a note").to_owned())}
                </span>
                <span class="sr-only">{notes.s("note-edit", "Edit note")}</span>
            </button>
        </li>
    }
    .into_any()
}

fn saved(saves: Saves) -> AnyView {
    let t = use_t("c-saves");
    let search = use_t("f-posts-plus").s("notes-search", "Search your notes");
    let tab = |id: String, name: String, count: Option<usize>, on: bool| {
        view! {
            <button type="button" data-folder=id aria-pressed=if on { "true" } else { "false" }>
                <span dir="auto">{name}</span>
                {count.map(|count| view! { <span class="box-count">{count.to_string()}</span> })}
            </button>
        }
    };
    let name = t.s("folder-name", "Folder name");
    let none = saves.items.is_empty();
    view! {
        <div class="box-find">
            <span aria-hidden="true">{icon(Icon::Search, "")}</span>
            <input type="search" data-slot="input" data-q maxlength="100" placeholder=search aria-label=search />
        </div>
        <div class="box-tabs" role="group" aria-label=t.s("folders-label", "Saved item folders")>
            {tab("".to_owned(), t.s("all", "All").to_owned(), None, true)}
            {tab("default".to_owned(), t.s("unfiled", "Saved").to_owned(), None, false)}
            {saves
                .folders
                .iter()
                .map(|f| tab(f.id.clone(), f.name.clone(), Some(f.count), false))
                .collect_view()}
            {tab("__reminders".to_owned(), t.s("reminders", "Reminders").to_owned(), None, false)}
            <button type="button" class="box-new" data-act="new">
                {icon(Icon::FolderPlus, "")}
                {t.s("new-folder", "New folder")}
            </button>
            <form class="box-name" data-new-folder hidden>
                <input data-slot="input" maxlength="40" placeholder=name aria-label=name />
                <button type="submit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>
                    {t.s("add", "Add")}
                </button>
            </form>
        </div>
        <div class="box">
            <ul class="files">{saves.items.iter().map(row).collect_view()}</ul>
            <div class="box-none" data-none hidden=!none>
                <EmptyState
                    title=t.s("empty-title", "Nothing saved here yet")
                    description=t.s("empty-desc", "Save posts and builds to find them again later.").to_owned()
                >
                    <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) href=localized("/explore")>
                        {t.s("empty-explore", "Explore")}
                    </a>
                </EmptyState>
            </div>
            {saves
                .next_cursor
                .map(|cursor| {
                    view! {
                        <button
                            type="button"
                            data-slot="button"
                            data-variant="default"
                            class=Variant::Default.class(Size::Default)
                            data-more=cursor
                        >
                            {t.s("load-more", "Load more")}
                        </button>
                    }
                })}
        </div>
    }
    .into_any()
}

fn wishes(found: Wishes) -> AnyView {
    let t = use_t("c-wishlist");
    let empty = view! {
        <EmptyState
            title=t.s("empty-title", "Your wishlist is empty")
            description=t.s("empty-desc", "Wishlist shop items and creators to get notified.").to_owned()
        />
    };
    let none = found.items.is_empty();
    view! {
        <div class="box">
            <ul class="files files-wish">
                {found
                    .items
                    .iter()
                    .map(|wish| {
                        let title = wish.title.clone();
                        let words = match wish.href.as_deref().filter(|h| !h.is_empty()) {
                            Some(href) => view! { <a href=localized(href) dir="auto">{title}</a> }.into_any(),
                            None => view! { <b dir="auto">{title}</b> }.into_any(),
                        };
                        view! {
                            <li class="file" data-type=wish.entity_type.clone() data-id=wish.entity_id.clone()>
                                <div class="file-top">
                                    <span class="file-thumb" aria-hidden="true">{icon(Icon::Gift, "")}</span>
                                    <span class="file-words">
                                        {words}
                                        {wish
                                            .target_price
                                            .map(|price| {
                                                view! {
                                                    <span class="t-meta">
                                                        {t.s("target", "Alert under")} " " {price.to_string()}
                                                    </span>
                                                }
                                            })}
                                    </span>
                                    {remove_button(t.s("remove", "Remove"))}
                                </div>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
            <div class="box-none" data-none hidden=!none>{empty}</div>
        </div>
    }
    .into_any()
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let title = t.s("saves-title", "Saved").to_owned();
    let width = poster(&title);
    let wish = wishlist(address);
    let signed_out = !early() && answers.0.first()?.status == 401;
    let body = if early() {
        view! { <Waiting count=5 class="files box" height="5rem" /> }.into_any()
    } else if signed_out {
        view! {
            <div class="box box-out">
                <p class="box-ask">{t.s("saves-sign-in", "Sign in to see what you saved")}</p>
                <a
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Default)
                    href=localized("/login?callbackURL=%2Fsaves")
                >
                    {use_t("common").s("sign-in", "Sign in")}
                </a>
            </div>
        }
        .into_any()
    } else if wish {
        wishes(answers.found(0)?)
    } else {
        saved(answers.found(0)?)
    };
    let tabs = vec![
        Tab { label: t.s("saves-tab-saved", "Saved").to_owned(), to: "/saves".to_owned(), current: !wish },
        Tab {
            label: t.s("saves-tab-wishlist", "Wishlist").to_owned(),
            to: "/saves?tab=wishlist".to_owned(),
            current: wish,
        },
    ];
    let head = Head {
        title: "Saved | RMH Studios".to_owned(),
        description: "The posts and builds you saved on RMH Studios, in folders, and your wishlist.".to_owned(),
        path: "/saves".to_owned(),
        noindex: true,
        ..Head::default()
    };
    Some(
        drawn(view! {
            <div data-slot="site-main-column" class="saves-page" data-saves>
                <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
                <h1 class="saves-title" style=width>{title.clone()}</h1>
                <PageTabs label=title tabs=tabs />
                {body}
            </div>
        })?
        .with_head(head),
    )
}
