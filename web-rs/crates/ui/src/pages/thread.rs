//! A thread (`/thread/:rootId`, `components/feed/ThreadView.tsx`): the author's posts, oldest first, down one line. Each
//! stands beside its number, set far larger than anything on it, so where one is in the telling is plain.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, segment};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{Badges, Post, PostCard};
use crate::viewer::use_user;

#[derive(Deserialize)]
struct Thread {
    items: Vec<Post>,
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/feed/thread/", &segment(address.param("rootId"))].concat()]
}

pub fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let thread: Thread = answers.found(0)?;
    let badges: Badges = answers.found(1).unwrap_or_default();
    provide_context(Arc::new(badges));
    let now = Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    );
    let reader = use_user().map(|user| user.id);
    // A thread with a post left out would not be the thread: one that only React draws leaves the page to it.
    if !thread.items.iter().all(|post| post.can_draw(reader.as_deref(), now)) {
        return None;
    }
    let head = head(thread.items.first()?);
    drawn(view(&thread.items, now)).map(|page| page.with_head(head))
}

/// React's head (`app/routes/_site/thread/$rootId.tsx`): the opening post, canonical at its permalink.
fn head(root: &Post) -> Head {
    let user = root.user.as_ref();
    let author = user.and_then(|u| u.name.as_deref()).filter(|n| !n.is_empty()).unwrap_or("Someone");
    let body = if root.locked { "" } else { root.content.as_deref().unwrap_or_default().trim() };
    let snippet = if body.chars().count() > 120 {
        body.chars().take(119).chain(['…']).collect()
    } else {
        body.to_owned()
    };
    let title = if snippet.is_empty() {
        "Thread | RMH Studios".to_owned()
    } else {
        format!("{author}: \"{snippet}\" | RMH Studios")
    };
    let description =
        if snippet.is_empty() { format!("A thread by {author} on RMH Studios.") } else { snippet.clone() };
    let canonical = user
        .and_then(|u| u.handle.as_deref())
        .filter(|h| !h.is_empty())
        .map(|handle| ["/u/", &segment(handle), "/post/", &root.id].concat());
    Head {
        title,
        description,
        path: ["/thread/", &root.id].concat(),
        kind: "article",
        hidden: canonical.is_none(),
        no_canonical: canonical.is_none(),
        canonical,
        image: Some(Image {
            url: ["/api/og/post/", &root.id].concat(),
            size: Some((1200, 630)),
            alt: Some(format!("A thread by {author} on RMH Studios.")),
        }),
        ..Head::default()
    }
}

fn view(items: &[Post], now: Moment) -> impl IntoView + use<> {
    let t = use_t("feed");
    let count = items.len();
    let said = t
        .count("thread-count", "{{n}} post", "{{n}} posts", count)
        .replace("{{n}}", &count.to_string());
    let posts = items
        .iter()
        .enumerate()
        .map(|(at, post)| {
            view! {
                <li>
                    <span class="th-no" aria-hidden="true">{at + 1}</span>
                    <div class="th-post"><PostCard post=post now=now /></div>
                </li>
            }
        })
        .collect_view();
    view! {
        <div data-slot="site-main-column" class="th-page w-full min-w-0 pb-dock" data-thread>
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <a class="th-back" href=localized("/")>{icon(Icon::ArrowLeft, "rtl:-scale-x-100")}<span>{t.s("back", "Back")}</span></a>
            <header class="th-head">
                <h1 class="th-title">{t.s("thread-title", "Thread")}</h1>
                <p class="th-count">{said}</p>
            </header>
            <ol class="th-posts">{posts}</ol>
        </div>
    }
}
