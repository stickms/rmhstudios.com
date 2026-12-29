//! `/` (`app/routes/_site/index.tsx`): the feed column only.
//!
//! Not finished, so left to React unless `WEB_RS_UNFINISHED` is set: the hero, the stations, what's new, the tabs, the
//! composer and the next page.

use std::sync::Arc;

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn, tag::unfinished};
use crate::address::Address;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::ui::feed::{self, Announcement, Images, Reader};
use crate::ui::{Badges, Post};
use crate::viewer::use_user;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Timeline {
    items: Vec<Post>,
    has_more: bool,
}

#[derive(Deserialize)]
struct Notice {
    announcement: Option<Announcement>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    show_content_warnings: bool,
    hide_counts_in_feed: bool,
}

/// What the build lists for this page (`scripts/web-rs/data.ts`, `feed`).
#[derive(Deserialize, Default)]
struct Art {
    badges: Badges,
    images: Images,
}

pub fn asks(_: &Address) -> Vec<String> {
    // Nothing is asked for a page React is going to draw.
    if !unfinished() {
        return Vec::new();
    }
    // The first page is the size React's loader asks for.
    vec!["/api/rmharks?limit=15".to_owned(), "/api/sitewide-announcement".to_owned()]
}

pub fn member_asks(_: &Address) -> Vec<String> {
    if !unfinished() {
        return Vec::new();
    }
    vec!["/api/settings/content-warnings".to_owned(), "/api/settings/quiet-counts".to_owned()]
}

pub fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    if !unfinished() {
        return None;
    }
    let timeline: Timeline = answers.found(0)?;
    // The build's list comes last, after what only a member is asked for.
    let art: Art = answers.found(answers.0.len().checked_sub(1)?).unwrap_or_default();
    provide_context(Arc::new(art.badges));
    provide_context(Arc::new(art.images));
    let reader = use_user().map(|user| {
        // Until a setting is read, warned posts are covered and counts are shown, as in React.
        let warnings: Settings = answers.found(2).unwrap_or_default();
        let quiet: Settings = answers.found(3).unwrap_or_default();
        Reader { id: user.id, show_warned: warnings.show_content_warnings, hide_counts: quiet.hide_counts_in_feed }
    });
    let now = Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    );
    let notice =
        answers.found::<Notice>(1).and_then(|said| said.announcement).and_then(|said| feed::announcement(&said, now));
    let posts = if timeline.items.is_empty() {
        feed::empty(false)
    } else {
        let rows = feed::rows(&timeline.items, reader.as_ref(), 0, None, now).ok()?;
        let label = use_t("feed").s("feed", "Feed");
        view! {
            <div role="feed" aria-label=label class="lq-stream arrive">
                {rows.view}
            </div>
            {(!timeline.has_more).then(feed::end)}
        }
        .into_any()
    };
    drawn(view! {
        <div data-slot="site-main-column" class="w-full min-w-0 pb-dock">
            {notice}
            <div class="spine">{posts}</div>
        </div>
    })
}
