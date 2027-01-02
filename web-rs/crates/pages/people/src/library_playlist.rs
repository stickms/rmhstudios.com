//! What is inside one playlist on /library (`components/feed/PlaylistsColumn.tsx`), drawn when its drawer is first
//! opened and again after a change. `browser/library.rs` works its buttons.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    title: String,
    subtitle: Option<String>,
    thumbnail: Option<String>,
    url: Option<String>,
}

#[derive(Deserialize)]
struct Detail {
    role: String,
    items: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Collaborator {
    user_id: String,
    handle: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct Collaborators {
    collaborators: Vec<Collaborator>,
}

/// The playlist, and for its owner (`?role=owner`, as the row knows) who else may add to it.
pub fn asks(address: &Address) -> Vec<String> {
    let path = ["/api/playlists/", &segment(address.param("id"))].concat();
    let mut asks = vec![path.clone()];
    if address.query("role") == Some("owner") {
        asks.push([&path, "/collaborators"].concat());
    }
    asks
}

pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let playlist: Detail = answers.found(0)?;
    let owner = playlist.role == "owner";
    let collaborators = (owner && address.query("role") == Some("owner"))
        .then(|| answers.found::<Collaborators>(1))
        .flatten()
        .map(|found| found.collaborators);
    let t = use_t("feed");
    let count = playlist.items.len();
    let counted =
        t.count("playlist-item-count", "{{n}} item", "{{n}} items", count).replace("{{n}}", &count.to_string());
    let button = |act: &'static str, variant: Variant, glyph: Icon, label: &'static str, words: bool| {
        view! {
            <button type="button" data-do=act data-slot="button" data-variant=variant.name() class=variant.class(Size::Sm) aria-label=(!words).then_some(label)>
                {icon(glyph, "size-4")}
                {words.then_some(label)}
            </button>
        }
    };
    let items = playlist
        .items
        .iter()
        .map(|item| {
            view! {
                <li data-item=item.id.clone()>
                    {match &item.thumbnail {
                        Some(url) => view! { <img src=url.clone() alt="" loading="lazy" decoding="async" /> }.into_any(),
                        None => view! { <span class="lbc-blank">{icon(Icon::Video, "size-4")}</span> }.into_any(),
                    }}
                    <span class="lbc-item">
                        <b>{item.title.clone()}</b>
                        {item.subtitle.clone().filter(|s| !s.is_empty()).map(|s| view! { <span>{s}</span> })}
                    </span>
                    {item.url.clone().map(|url| view! {
                        <a href=url target="_blank" rel="noopener noreferrer" data-slot="button" data-variant="ghost" class=Variant::Ghost.class(Size::Sm) aria-label=t.s("playlist-open-item", "Open")>
                            {icon(Icon::ExternalLink, "size-4")}
                        </a>
                    })}
                    {button("item-remove", Variant::Ghost, Icon::Trash2, t.s("playlist-remove-item", "Remove from playlist"), false)}
                </li>
            }
        })
        .collect_view();
    let others = collaborators.map(|people| {
        let remove = t.s("playlist-collab-remove", "Remove collaborator");
        let rows = people
            .into_iter()
            .map(|person| {
                let who = person.handle.map(|handle| ["@", &handle].concat()).or(person.name);
                let who = who.unwrap_or_else(|| person.user_id.clone());
                view! {
                    <li data-user=person.user_id>
                        <span dir="auto">{who}</span>
                        {button("collab-remove", Variant::Ghost, Icon::X, remove, false)}
                    </li>
                }
            })
            .collect_view();
        view! {
            <div class="lbc-collab">
                <p class="t-label">{icon(Icon::Users, "size-4")} {t.s("playlist-collaborators", "Collaborators")}</p>
                <ul>{rows}</ul>
                <form class="lbc-playlist" data-collab="">
                    <input data-slot="input" class=super::library::INPUT name="handle" required="" maxlength="21" autocomplete="off" aria-label=t.s("playlist-collab-label", "Collaborator handle") placeholder=t.s("playlist-collab-placeholder", "Add by @handle…") />
                    <button type="submit" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm)>{t.s("playlist-collab-add", "Add")}</button>
                </form>
            </div>
        }
    });
    drawn(view! {
        <div data-reel="" data-items=counted>
            {owner.then(|| view! {
                <div class="lbc-manage">
                    {button("playlist-rename", Variant::Default, Icon::Pencil, t.s("playlist-rename", "Rename"), true)}
                    {button("playlist-delete", Variant::Danger, Icon::Trash2, t.s("playlist-delete", "Delete"), true)}
                </div>
            })}
            {playlist.items.is_empty().then(|| view! { <p class="t-body">{t.s("playlist-no-items", "Nothing here yet.")}</p> })}
            <ul class="lbc-items">{items}</ul>
            {others}
        </div>
    })
}
