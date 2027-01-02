//! The rows of the home feed (`components/feed/HomeFeed.tsx` and the files it draws with).

mod entries;
mod release;
mod row;

use std::sync::Arc;

use leptos::prelude::*;

use crate::dates::Moment;
use crate::i18n::use_t;
use crate::link::localized;
use crate::ui::button::ButtonLink;
use crate::ui::{Post, Size, Variant};

pub use entries::{Density, Entry, build_entries};
pub use release::{Images, blur_image, first_picture, sized};

/// The reader, when signed in, with the two settings that change a row.
pub struct Reader {
    pub id: String,
    pub show_warned: bool,
    pub hide_counts: bool,
}

pub struct Rows {
    pub view: AnyView,
    /// Releases drawn up to the end of this page: the next page's `releases`.
    pub releases: usize,
}

/// Whether the row here is the whole of React's.
pub fn can_draw(item: &Post) -> bool {
    if entries::is_release(item) {
        // A kind this has no words for is React's.
        item.title.is_some() && item.kind.as_deref().is_some_and(release::known)
    } else {
        true
    }
}

/// One page of the feed. `releases` is how many the pages before it showed. The error is the id of an item that cannot
/// be drawn here. Muted words are not asked for: the timeline has already left those posts out.
pub fn rows<'a>(
    items: &'a [Post],
    reader: Option<&Reader>,
    releases: usize,
    caught_up_before: Option<&str>,
    now: Moment,
) -> Result<Rows, &'a str> {
    if let Some(item) = items.iter().find(|item| !can_draw(item)) {
        return Err(&item.id);
    }
    let mut releases = releases;
    let entries = build_entries(items, &mut releases, caught_up_before);
    let mut first = true;
    let drawn: Vec<AnyView> = entries
        .into_iter()
        .map(|entry| {
            let lead = std::mem::replace(&mut first, false);
            match entry {
                Entry::Divider => caught_up(),
                Entry::Shelf(run) => release::shelf(&items[run]),
                Entry::Row(at, density) if entries::is_release(&items[at]) => {
                    release::release(&items[at], density, lead)
                }
                Entry::Row(at, _) => row::row(&items[at], reader, lead, now),
            }
        })
        .collect();
    Ok(Rows { view: drawn.into_any(), releases })
}

fn ripple(rings: u8) -> AnyView {
    view! {
        <span class="lq-ripple" data-rings=rings.to_string() aria-hidden="true">
            <i></i>
            {(rings == 3).then(|| view! { <i></i><i></i> })}
            <b></b>
        </span>
    }
    .into_any()
}

/// `CaughtUpDivider`, before the previous visit's first post. When that visit was is the browser's to say.
pub fn caught_up() -> AnyView {
    let t = use_t("f-feed-plus");
    view! {
        <div
            class="spine-item lq-caught"
            data-dot="false"
            role="separator"
            aria-label=t.s("caught-up-aria", "You are caught up. Older posts follow.")
        >
            {ripple(3)}
            <span class="lq-caught__title">{t.s("caught-up", "You're all caught up")}</span>
            <span class="lq-caught__earlier" aria-hidden="true">{t.s("caught-up-earlier", "Earlier posts")}</span>
        </div>
    }
    .into_any()
}

/// `FeedEnd`: there are no more pages.
pub fn end() -> AnyView {
    let t = use_t("f-feed-plus");
    view! {
        <div class="lq-caught lq-caught--end" role="status">
            {ripple(3)}
            <span class="lq-caught__title">{t.s("feed-end", "That's everything for now")}</span>
            <p class="lq-caught__line">{t.s("feed-end-line", "New posts will land at the top.")}</p>
        </div>
    }
    .into_any()
}

/// `FeedState` for a feed with nothing in it.
pub fn empty(following: bool) -> AnyView {
    let t = use_t("f-feed-plus");
    let line = if following {
        t.s("feed-empty-following", "Posts from people you follow will show up here.")
    } else {
        t.s("feed-empty-line", "Follow a few people and their posts will show up here.")
    };
    view! {
        <div class="lq-caught lq-caught--state" role="status">
            {ripple(1)}
            <span class="lq-caught__title">{t.s("feed-empty-title", "Nothing here yet")}</span>
            <p class="lq-caught__line">{line}</p>
            <ButtonLink to="/explore?q=&tab=top" variant=Variant::Primary size=Size::Sm>
                {t.s("feed-find-people", "Find people to follow")}
            </ButtonLink>
        </div>
    }
    .into_any()
}

/// `SitewideAnnouncementSummary`.
#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Announcement {
    pub slug: String,
    pub title: String,
    pub description: Option<String>,
    pub image: Option<String>,
    pub expires_at: String,
}

/// `SitewideAnnouncementRow`: nothing once it has expired.
pub fn announcement(said: &Announcement, now: Moment) -> Option<AnyView> {
    Moment::read(&said.expires_at).filter(|at| at.ms() > now.ms())?;
    let t = use_t("feed");
    let to: Arc<str> = ["/blog/", &said.slug].concat().into();
    let view = view! {
        <section
            class="spine-item lq-notice home-notice"
            data-dot="false"
            aria-label=t.s("sitewide-announcement-region", "Sitewide announcement")
        >
            <h2 class="t-heading">
                <a href=localized(&to)>{said.title.clone()}</a>
            </h2>
            {said
                .description
                .clone()
                .filter(|text| !text.is_empty())
                .map(|text| view! { <p class="t-body mt-1 line-clamp-3 text-site-text-muted">{text}</p> })}
            {said
                .image
                .clone()
                .filter(|src| !src.is_empty())
                .map(|src| {
                    view! {
                        <img
                            src=src
                            alt=""
                            loading="lazy"
                            decoding="async"
                            class="mt-3 aspect-video w-full rounded-site border border-site-border bg-site-bg-subtle object-cover"
                        />
                    }
                })}
            <div class="mt-3">
                <ButtonLink to=to.to_string() size=Size::Sm>
                    {t.s("sitewide-read-full-post", "Read full post")}
                </ButtonLink>
            </div>
        </section>
    };
    Some(view.into_any())
}
