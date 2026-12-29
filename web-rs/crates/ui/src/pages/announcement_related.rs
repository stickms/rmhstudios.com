//! The posts about the sitewide announcement, for the dialog to take in
//! (`components/announcements/AnnouncementRelatedPosts.tsx`).

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::{Address, segment};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::ui::{Badges, Post, PostCard};
use crate::viewer::use_user;

#[derive(Deserialize)]
struct Related {
    items: Vec<Post>,
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/blog/", &segment(address.param("slug")), "/related"].concat()]
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let items = answers.found::<Related>(0).map(|r| r.items).unwrap_or_default();
    let now = Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    );
    let reader = use_user().map(|user| user.id);
    let items: Vec<_> = items.into_iter().filter(|post| post.can_draw(reader.as_deref(), now)).collect();
    provide_context(Arc::new(Badges::default()));
    drawn(view(items, now))
}

fn view(items: Vec<Post>, now: Moment) -> impl IntoView {
    let title = use_t("feed").s("related-posts", "Related posts");
    (!items.is_empty()).then(|| {
        let count = items.len().to_string();
        let cards = items.iter().map(|post| view! { <PostCard post=post now=now /> }).collect_view();
        view! {
            <section aria-labelledby="related-posts" class="border-t border-site-border pt-5 arrive">
                <h2 id="related-posts" class="t-heading">
                    {title}
                    <span class="t-meta ms-2">{count}</span>
                </h2>
                <div class="spine mt-2">{cards}</div>
            </section>
        }
    })
}
