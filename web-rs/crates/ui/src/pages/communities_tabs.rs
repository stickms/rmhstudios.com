//! The directory's other tabs: events (`EventsColumn.tsx`) and spaces (`SpacesColumn.tsx`).
//! `browser/community_tabs.rs` answers, hosts and starts.

use leptos::prelude::*;
use serde::Deserialize;

use super::Answers;
use super::community_tabs::events::{self, Listed};
use super::community_tabs::{button, timed};
use crate::address::{Address, segment};
use crate::avatar::UserAvatar;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::ui::{EmptyState, PageTabs, Tab};
use crate::viewer::use_user;

/// `?list=` of the events tab: whose events.
fn list(address: &Address) -> &'static str {
    match address.query("list") {
        Some("communities") => "communities",
        Some("mine") => "mine",
        _ => "upcoming",
    }
}

pub(super) fn asks(tab: &str, address: &Address) -> Vec<String> {
    match tab {
        "events" if list(address) == "upcoming" => vec!["/api/events?updates=1".to_owned()],
        "spaces" => vec!["/api/spaces/live".to_owned()],
        _ => Vec::new(),
    }
}

/// A member's own lists.
pub fn member_asks(address: &Address) -> Vec<String> {
    let scope = list(address);
    match address.query("tab") {
        Some("events") if scope != "upcoming" => vec![["/api/events?updates=1&scope=", scope].concat()],
        _ => Vec::new(),
    }
}

pub(super) fn events(address: &Address, answers: &Answers) -> Option<AnyView> {
    let t = use_t("site");
    let viewer = use_user();
    let shown = list(address);
    let tabs = [
        ("events-tab-upcoming", "Upcoming", "upcoming"),
        ("events-tab-communities", "My communities", "communities"),
        ("events-tab-mine", "RSVP'd", "mine"),
    ]
    .map(|(key, english, id)| Tab {
        label: t.s(key, english).to_owned(),
        to: match id {
            "upcoming" => "/communities?tab=events".to_owned(),
            _ => ["/communities?tab=events&list=", id].concat(),
        },
        current: id == shown,
    });
    let signed_out = viewer.is_none() && shown != "upcoming";
    let body = if early() {
        view! { <Waiting count=4 class="ct-events ct-wide" height="17rem" /> }.into_any()
    } else if signed_out {
        let to = "/login?callbackURL=%2Fcommunities%3Ftab%3Devents";
        view! {
            <EmptyState title=t.s("sign-in-to-see-events", "Sign in to see your events").to_owned()>
                <a
                    data-slot="button"
                    data-variant="primary"
                    data-size="default"
                    class=Variant::Primary.class(Size::Default)
                    href=localized(to)
                >
                    {t.s("sign-in", "Sign in")}
                </a>
            </EmptyState>
        }
        .into_any()
    } else {
        let listed: Listed = answers.found(0)?;
        if listed.events.is_empty() {
            let words = match shown {
                "mine" => t.s("no-rsvp-events", "You haven't RSVP'd to any upcoming events yet."),
                "communities" => t.s("no-community-events", "No upcoming events in your communities."),
                _ => t.s("no-upcoming-events-yet", "No upcoming events yet. Yours can be the first."),
            };
            let act = match viewer {
                Some(_) => button(Variant::Primary, "host", t.s("new-button", "New")).into_any(),
                None => sign_in_link(t.s("sign-in", "Sign in"), "/login?callbackURL=%2Fcommunities%3Ftab%3Devents"),
            };
            open_place(Icon::CalendarPlus, words, Some(act))
        } else {
            let now = Moment::from_ms(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
            );
            view! { <div class="ct-wide">{events::rows(listed, viewer.as_ref(), now)}</div> }.into_any()
        }
    };
    Some(
        view! {
            <div id="communities-panel-events" class="ct" data-ctabs=(!early()).then_some("")>
                <div class="ct-between">
                    <PageTabs label=t.s("events-filters", "Event filters") tabs=tabs.into_iter().collect() />
                    <div class="ct-acts">
                        <a
                            data-slot="button"
                            data-variant="ghost"
                            data-size="sm"
                            class=Variant::Ghost.class(Size::Sm)
                            href=localized("/calendar")
                        >
                            {icon(Icon::CalendarDays, "h-4 w-4")}
                            " "
                            {t.s("events-calendar-link", "Calendar")}
                        </a>
                        {viewer.is_some().then(|| button(Variant::Default, "host", t.s("new-button", "New")))}
                    </div>
                </div>
                {body}
                {viewer.is_some().then(|| events::composer(None))}
            </div>
        }
        .into_any(),
    )
}

fn sign_in_link(word: &str, to: &str) -> AnyView {
    view! {
        <a
            data-slot="button"
            data-variant="primary"
            data-size="default"
            class=Variant::Primary.class(Size::Default)
            href=localized(to)
        >
            {word.to_owned()}
        </a>
    }
    .into_any()
}

/// An empty list: its first place at the size of a full one, the way to fill it inside, and the places after it.
fn open_place(mark: Icon, words: &str, act: Option<AnyView>) -> AnyView {
    view! {
        <div class="ct-open ct-wide">
            <div class="ct-open__first">
                {icon(mark, "ct-open__mark")}
                <p>{words.to_owned()}</p>
                {act}
            </div>
            <div class="ct-open__next" aria-hidden="true"></div>
            <div class="ct-open__next" aria-hidden="true"></div>
        </div>
    }
    .into_any()
}

#[derive(Deserialize)]
struct Live {
    spaces: Vec<Space>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Space {
    id: String,
    #[serde(default)]
    title: String,
    host: Host,
    community: Option<Community>,
    #[serde(default)]
    voice_count: usize,
    #[serde(default)]
    voice_only: bool,
    audience_count: Option<usize>,
    started_at: Option<String>,
}

#[derive(Deserialize)]
struct Host {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
struct Community {
    slug: String,
    name: String,
}

pub(super) fn spaces(answers: &Answers) -> Option<AnyView> {
    let t = use_t("site");
    let title = t.s("spaces-create-placeholder", "Give your Space a title…");
    let start = match use_user() {
        Some(_) => view! {
            <form class="ct-row" data-form="space" data-say-failed=t.s("space-create-failed", "Could not start the Space.")>
                <input class="ct-input" name="title" maxlength="120" placeholder=title aria-label=title />
                <button
                    type="submit"
                    data-slot="button"
                    data-variant="default"
                    data-size="default"
                    class=Variant::Default.class(Size::Default)
                    disabled
                >
                    {icon(Icon::Plus, "h-4 w-4")}
                    " "
                    {t.s("spaces-create-cta", "Start")}
                </button>
            </form>
        }
        .into_any(),
        None => view! { <p class="ct-quiet">{t.s("spaces-signin", "Sign in to start a Space.")}</p> }.into_any(),
    };
    let body = if early() {
        view! { <Waiting count=4 class="ct-events" height="6rem" /> }.into_any()
    } else {
        let live: Live = answers.found(0)?;
        match live.spaces.is_empty() {
            true => match use_user() {
                Some(_) => {
                    open_place(Icon::Mic, t.s("spaces-none-live", "No live Spaces right now. Start one above."), None)
                }
                None => open_place(
                    Icon::Mic,
                    t.s("spaces-none-live-visitor", "No live Spaces right now."),
                    Some(sign_in_link(t.s("sign-in", "Sign in"), "/login?callbackURL=%2Fcommunities%3Ftab%3Dspaces")),
                ),
            },
            false => {
                let rows = live.spaces.into_iter().map(space).collect_view();
                view! { <ul class="ct-events">{rows}</ul> }.into_any()
            }
        }
    };
    Some(
        view! {
            <div id="communities-panel-spaces" class="ct ct-spaces" data-ctabs=(!early()).then_some("")>
                {start}
                <section aria-labelledby="spaces-live-heading">
                    <h2 id="spaces-live-heading" class="t-label ct-live">
                        <span aria-hidden="true"></span>
                        {t.s("live-now", "Live now")}
                    </h2>
                    {body}
                </section>
            </div>
        }
        .into_any(),
    )
}

fn space(s: Space) -> impl IntoView {
    let t = use_t("site");
    let host = s.host.name.clone().or_else(|| s.host.handle.clone());
    let host = host.unwrap_or_else(|| t.s("space-fallback-host", "Space").to_owned());
    let community = s.community.as_ref();
    let to = match community {
        Some(community) if s.voice_only => ["/c/", &segment(&community.slug)].concat(),
        _ => ["/spaces/", &segment(&s.id)].concat(),
    };
    let title = match s.voice_only {
        true => {
            let name = community.map(|c| c.name.as_str()).unwrap_or_default();
            t.s("space-voice-room-title", "Voice room in {{community}}").replace("{{community}}", name)
        }
        false => s.title.clone(),
    };
    let hosted = match community {
        Some(c) => t
            .s("space-hosted-by-in", "Hosted by {{host}} in {{community}}")
            .replace("{{community}}", &c.name)
            .replace("{{host}}", &host),
        None => t.s("space-hosted-by", "Hosted by {{host}}").replace("{{host}}", &host),
    };
    let voices = (s.voice_count > 0).then(|| {
        let n = t.count("space-in-voice", "{{count}} in voice", "{{count}} in voice", s.voice_count);
        view! { <span>{icon(Icon::Mic, "h-3.5 w-3.5")} " " {n.into_owned()}</span> }
    });
    let listening = s.audience_count.map(|count| {
        let n = t.count("space-listening", "{{count}} listening", "{{count}} listening", count);
        view! { <span>{icon(Icon::Users, "h-3.5 w-3.5")} " " {n.into_owned()}</span> }
    });
    let since = s.started_at.as_deref().map(|at| {
        view! {
            <span>
                {icon(Icon::Clock, "h-3.5 w-3.5")} " "
                {timed(t.s("space-started", "Started {{when}}"), &[("when", at, "ago")], None)}
            </span>
        }
    });
    view! {
        <li class="ct-space">
            <UserAvatar src=s.host.image size=56 fallback_name=host initials=true />
            <div class="ct-who">
                <h3 class="ct-title">
                    <a href=localized(&to) dir="auto">{title}</a>
                    " "
                    <span class="ct-tag">{t.s("space-live-tag", "Live")}</span>
                </h3>
                <p class="ct-quiet">{hosted}</p>
                <p class="t-meta ct-acts">{voices} {listening} {since}</p>
            </div>
            <a
                data-slot="button"
                data-variant="default"
                data-size="sm"
                class=Variant::Default.class(Size::Sm)
                href=localized(&to)
            >
                {t.s("space-join", "Join")}
            </a>
        </li>
    }
}
