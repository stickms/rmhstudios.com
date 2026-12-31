//! A persona's chat (`/personas/:id`, `components/feed/PersonaChatColumn.tsx`), laid out as a conversation is
//! (`conversation.css`, the route's sheet): the thread scrolls and the field is the foot of the column.
//! What is sent, and the owner's and reader's acts, are `browser/persona.rs`.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, Said, drawn};
use crate::address::{Address, segment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{ButtonLink, EmptyState, Size, Variant};
use crate::viewer::use_user;

#[derive(Deserialize)]
struct Chat {
    persona: Persona,
    #[serde(default)]
    messages: Vec<Message>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Persona {
    id: String,
    name: String,
    tagline: Option<String>,
    greeting: Option<String>,
    emoji: Option<String>,
    avatar_url: Option<String>,
    is_owner: bool,
    #[serde(default)]
    removed_by_moderator: bool,
}

#[derive(Deserialize)]
struct Message {
    role: String,
    content: String,
}

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/personas/", &segment(address.param("id"))].concat()]
}

fn filled(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|v| !v.is_empty())
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let user = use_user();
    let Said::Found(chat) = answers.said::<Chat>(0)? else {
        let view = view! {
            <div data-slot="site-main-column" class="w-full min-w-0 pb-dock">
                <EmptyState title=t.s("persona-not-found", "Persona not found")>
                    <ButtonLink to="/create/personas">{t.s("browse-personas", "Browse personas")}</ButtonLink>
                </EmptyState>
            </div>
        };
        let head = Head {
            title: "Persona | RMH Studios".to_owned(),
            path: address.path.to_string(),
            hidden: true,
            ..Head::default()
        };
        return drawn(view).map(|page| page.with_head(head));
    };
    let admin = user.as_ref().is_some_and(|u| u.is_admin);
    let head = head(&chat.persona);
    drawn(view(chat, user.is_some(), admin)).map(|page| page.with_head(head))
}

fn head(p: &Persona) -> Head {
    let description = filled(&p.tagline)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("Chat with {}, an AI persona on RMH Studios.", p.name));
    Head {
        title: format!("{} — AI persona | RMH Studios", p.name),
        description,
        path: ["/personas/", &segment(&p.id)].concat(),
        image: filled(&p.avatar_url).map(|url| Image {
            url: url.to_owned(),
            size: None,
            alt: Some(format!("{}'s avatar.", p.name)),
        }),
        ..Head::default()
    }
}

/// The persona's picture beside what it says.
fn face(p: &Persona) -> AnyView {
    match (filled(&p.avatar_url), filled(&p.emoji)) {
        (Some(url), _) => view! { <img src=url.to_owned() alt="" loading="lazy" decoding="async" /> }.into_any(),
        (None, Some(emoji)) => emoji.to_owned().into_any(),
        (None, None) => icon(Icon::Bot, "").into_any(),
    }
}

fn bubble(p: &Persona, from: &str, words: String) -> AnyView {
    if from == "user" {
        return view! {
            <div class="conversation__mine"><div dir="auto" class="conversation__bubble t-post whitespace-pre-wrap">{words}</div></div>
        }
        .into_any();
    }
    view! {
        <div class="pc-theirs">
            <div class="pc-face" aria-hidden="true">{face(p)}</div>
            <div dir="auto" class="conversation__theirs t-post min-w-0 whitespace-pre-wrap">{words}</div>
        </div>
    }
    .into_any()
}

fn view(chat: Chat, signed_in: bool, admin: bool) -> impl IntoView {
    let t = use_t("feed");
    let reports = use_t("member-reports");
    let p = chat.persona;
    let greeting =
        filled(&p.greeting).filter(|_| chat.messages.is_empty()).map(|g| bubble(&p, "assistant", g.to_owned()));
    let said = chat.messages.into_iter().map(|m| bubble(&p, &m.role, m.content)).collect_view();
    let message = t.with("message-placeholder", "Message {{name}}…", &[("name", &p.name)]).into_owned();
    let id = p.id.clone();
    let delete = p.is_owner.then(|| {
        let label = t.s("delete-persona", "Delete persona");
        view! {
            <button type="button" class="pc-act" aria-label=label title=label data-pc-delete=t.s("delete-persona-confirm", "Delete this persona?")>
                {icon(Icon::Trash2, "")}
            </button>
        }
    });
    let report = (signed_in && !p.is_owner).then(|| {
        let label = reports.s("report-persona", "Report this persona");
        view! { <button type="button" class="pc-act" aria-label=label title=label data-pc-report="">{icon(Icon::Flag, "")}</button> }
    });
    let moderate = (admin && !p.is_owner).then(|| {
        let words = [p.name.as_str(), "\n", p.tagline.as_deref().unwrap_or_default()].concat();
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="danger"
                data-size="sm"
                class=Variant::Danger.class(Size::Sm)
                data-admin-moderate=p.id.clone()
                data-words=words
            >
                {icon(Icon::ShieldAlert, "")}
                {use_t("c-moderation").s("moderate-button", "Moderate")}
            </button>
        }
    });
    let removed = p.removed_by_moderator.then(|| {
        view! {
            <p class="t-body pc-removed">
                {reports.s("removed-persona", "Removed by a moderator. Only you can see this persona now, and it cannot be made public again.")}
            </p>
        }
    });
    let composer = if signed_in {
        view! {
            <form class="pc-form">
                <textarea
                    dir="auto"
                    rows="1"
                    maxlength="1000"
                    class="pc-field surface-field"
                    aria-label=message.clone()
                    placeholder=message
                ></textarea>
                <button type="submit" class="pc-send" aria-label=t.s("send", "Send") disabled="">{icon(Icon::Send, "rtl:-scale-x-100")}</button>
            </form>
        }
        .into_any()
    } else {
        let to = ["/login?callbackURL=", &format!("/personas/{}", segment(&p.id)).replace('/', "%2F")].concat();
        view! {
            <p class="t-body py-2 text-center text-site-text-muted">
                <a class="font-semibold text-site-text underline" href=localized(&to)>{t.s("sign-in", "Sign in")}</a>
                " "
                {t.with("sign-in-to-chat", "to chat with {{name}}.", &[("name", &p.name)])}
            </p>
        }
        .into_any()
    };
    let typing = view! {
        <template data-pc-typing="">
            <div class="pc-theirs">
                <div class="pc-face" aria-hidden="true">{face(&p)}</div>
                <div class="conversation__theirs t-post text-site-text-muted">{t.s("typing", "typing…")}</div>
            </div>
        </template>
    };
    view! {
        <div
            data-slot="site-main-column"
            class="conversation pc"
            data-persona=id
            data-pc-failed=t.s("chat-error", "Something went wrong")
        >
            <span hidden="" data-shell-globe="off"></span>
            <div class="conversation__head">
                <a class="pc-act" href=localized("/create/personas") aria-label=t.s("back", "Back")>{icon(Icon::ArrowLeft, "rtl:-scale-x-100")}</a>
                <div class="pc-face pc-face--head" aria-hidden="true">{face(&p)}</div>
                <div class="min-w-0 flex-1">
                    <h1 class="pc-name" dir="auto">{p.name.clone()}</h1>
                    {filled(&p.tagline).map(|line| view! { <p class="t-body truncate text-site-text-muted" dir="auto">{line.to_owned()}</p> })}
                </div>
                {delete}
                {report}
                {moderate}
            </div>
            {removed}
            <div class="conversation__thread pc-thread" data-pc-thread="" role="log" aria-live="polite">{greeting}{said}</div>
            <div class="conversation__composer">{composer}</div>
            {typing}
        </div>
    }
}
