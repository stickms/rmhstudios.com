//! A community's other tabs (events, hall of fame, challenge, census, top contributors) and what is being read
//! together, for visitors and members (`components/communities/`). `browser/community_tabs.rs` makes them work, and
//! asks the server for a panel again after it changed something.

mod census;
mod challenge;
pub(super) mod events;

use leptos::prelude::*;
use serde::Deserialize;

use super::Answers;
use super::community::{Ctx, FIRST, Person, name_of, posts};
use crate::address::{Address, segment};
use crate::avatar::UserAvatar;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{EmptyState, Post};

/// What `tab` is drawn from. The answers start at `community::FIRST`.
pub(super) fn asks(tab: &str, address: &Address) -> Vec<String> {
    let of = |rest: &str| ["/api/communities/", &segment(address.param("slug")), rest].concat();
    match tab {
        "events" => ["/events?updates=1", "/events?when=past&updates=1"].map(of).into(),
        "fame" => match address.query("cursor") {
            Some(cursor) => vec![of(&["/starboard?cursor=", &segment(cursor)].concat())],
            None => vec![of("/starboard")],
        },
        "top" => vec![of("/contributors")],
        _ => Vec::new(),
    }
}

/// A line with moments in it, each `(name, ISO time, style)` filling `{{name}}`. Written in UTC here, and again in the
/// reader's zone and language by the browser. `tz` is a zone the moments are said in instead of the reader's.
pub(super) fn timed(line: &str, moments: &[(&str, &str, &str)], tz: Option<&str>) -> AnyView {
    let mut said = line.to_owned();
    let mut when = Vec::new();
    for (name, iso, style) in moments {
        said = said.replace(&["{{", name, "}}"].concat(), &written(iso, style));
        when.push([*name, style, iso].join("|"));
    }
    view! {
        <span data-when=when.join(";") data-line=line.to_owned() data-tz=tz.map(str::to_owned)>
            {said}
        </span>
    }
    .into_any()
}

/// What the server says of a moment, not knowing the reader's zone.
fn written(iso: &str, style: &str) -> String {
    let Some(at) = Moment::read(iso) else { return iso.to_owned() };
    let day = at.day(Day::Medium);
    match style {
        "date" | "day" => day,
        _ => [day.as_str(), ", ", iso.get(11..16).unwrap_or_default(), " UTC"].concat(),
    }
}

/// A button the browser finds by `act`.
pub(super) fn button(variant: Variant, act: &'static str, label: impl Into<String>) -> impl IntoView {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant.name()
            data-size="sm"
            class=variant.class(Size::Sm)
            data-act=act
        >
            <span data-slot="button-label" class="contents">
                {label.into()}
            </span>
        </button>
    }
}

/// The wrapper the browser works on.
fn panel(ctx: &Ctx, body: AnyView) -> AnyView {
    view! {
        <div class="ct" data-ctabs data-slug=ctx.slug.clone() data-community=ctx.id.clone()>
            {body}
        </div>
    }
    .into_any()
}

/// The read-along under way, above the tabs.
pub(super) fn reading(ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ReadAlong {
        id: String,
        book_title: String,
        status: String,
        part_count: usize,
        opened_count: usize,
        next_opens_at: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct List {
        read_alongs: Vec<ReadAlong>,
    }
    let list: List = answers.found(5)?;
    let rows: Vec<_> = list.read_alongs.into_iter().filter(|r| r.status != "done").collect();
    if rows.is_empty() {
        return Some(().into_any());
    }
    let t = use_t("read-alongs");
    let rows = rows
        .into_iter()
        .map(|r| {
            let to = ["/c/", &segment(&ctx.slug), "/read/", &segment(&r.id)].concat();
            let progress = t.with(
                "line-progress",
                "{{opened}} of {{total}} parts",
                &[("opened", &r.opened_count), ("total", &r.part_count)],
            );
            let next = match (r.status.as_str(), &r.next_opens_at) {
                ("paused", _) => Some(t.s("line-paused", "paused").into_any()),
                (_, Some(at)) => Some(timed(t.s("line-next", "next part {{date}}"), &[("date", at, "datetime")], None)),
                _ => None,
            };
            view! {
                <li>
                    <a class="underline" href=localized(&to) dir="auto">{r.book_title}</a>
                    <span class="t-meta">
                        " · " {progress.into_owned()} {next.map(|next| view! { " · " {next} })}
                    </span>
                </li>
            }
        })
        .collect_view();
    Some(
        view! {
            <section class="ct-reading" aria-label=t.s("line-label", "Reading together")>
                <h2 class="t-label">{t.s("line-heading", "Reading together")}</h2>
                <ul>{rows}</ul>
            </section>
        }
        .into_any(),
    )
}

pub(super) fn events(ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    let upcoming: events::Listed = answers.found(FIRST)?;
    let past: events::Listed = answers.found(FIRST + 1)?;
    Some(panel(ctx, events::community(ctx, upcoming, past)))
}

pub(super) fn challenge(ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    Some(panel(ctx, challenge::draw(ctx, answers)?))
}

pub(super) fn census(ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    Some(panel(ctx, census::draw(ctx, answers)?))
}

pub(super) fn fame(ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Starred {
        items: Vec<Post>,
        next_cursor: Option<String>,
        threshold: usize,
    }
    let plus = use_t("f-communities-plus");
    let starred: Starred = answers.found(FIRST)?;
    let hint = plus.with(
        "fame-hint",
        "Posts that collect {{n}} or more ⭐ reactions land here.",
        &[("n", &starred.threshold)],
    );
    let list = match starred.items.is_empty() {
        true => view! {
            <EmptyState
                title=plus.s("fame-empty", "No hall of fame posts yet").to_owned()
                description=plus.s("fame-empty-desc", "React with ⭐ on a great post to help it get here.").to_owned()
            />
        }
        .into_any(),
        false => view! { <div data-fame>{posts(&starred.items, ctx.now)?}</div> }.into_any(),
    };
    let more = starred.next_cursor.map(|cursor| {
        view! {
            <div class="ct-more" data-cursor=cursor>
                {button(Variant::Default, "more", plus.s("load-more", "Load more"))}
            </div>
        }
    });
    Some(panel(ctx, view! { <p class="t-meta">{hint.into_owned()}</p>{list}{more} }.into_any()))
}

pub(super) fn top(ctx: &Ctx, answers: &Answers) -> Option<AnyView> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Contributor {
        user: Option<Person>,
        #[serde(default)]
        star_posts: usize,
        #[serde(default)]
        challenge_wins: usize,
        #[serde(default)]
        score: usize,
        #[serde(default)]
        role_tags: Vec<String>,
    }
    #[derive(Deserialize)]
    struct Top {
        contributors: Vec<Contributor>,
    }
    let plus = use_t("f-communities-plus");
    let top: Top = answers.found(FIRST)?;
    if top.contributors.is_empty() {
        let title = plus.s("top-empty", "No top contributors yet").to_owned();
        let hint = plus.s("top-empty-desc", "Hall of fame posts and challenge wins earn a place here. Updated daily.");
        return Some(panel(ctx, view! { <EmptyState title=title description=hint.to_owned() /> }.into_any()));
    }
    let rows = top
        .contributors
        .into_iter()
        .map(|c| {
            let stats = plus.with(
                "top-stats",
                "{{stars}} hall of fame posts · {{wins}} challenge wins",
                &[("stars", &c.star_posts), ("wins", &c.challenge_wins)],
            );
            let name = name_of(use_t("feed"), c.user.as_ref());
            let to = c.user.as_ref().and_then(|u| u.handle.clone().or_else(|| u.id.clone()));
            let image = c.user.and_then(|u| u.image);
            let tags = c.role_tags.into_iter().map(|tag| view! { <span class="ct-tag">{tag}</span> }).collect_view();
            view! {
                <li>
                    <UserAvatar src=image size=36 fallback_name=name.clone() initials=true />
                    <div class="ct-who">
                        {match to {
                            Some(to) => {
                                view! {
                                    <a class="ct-name" href=localized(&["/u/", &segment(&to)].concat())>
                                        <bdi>{name}</bdi>
                                    </a>
                                }
                                    .into_any()
                            }
                            None => view! { <bdi class="ct-name">{name}</bdi> }.into_any(),
                        }}
                        <p class="t-meta">{stats.into_owned()}</p>
                        <p class="ct-tags">{tags}</p>
                    </div>
                    <strong class="ct-score">{c.score}</strong>
                </li>
            }
        })
        .collect_view();
    let hint = plus.s("top-hint", "Ranked by hall of fame posts and challenge wins, not post counts. Updated daily.");
    Some(panel(ctx, view! { <p class="t-meta">{hint}</p><ol class="ct-top">{rows}</ol> }.into_any()))
}
