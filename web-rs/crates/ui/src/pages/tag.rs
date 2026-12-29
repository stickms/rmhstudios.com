//! `/tag/:tag` (`app/routes/_site/tag.$tag.tsx`, `components/feed/TagColumn.tsx`).
//!
//! Not finished, so left to React unless `WEB_RS_UNFINISHED` is set: the card's dialogs (share, liked by, edit history,
//! the picture viewer), its menu, the link preview, the next page. It is here to compare the card with React's.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::ui::{Badges, EmptyState, Post, PostCard};
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Feed {
    items: Vec<Post>,
    has_more: bool,
}

pub(super) fn unfinished() -> bool {
    std::env::var_os("WEB_RS_UNFINISHED").is_some()
}

pub fn asks(address: &Address) -> Vec<String> {
    // Nothing is asked for a page React is going to draw.
    if !unfinished() {
        return Vec::new();
    }
    vec![["/api/tags/", &segment(address.param("tag"))].concat()]
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    if !unfinished() {
        return None;
    }
    let feed: Feed = answers.found(0)?;
    let now = Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    );
    let reader = use_user().map(|user| user.id);
    if feed.has_more || !feed.items.iter().all(|post| post.can_draw(reader.as_deref(), now)) {
        return None;
    }
    let tag = address.param("tag").trim_start_matches('#').to_owned();
    let head = Head {
        title: format!("#{tag} | RMH Studios"),
        description: format!("Posts tagged #{tag} on RMH Studios."),
        path: ["/tag/", &segment(&tag.to_lowercase())].concat(),
        hidden: true,
        feed: Some((format!("#{tag} — posts"), format!("/tag/{tag}/rss.xml"))),
        ..Head::default()
    };
    let badges: Badges = answers.found(1).unwrap_or_default();
    provide_context(Arc::new(badges));
    Some(drawn(view(tag, feed.items, now))?.with_head(head))
}

fn view(tag: String, items: Vec<Post>, now: Moment) -> impl IntoView {
    let t = use_t("feed");
    let list = if items.is_empty() {
        let words = t.with("no-posts-with-tag", "No posts with #{{tag}} yet.", &[("tag", &tag)]).into_owned();
        view! { <EmptyState description=words /> }.into_any()
    } else {
        let rows = items.iter().enumerate().map(|(index, post)| {
            view! {
                <div data-index=index.to_string()>
                    <div class="feed-card-cv">
                        <PostCard post=post now=now />
                    </div>
                </div>
            }
        });
        view! { <div class="w-full">{rows.collect_view()}</div> }.into_any()
    };
    view! {
        <div data-slot="site-main-column" class="w-full min-w-0 pb-dock">
            <div>
                <header data-slot="page-header" class="page-heading">
                    <div class="page-heading__content">
                        <div class="min-w-0">
                            <h1 class="t-title">
                                <span class="block min-w-0 break-words">
                                    <bdi dir="auto">
                                        <span class="text-site-text-muted">"#"</span>
                                        {tag}
                                    </bdi>
                                </span>
                            </h1>
                        </div>
                    </div>
                </header>
                {list}
            </div>
        </div>
    }
}
