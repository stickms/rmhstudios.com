//! /spaces/$id (`components/spaces/SpaceRoom.tsx`), drawn as a studio: a lamp that says whether it is on air, as large
//! as the room, the people listening round it, and the chat beside it. `browser/spaces.rs` joins the hub.
//! A site admin also has the button that moderates the room.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::{Address, segment};
use crate::avatar::{initials_of, proxied};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::layout::poster;
use crate::link::localized;
use crate::ui::{EmptyState, Size, Variant};
use crate::viewer::use_user;

pub const REACTIONS: [&str; 6] = ["❤️", "🔥", "👏", "😂", "🎉", "😮"];

#[derive(Deserialize, Default)]
#[serde(default)]
struct Who {
    name: Option<String>,
    image: Option<String>,
    handle: Option<String>,
    id: String,
}

#[derive(Deserialize)]
struct Community {
    id: String,
    slug: String,
    name: String,
}

#[derive(Deserialize)]
struct Pinned {
    kind: String,
    #[serde(rename = "ref")]
    to: String,
}

#[derive(Deserialize)]
struct Line {
    body: String,
    author: Who,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Space {
    id: String,
    host_id: String,
    title: String,
    status: String,
    pinned: Option<Pinned>,
    record_chat: bool,
    host: Who,
    community: Option<Community>,
    #[serde(default)]
    transcript: Option<Vec<Line>>,
}

#[derive(Deserialize)]
struct Found {
    space: Space,
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/spaces/", &segment(address.param("id"))].concat()]
}

fn face(name: &str, image: Option<&str>) -> AnyView {
    match image.filter(|i| !i.is_empty() && *i != "/images/social/default_avatar.png") {
        Some(image) => {
            view! { <img src=proxied(image, 64) alt="" width="32" height="32" loading="lazy" decoding="async" /> }
                .into_any()
        }
        None => view! { <span>{initials_of(name)}</span> }.into_any(),
    }
}

/// The pin's own words and where it leads.
pub fn pinned_to(kind: &str, to: &str) -> String {
    match kind {
        "url" => to.to_owned(),
        "post" => ["/post/", to].concat(),
        _ => ["/rmhtube/", to].concat(),
    }
}

fn button(act: &'static str, variant: Variant, words: &str, extra: &'static str) -> impl IntoView + use<> {
    view! {
        <button
            type="button"
            data-slot="button"
            data-variant=variant.name()
            class=[extra, " ", variant.class(Size::Sm)].concat().trim_start().to_owned()
            data-act=act
        >
            {words.to_owned()}
        </button>
    }
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("site");
    let path = ["/spaces/", &segment(address.param("id"))].concat();
    let user = use_user();
    let admin = user.as_ref().is_some_and(|u| u.is_admin);
    let space = match answers.said::<Found>(0)? {
        Said::Found(found) => found.space,
        Said::Missing => {
            let title = t.s("space-title-fallback", "Live Space");
            let head = Head {
                title: "Space not found | RMH Studios".to_owned(),
                description: "This Space does not exist, or it is not open to you.".to_owned(),
                path,
                noindex: true,
                ..Head::default()
            };
            let view = view! {
                <div data-slot="site-main-column" class="sp-page">
                    <h1 class="sp-title" style=poster(title)>{title}</h1>
                    <EmptyState title=t.s("space-missing", "This Space does not exist")>
                        <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Sm) href=localized("/")>
                            {t.s("space-back", "Back")}
                        </a>
                    </EmptyState>
                </div>
            };
            return Some(drawn(view)?.with_head(head).with_status(404));
        }
    };
    let member = user.is_some();
    let viewer = user.map(|u| u.id).unwrap_or_default();
    let is_host = member && viewer == space.host_id;
    let by =
        space.host.name.clone().filter(|n| !n.is_empty()).or_else(|| space.host.handle.clone()).unwrap_or_default();
    let head = Head {
        title: format!("{} | RMH Studios", space.title),
        description: format!("{}: a live audio room hosted by {by} on RMH Studios.", space.title),
        path: path.clone(),
        ..Head::default()
    };
    let (back_to, back_words) = match &space.community {
        Some(community) => (["/c/", &segment(&community.slug)].concat(), community.name.clone()),
        None => ("/".to_owned(), t.s("space-back", "Back").to_owned()),
    };
    let (origin, origin_id) = match &space.community {
        Some(community) => ("community", community.id.clone()),
        None => ("profile", space.id.clone()),
    };
    let width = poster(&space.title);
    let host_href = localized(
        &["/u/", &segment(space.host.handle.as_deref().filter(|h| !h.is_empty()).unwrap_or(&space.host.id))].concat(),
    );
    let pinned = space.pinned.as_ref().map(|p| {
        let (label, href) = (
            match p.kind.as_str() {
                "url" => t.s("space-pinned-link", "Pinned link"),
                "post" => t.s("space-pinned-post", "Pinned post"),
                _ => t.s("space-pinned-tube", "Watch party"),
            },
            pinned_to(&p.kind, &p.to),
        );
        let outside = p.kind == "url";
        let href = if outside { href } else { localized(&href) };
        // A pin is a stranger's address: only a web one is made a link.
        let safe = !outside || href.starts_with("https://") || href.starts_with("http://");
        let link = if safe {
            view! {
                <a href=href target=outside.then_some("_blank") rel=outside.then_some("noopener noreferrer nofollow")>
                    {p.to.clone()}
                </a>
            }
            .into_any()
        } else {
            view! { <span>{p.to.clone()}</span> }.into_any()
        };
        view! {
            <p class="sp-pin-label">{icon(Icon::Pin, "")} <span data-pin-label>{label}</span></p>
            {link}
        }
    });
    let no_pin = pinned.is_none();
    let transcript = space.transcript.unwrap_or_default();
    let empty = match (space.status.as_str(), space.record_chat, transcript.is_empty()) {
        ("ENDED", false, _) => t.s("space-chat-not-recorded", "This Space's chat wasn't recorded."),
        ("ENDED", true, true) => t.s("space-no-transcript", "No messages were recorded."),
        ("SCHEDULED", ..) => t.s("space-not-started", "This Space has not started yet."),
        ("ENDED", ..) => "",
        _ => t.s("space-say-hi", "Be the first to say something."),
    };
    let lines = transcript
        .iter()
        .map(|line| {
            let name = line.author.name.clone().unwrap_or_else(|| t.s("space-player", "Player").to_owned());
            view! {
                <li>
                    <span class="sp-face" aria-hidden="true">{face(&name, line.author.image.as_deref())}</span>
                    <p>
                        <b dir="auto">{name.clone()}</b>
                        " "
                        <span dir="auto">{line.body.clone()}</span>
                    </p>
                </li>
            }
        })
        .collect_view();
    let say = t.s("space-message-placeholder", "Say something…");
    let sign_in = t.s("space-sign-in-to-chat", "Sign in to chat");
    let react = t.s("space-react-with", "React");
    let pin_words = t.s("space-pin-placeholder", "Pin a link (URL)…");
    let safety = use_t("f-safety");
    let slow_words = serde_json::json!({
        "new": safety.s("slow-new-account", "Chat is paused for brand-new accounts while the room is busy."),
        "wait": safety.s("slow-wait", "Slow mode: wait {{seconds}}s to send again"),
        "active": safety.s("slow-active", "Slow mode is on ({{seconds}}s between messages)"),
        "off": safety.s("slow-off", "Slow mode is off"),
    })
    .to_string();
    let choices = [0u32, 5, 10, 30, 60, 300].map(|seconds| {
        let words = match seconds {
            0 => safety.s("slow-choice-off", "Off").to_owned(),
            60.. => safety.s("slow-choice-min", "{{minutes}} min").replace("{{minutes}}", &(seconds / 60).to_string()),
            _ => safety.s("slow-choice-sec", "{{seconds}}s").replace("{{seconds}}", &seconds.to_string()),
        };
        view! { <option value=seconds.to_string()>{words}</option> }
    });
    let voice = (member).then(|| {
        let group = use_t("c-groupcall");
        let words = serde_json::json!({
            "empty": group.s("voice-room-empty", "No one is talking yet"),
            "one": group.s("participants_one", "{{count}} person"),
            "many": group.s("participants_other", "{{count}} people"),
            "in": group.s("voice-room-joined", "You're in"),
            "join": group.s("join-voice", "Join voice"),
            "start": group.s("start-voice", "Start voice"),
            "full": group.s("room-full", "This call is full — it holds up to {{max}} people.").replace("{{max}}", "8"),
        })
        .to_string();
        let name = group.s("voice-room", "Voice room");
        view! {
            <section class="sp-voice sp-live-only sp-waiting" data-voice=words aria-label=name>
                <span aria-hidden="true">{icon(Icon::Volume2, "")}</span>
                <p>
                    <b>{name}</b>
                    <span data-voice-said></span>
                </p>
                <span class="sp-faces" data-voice-faces aria-hidden="true"></span>
                <span data-voice-in></span>
                <button
                    type="button"
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Sm)
                    data-act="voice"
                ></button>
            </section>
        }
    });
    let view = view! {
        <div
            data-slot="site-main-column"
            class="sp-page"
            data-space=space.id.clone()
            data-status=space.status.clone()
            data-host=is_host.to_string()
            data-viewer=viewer
            data-origin=origin
            data-origin-id=origin_id
            data-record=space.record_chat.to_string()
        >
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <span hidden="" data-shell-globe="off"></span>
            <section class="sp-studio">
                <a class="sp-back" href=localized(&back_to)>
                    {icon(Icon::ArrowLeft, "rtl:-scale-x-100")}
                    <span dir="auto">{back_words}</span>
                </a>
                <p class="sp-air" role="status">
                    <i aria-hidden="true"></i>
                    <span class="sp-on-live">{t.s("space-status-live", "Live")}</span>
                    <span class="sp-on-scheduled">{t.s("space-status-scheduled", "Scheduled")}</span>
                    <span class="sp-on-ended">{t.s("space-status-ended", "Ended")}</span>
                </p>
                <h1 class="sp-title" style=width dir="auto">{space.title.clone()}</h1>
                <p class="sp-host">
                    <a href=host_href>
                        <span class="sp-face" aria-hidden="true">{face(&by, space.host.image.as_deref())}</span>
                        <bdi>{by.clone()}</bdi>
                    </a>
                </p>
                {(is_host || admin)
                    .then(|| {
                        let hosts = is_host
                            .then(|| {
                                view! {
                                    {button("live", Variant::Primary, t.s("space-go-live", "Go live"), "sp-sched-only")}
                                    {button("end", Variant::Danger, t.s("space-end", "End"), "sp-live-only")}
                                }
                            });
                        // The server checks the admin again; this only offers it.
                        let moderate = admin
                            .then(|| {
                                view! {
                                    <button
                                        type="button"
                                        data-slot="button"
                                        data-variant="danger"
                                        class=Variant::Danger.class(Size::Sm)
                                        data-act="moderate"
                                        data-title=space.title.clone()
                                    >
                                        {icon(Icon::ShieldAlert, "")}
                                        {use_t("c-moderation").s("moderate-button", "Moderate")}
                                    </button>
                                }
                            });
                        view! { <div class="sp-acts">{hosts} {moderate}</div> }
                    })}
                <div class="sp-audience sp-not-ended">
                    <span aria-hidden="true">{icon(Icon::Users, "")}</span>
                    <b data-count>"0"</b>
                    <ul data-people></ul>
                </div>
                {voice}
                <div class="sp-pinned" data-pinned hidden=no_pin
                    data-link=t.s("space-pinned-link", "Pinned link")
                    data-post=t.s("space-pinned-post", "Pinned post")
                    data-tube=t.s("space-pinned-tube", "Watch party")
                >
                    {pinned}
                </div>
                {is_host
                    .then(|| {
                        view! {
                            <form class="sp-pin sp-live-only" data-pin>
                                <input data-slot="input" aria-label=pin_words placeholder=pin_words />
                                <button
                                    type="submit"
                                    data-slot="button"
                                    data-variant="default"
                                    class=Variant::Default.class(Size::Sm)
                                >
                                    {t.s("space-pin", "Pin")}
                                </button>
                                {button("unpin", Variant::Ghost, t.s("space-unpin", "Unpin"), "")}
                            </form>
                        }
                    })}
            </section>
            <section class="sp-chat">
                <div class="sp-log" data-log aria-live="polite">
                    <ol data-lines data-player=t.s("space-player", "Player")>{lines}</ol>
                    <p
                        class="sp-none"
                        data-none
                        data-ended=t.s("space-ended", "This Space has ended")
                        data-live=t.s("space-say-hi", "Be the first to say something.")
                        hidden=empty.is_empty()
                    >
                        {empty}
                    </p>
                </div>
                <div class="sp-bursts" data-bursts aria-hidden="true"></div>
                <div class="sp-dock sp-live-only">
                    <div class="sp-reactions">
                        {REACTIONS
                            .map(|emoji| {
                                view! {
                                    <button
                                        type="button"
                                        data-react=emoji
                                        aria-label=format!("{react} {emoji}")
                                        disabled=!member
                                    >
                                        {emoji}
                                    </button>
                                }
                            })}
                    </div>
                    <div class="sp-slow" data-slow=slow_words role="status" hidden=!is_host>
                        <span aria-hidden="true">{icon(Icon::Timer, "")}</span>
                        <span data-slow-said>{safety.s("slow-off", "Slow mode is off")}</span>
                        {is_host
                            .then(|| {
                                view! {
                                    <select
                                        data-slot="select"
                                        data-slow-set
                                        aria-label=safety.s("slow-set-label", "Slow mode cooldown")
                                    >
                                        {choices}
                                    </select>
                                }
                            })}
                    </div>
                    <form class="sp-say" data-say>
                        <input
                            data-slot="input"
                            maxlength="500"
                            aria-label=say
                            placeholder=if member { say } else { sign_in }
                            disabled
                        />
                        <button
                            type="submit"
                            data-slot="button"
                            data-variant="primary"
                            class=Variant::Primary.class(Size::IconSm)
                            aria-label=t.s("space-send", "Send")
                            disabled
                        >
                            {icon(Icon::Send, "rtl:-scale-x-100")}
                        </button>
                    </form>
                </div>
            </section>
        </div>
    };
    Some(drawn(view)?.with_head(head))
}
