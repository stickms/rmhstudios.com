//! A profile's guestbook (`components/profile/GuestbookPanel.tsx`), drawn for the script as a part
//! (`/api/rs/profile-guestbook`): who may sign, the form, and the entries twenty at a time.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn};
use crate::address::{Address, segment};
use crate::avatar::UserAvatar;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{RelativeTime, Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize, Default)]
#[serde(default)]
struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Entry {
    id: String,
    body: String,
    created_at: String,
    author: Author,
    hidden: bool,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Book {
    mode: String,
    is_owner: bool,
    can_sign: bool,
    entries: Vec<Entry>,
    next_cursor: Option<String>,
}

pub fn asks(address: &Address) -> Vec<String> {
    let id = segment(address.query("id").unwrap_or_default());
    let mut path = ["/api/profile/", &id, "/guestbook"].concat();
    if let Some(cursor) = address.query("cursor") {
        path.push_str("?cursor=");
        path.push_str(&segment(cursor));
    }
    vec![path]
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let book: Book = answers.found(0).unwrap_or_else(|| Book { mode: "off".into(), ..Book::default() });
    let t = use_t("c-profile-modules");
    let first = address.query("cursor").is_none();
    let viewer = use_user().map(|user| user.id);
    let who = (first && book.is_owner).then(|| {
        let label = t.s("guestbook-who", "Who can sign your guestbook");
        let option = |value: &'static str, words: &'static str| {
            view! { <option value=value selected=book.mode == value>{words}</option> }
        };
        view! {
            <div class="pass-who-signs">
                <div>
                    <p><b>{label}</b></p>
                    <p class="t-meta">{t.s("guestbook-who-desc", "You can hide any entry. Visitors can sign once a day.")}</p>
                </div>
                <select class="pass-field" data-book-mode data-was=book.mode.clone() aria-label=label>
                    {option("off", t.s("guestbook-mode-off", "Closed"))}
                    {option("following", t.s("guestbook-mode-following", "People I follow"))}
                    {option("everyone", t.s("guestbook-mode-everyone", "Everyone"))}
                </select>
            </div>
        }
    });
    let sign = (first && book.can_sign).then(|| {
        let words = t.s("guestbook-placeholder", "Leave a note…");
        view! {
            <form class="pass-give" data-book-sign>
                <textarea rows="2" maxlength="280" dir="auto" data-slot="textarea" aria-label=words placeholder=words></textarea>
                <div class="pass-sign">
                    <span class="t-meta" data-count>"0/280"</span>
                    <button type="submit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) disabled>
                        {t.s("guestbook-sign", "Sign")}
                    </button>
                </div>
            </form>
        }
    });
    let none = (first && book.entries.is_empty()).then(|| {
        let title = if book.mode == "off" && !book.is_owner {
            t.s("guestbook-closed", "This guestbook is closed")
        } else {
            t.s("guestbook-empty", "No entries yet")
        };
        let hint = (book.is_owner && book.mode == "off")
            .then(|| t.s("guestbook-open-hint", "Open it above to let visitors leave a note."));
        view! {
            <div class="pass-none" data-book-none>
                {icon(Icon::BookOpen, "")}
                <p>{title}</p>
                {hint.map(|hint| view! { <p class="t-meta">{hint}</p> })}
            </div>
        }
    });
    let report = use_t("member-text-reports").s("report-guestbook-entry", "Report entry");
    let entries = book
        .entries
        .iter()
        .map(|entry| {
            let author = &entry.author;
            let name = [&author.name, &author.handle]
                .into_iter()
                .find_map(|n| n.clone().filter(|n| !n.is_empty()))
                .unwrap_or_else(|| t.s("someone", "Someone").into());
            let handle = author.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&author.id);
            let to = localized(&["/u/", &segment(handle)].concat());
            let mine = viewer.as_deref() == Some(author.id.as_str());
            let chip = |act: &'static str, which: Icon, words: &'static str| {
                view! {
                    <button type="button" class="pass-chip" data-book=act aria-label=words title=words>{icon(which, "")}</button>
                }
            };
            let hide = book.is_owner.then(|| {
                let words = if entry.hidden {
                    t.s("guestbook-unhide", "Show entry")
                } else {
                    t.s("guestbook-hide", "Hide entry")
                };
                // Both pictures are drawn: the script turns the entry without asking for it again.
                view! {
                    <button
                        type="button"
                        class="pass-chip"
                        data-book="hide"
                        data-hide=t.s("guestbook-hide", "Hide entry")
                        data-show=t.s("guestbook-unhide", "Show entry")
                        aria-label=words
                        title=words
                    >
                        <span data-eye="show">{icon(Icon::Eye, "")}</span>
                        <span data-eye="hide">{icon(Icon::EyeOff, "")}</span>
                    </button>
                }
            });
            view! {
                <li data-entry=entry.id.clone() data-hidden=entry.hidden.then_some("")>
                    <a href=to.clone() tabindex="-1" aria-hidden="true">
                        <UserAvatar
                            src=author.image.clone().filter(|i| !i.is_empty())
                            alt=""
                            size=36
                            fallback_name=name.clone()
                            initials=true
                        />
                    </a>
                    <div>
                        <p><a href=to><bdi>{name.clone()}</bdi></a> " " <span class="t-meta">{Moment::read(&entry.created_at).map(|at| view! { <RelativeTime at=at /> })}</span></p>
                        <p class="pass-words" dir="auto">{entry.body.clone()}</p>
                    </div>
                    // Kept out of sight while the entry is hidden.
                    {(viewer.is_some() && !mine).then(|| chip("report", Icon::Flag, report))}
                    {hide}
                    {(!book.is_owner && mine).then(|| chip("delete", Icon::Trash2, t.s("guestbook-delete", "Delete your entry")))}
                </li>
            }
        })
        .collect_view();
    let more = book.next_cursor.clone().map(|cursor| {
        view! {
            <button type="button" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) data-book-more=cursor>
                {t.s("guestbook-more", "Load more")}
            </button>
        }
    });
    super::drawn(view! {
        {who}
        {sign}
        {none}
        <ul class="pass-kudos pass-book">{entries}</ul>
        {more}
    })
}
