//! A person's post in the home feed (`components/feed/FeedRow.tsx`). It is not the post card: one stretch link lies over
//! the text and pictures, and the actions are beside it.

use leptos::prelude::*;

use super::Reader;
use crate::avatar::UserAvatar;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::post::{actions, automated, badge, fill, mark, media, name_of, plus, preview_place, take};
use crate::ui::{Post, RelativeTime, User};

/// The text in pieces, each a #tag or @mention (true) or plain words.
fn pieces(text: &str) -> Vec<(bool, &str)> {
    let mut out = Vec::new();
    let mut plain = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, sign)) = chars.next() {
        if sign != '#' && sign != '@' {
            continue;
        }
        let mut end = at + 1;
        while let Some((next, _)) = chars.next_if(|(_, c)| c.is_ascii_alphanumeric() || *c == '_') {
            end = next + 1;
        }
        if end == at + 1 {
            continue;
        }
        if at > plain {
            out.push((false, &text[plain..at]));
        }
        out.push((true, &text[at..end]));
        plain = end;
    }
    if plain < text.len() {
        out.push((false, &text[plain..]));
    }
    out
}

/// `linkifyTags`: #tags and @mentions are links, and everything else, web addresses too, is text.
fn linkify(text: &str) -> Vec<AnyView> {
    let piece = |(linked, words): (bool, &str)| {
        if !linked {
            return words.to_owned().into_any();
        }
        let (sign, name) = words.split_at(1);
        let to = [if sign == "#" { "/tag/" } else { "/u/" }, name].concat();
        view! {
            <a href=localized(&to) class="lq-post__tag">
                <bdi>{words.to_owned()}</bdi>
            </a>
        }
        .into_any()
    };
    pieces(text).into_iter().map(piece).collect()
}

fn byline(user: Option<&User>, name: &str, meta: &str, at: Option<Moment>) -> AnyView {
    let t = use_t("feed");
    let cosmetics = user.and_then(|u| u.cosmetics.as_ref());
    let style = cosmetics.and_then(|c| c.name_color.as_ref()).and_then(|paint| match (&paint.gradient, &paint.color) {
        (Some(gradient), _) => Some(
            ["background-image:", gradient, ";-webkit-background-clip:text;background-clip:text;color:transparent"]
                .concat(),
        ),
        (None, Some(color)) => Some(["color:", color].concat()),
        (None, None) => None,
    });
    let handle = user.and_then(|u| u.handle.as_deref()).filter(|h| !h.is_empty());
    let time = at.map(|at| {
        view! {
            {handle.map(|_| " · ")}
            <RelativeTime at=at />
        }
    });
    view! {
        <span class="lq-post__by">
            <bdi id=[meta, "-n"].concat() class="lq-post__name" style=style data-slot="author-name">
                {name.to_owned()}
            </bdi>
            {cosmetics.and_then(|c| c.badge.as_ref()).and_then(badge)}
            {user.is_some_and(|u| u.is_verified).then(|| mark(Icon::BadgeCheck, t.s("verified", "Verified")))}
            {user.is_some_and(|u| u.is_bot).then(automated)}
            <span id=[meta, "-m"].concat() class="lq-post__meta">
                {handle.map(|handle| view! { <bdi>{["@", handle].concat()}</bdi> })}
                {time}
            </span>
        </span>
    }
    .into_any()
}

pub fn row(item: &Post, reader: Option<&Reader>, first: bool, now: Moment) -> AnyView {
    let t = use_t("feed");
    let user = item.user.as_ref();
    let actual = item.actual_id.as_deref().unwrap_or(&item.id);
    let to = item.href.clone().filter(|href| !href.is_empty()).unwrap_or_else(|| match user {
        Some(user) => {
            let who = user.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&user.id);
            ["/u/", who, "/post/", actual].concat()
        }
        None => "/".to_owned(),
    });
    // A warning's reason stands in for the text and media, but not for the author or for who asked to see them.
    let reason = item.content_warning.as_deref().map(str::trim).filter(|reason| !reason.is_empty());
    let exempt = reader.is_some_and(|r| r.show_warned || user.is_some_and(|u| u.id == r.id));
    let covered = reason.filter(|_| !exempt);
    let words = item.content.as_deref().unwrap_or_default();
    // The first link of a post with no media of its own unfurls under it.
    let link = (covered.is_none()
        && !item.locked
        && item.poll.is_none()
        && item.gif_url.is_none()
        && item.image_urls.is_empty())
    .then(|| crate::ui::post::first_url(words))
    .flatten();
    let shown = link.map_or(words, |url| crate::ui::post::without_link(words, url));

    let name = user
        .and_then(|u| name_of(u).or(u.handle.as_deref().filter(|h| !h.is_empty())))
        .unwrap_or_else(|| t.s("someone", "Someone"));
    let key = ["hr-", &item.id].concat();
    let text_id = (covered.is_none() && !shown.is_empty()).then(|| [&key, "-b"].concat());
    let mut named = [&key, "-n ", &key, "-m"].concat();
    if let Some(id) = &text_id {
        named = [&named, " ", id].concat();
    }
    let hit = if to.starts_with("http") {
        view! {
            <a href=to.clone() class="lq-post__hit" target="_blank" rel="noopener noreferrer" aria-labelledby=named></a>
        }
        .into_any()
    } else {
        view! { <a href=localized(&to) class="lq-post__hit" aria-labelledby=named></a> }.into_any()
    };
    let body = match covered {
        Some(reason) => view! {
            <p class="lq-post__body break-words">
                <span class="t-label me-2">{use_t("content-warnings").s("covered-kicker", "Content warning")}</span>
                {reason.to_owned()}
            </p>
        }
        .into_any(),
        None => text_id
            .map(|id| {
                view! {
                    <p id=id dir="auto" class="lq-post__body line-clamp-5 break-words whitespace-pre-wrap">
                        {linkify(shown)}
                    </p>
                }
            })
            .into_any(),
    };
    let pictures = (covered.is_none() && (item.gif_url.is_some() || !item.image_urls.is_empty())).then(|| {
        if item.is_sensitive {
            view! {
                <div class="feed-media__frame feed-media__frame--cover mt-4">
                    {icon(Icon::EyeOff, "size-4")}
                    {t.s("sensitive-content", "Sensitive content")}
                </div>
            }
            .into_any()
        } else {
            media(item, &item.image_urls, None, Some(first))
        }
    });
    let avatar_name = user.and_then(|u| name_of(u).or(u.handle.as_deref())).map(str::to_owned);
    let picture = user.and_then(|u| u.image.clone());
    let flair = fill(user.and_then(|u| u.cosmetics.as_ref()).and_then(|c| c.post_flair.as_ref())).map(
        |paint| view! { <span aria-hidden="true" class="post-flair" style=["background:", paint].concat()></span> },
    );
    let menu = item.deleted_at.is_none().then(|| {
        let label = t.s("post-actions", "Post actions");
        view! {
            <div
                class="feed-row__menu"
                data-by=user.map(|u| u.id.clone())
                data-name=avatar_name.clone()
                data-saved=item.bookmarked.then_some("")
                data-poll-open=item
                    .poll
                    .as_ref()
                    .is_some_and(|p| {
                        !p.ended
                            && p.closes_at.as_deref().and_then(Moment::read).is_none_or(|at| at.ms() > now.ms())
                    })
                    .then_some("")
            >
                <button
                    type="button"
                    data-slot="feed-action"
                    data-act="menu"
                    aria-label=label
                    title=label
                    class="feed-action feed-action--icon"
                    aria-haspopup="menu"
                    aria-expanded="false"
                >
                    {icon(Icon::Ellipsis, "feed-action__icon")}
                </button>
            </div>
        }
    });
    let plus = (!item.locked && (item.series_id.is_some() || item.expires_at.is_some()))
        .then(|| plus(item.series_id.is_some(), item.expires_at.as_deref()));
    view! {
        <article
            class="spine-item lq-post"
            // What the caught-up mark is placed by (`browser/home/caught.rs`).
            data-at=item.created_at.clone()
            data-feed-post=item.id.clone()
            data-post=actual.to_owned()
            data-to=to
            tabindex="-1"
        >
            {flair}
            <div class="lq-post__link">
                {hit}
                <span class="lq-post__ava" aria-hidden="true">
                    <UserAvatar src=picture size=40 initials=true fallback_name=avatar_name.clone().unwrap_or_default() />
                </span>
                <div class="lq-post__main">
                    {byline(user, name, &key, Moment::read(&item.created_at))}
                    {body}
                    {pictures}
                </div>
            </div>
            {menu}
            <div class="lq-post__tail">
                {link.map(preview_place)}
                {(item.is_take && !item.locked).then(take)}
                {plus}
                {actions(item, reader.is_some_and(|r| r.hide_counts))}
            </div>
        </article>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_and_mentions_are_cut_out_of_the_text() {
        assert_eq!(
            pieces("é #tag, a@b # @"),
            [(false, "é "), (true, "#tag"), (false, ", a"), (true, "@b"), (false, " # @")]
        );
    }
}
