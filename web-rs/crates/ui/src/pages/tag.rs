//! `/tag/:tag` (`app/routes/_site/tag.$tag.tsx`, `TagColumn.tsx`): the tag as a luggage tag, and what was tied to it.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::patch;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{Badges, EmptyState, Post, PostCard};
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Feed {
    items: Vec<Post>,
    next_cursor: Option<String>,
    has_more: bool,
}

pub fn asks(address: &Address) -> Vec<String> {
    let mut ask = ["/api/tags/", &segment(address.param("tag"))].concat();
    if let Some(cursor) = address.query("cursor") {
        ask.push_str("?cursor=");
        ask.extend(url::form_urlencoded::byte_serialize(cursor.as_bytes()));
    }
    vec![ask]
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let tag = address.param("tag").trim_start_matches('#').to_owned();
    let hue = f64::from(patch::hue(&tag.to_lowercase()));
    let list = match early() {
        true => view! { <Waiting count=4 class="tg-posts" height="12rem" /> }.into_any(),
        false => {
            let feed: Feed = answers.found(0)?;
            if feed.items.is_empty() {
                let words = use_t("feed")
                    .with("no-posts-with-tag", "No posts with #{{tag}} yet.", &[("tag", &tag)])
                    .into_owned();
                view! { <EmptyState description=words /> }.into_any()
            } else {
                badges(answers);
                posts(&tag, feed)
            }
        }
    };
    let head = Head {
        title: format!("#{tag} | RMH Studios"),
        description: format!("Posts tagged #{tag} on RMH Studios."),
        path: ["/tag/", &segment(&tag.to_lowercase())].concat(),
        hidden: true,
        feed: Some((format!("#{tag} — posts"), format!("/tag/{tag}/rss.xml"))),
        ground: Some((hue, 0.11)),
        ..Head::default()
    };
    drawn(view(tag, hue, list)).map(|page| page.with_head(head))
}

/// The next page's cards, for the browser to add.
pub fn more(address: &Address, answers: &Answers) -> Option<Drawn> {
    let feed: Feed = answers.found(0)?;
    badges(answers);
    drawn(posts(address.param("tag"), feed))
}

fn badges(answers: &Answers) {
    let badges: Badges = answers.found(1).unwrap_or_default();
    provide_context(Arc::new(badges));
}

fn posts(tag: &str, feed: Feed) -> AnyView {
    let t = use_t("feed");
    let now = Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    );
    let reader = use_user().map(|user| user.id);
    let cards = feed
        .items
        .iter()
        .map(|post| {
            // A card only React draws (a widget, a ballot) is a way to its own page, where React has it.
            let card = match (post.can_draw(reader.as_deref(), now), &post.user) {
                (true, _) => view! { <PostCard post=post now=now /> }.into_any(),
                // Its words stay unsaid here: they may be behind a warning.
                (false, user) => {
                    let who =
                        user.as_ref().map(|u| u.handle.clone().unwrap_or_else(|| u.id.clone())).unwrap_or_default();
                    let id = post.actual_id.as_deref().unwrap_or(&post.id);
                    let to = localized(&["/u/", &who, "/post/", id].concat());
                    view! { <a class="tg-away" href=to><bdi>"@"{who}</bdi></a> }.into_any()
                }
            };
            view! { <li>{card}</li> }
        })
        .collect_view();
    let next = feed.next_cursor.filter(|_| feed.has_more).map(|cursor| {
        let from: String = url::form_urlencoded::byte_serialize(cursor.as_bytes()).collect();
        let path = ["/api/rs/tag-more/", &segment(tag), "?cursor=", &from].concat();
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="default"
                data-size="default"
                class=["tg-more ", Variant::Default.class(Size::Default)].concat()
                data-more=path
            >
                {t.s("load-more", "Load more")}
            </button>
        }
    });
    view! {
        <ul class="tg-posts">{cards}</ul>
        {next}
    }
    .into_any()
}

fn view(tag: String, hue: f64, list: AnyView) -> impl IntoView {
    // The name is as large as fits on one line.
    let style = format!("--tg-h:{hue};--tg-n:{}", tag.chars().count().max(4));
    view! {
        <div data-slot="site-main-column" class="tg-page w-full min-w-0 pb-dock" data-tag-page style=style>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="tg-head">
                <h1 class="tg-tag">
                    <bdi dir="auto">
                        <span class="tg-hash">"#"</span>
                        {tag}
                    </bdi>
                </h1>
            </header>
            {list}
        </div>
    }
}
