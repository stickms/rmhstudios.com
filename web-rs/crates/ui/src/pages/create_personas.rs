//! /create/personas (`app/routes/_site/create/personas.tsx`, `PersonasTab.tsx`): the casting board. Characters hang as
//! numbered headshots, a member's own first, and casting a new one fills in its headshot as it is written.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::{Address, segment};
use crate::calc::html::apart;
use crate::calc::store::coins;
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::viewer::Viewer;

#[derive(Deserialize)]
struct Found {
    personas: Vec<Persona>,
    mine: Vec<Persona>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Persona {
    id: String,
    name: String,
    tagline: Option<String>,
    emoji: Option<String>,
    avatar_url: Option<String>,
    chat_count: i64,
    is_public: Option<bool>,
    owner: Option<Owner>,
}

#[derive(Deserialize)]
struct Owner {
    name: Option<String>,
    handle: Option<String>,
}

const SORTS: [&str; 3] = ["best", "popular", "newest"];

fn sorted(address: &Address) -> &'static str {
    address.query("sort").and_then(|s| SORTS.into_iter().find(|known| *known == s)).unwrap_or("best")
}

pub(super) fn asks(address: &Address) -> Vec<String> {
    vec![["/api/personas?sort=", sorted(address)].concat()]
}

fn headshot(persona: Persona) -> impl IntoView + use<> {
    let t = use_t("feed");
    let chats = use_t("builds")
        .count("chats-count", "{{n}} chat", "{{n}} chats", persona.chat_count.unsigned_abs() as usize)
        .replace("{{n}}", &coins(Locale::current().code, persona.chat_count));
    let art = match persona.avatar_url.filter(|url| !url.is_empty()) {
        Some(url) => {
            view! { <img src=url alt="" width="480" height="600" loading="lazy" decoding="async"/> }.into_any()
        }
        None => match persona.emoji.filter(|e| !e.is_empty()) {
            Some(emoji) => view! { <span class="pc-shot__emoji" aria-hidden="true">{emoji}</span> }.into_any(),
            None => icon(Icon::Bot, "pc-shot__bot").into_any(),
        },
    };
    let by = persona.owner.map(|owner| {
        let name = owner.name.or(owner.handle).unwrap_or_else(|| t.s("someone", "Someone").to_owned());
        let said = t.with("by-owner", "by {{owner}}", &[("owner", &apart(name))]).into_owned();
        view! { <span dir="auto">{said}</span> }
    });
    view! {
        <li class="pc-shot">
            <a href=localized(&["/personas/", &segment(&persona.id)].concat())>
                <span class="pc-shot__art">{art}</span>
                <span class="pc-shot__name" dir="auto">{persona.name}</span>
                {persona
                    .tagline
                    .filter(|s| !s.is_empty())
                    .map(|s| view! { <span class="pc-shot__said" dir="auto">{s}</span> })}
                <span class="pc-shot__meta">
                    <span dir="auto">{chats}</span>
                    {(persona.is_public == Some(false))
                        .then(|| view! { <span class="pc-shot__private">{icon(Icon::Lock, "")} {t.s("private", "Private")}</span> })}
                    {by}
                </span>
            </a>
        </li>
    }
}

/// A member's own, then everyone's.
fn board(found: Found) -> AnyView {
    let t = use_t("feed");
    let mine = (!found.mine.is_empty()).then(|| {
        view! {
            <section class="pc-row" aria-labelledby="pc-mine">
                <h2 id="pc-mine">{t.s("your-personas", "Your personas")}</h2>
                <ol class="pc-shots">{found.mine.into_iter().map(headshot).collect_view()}</ol>
            </section>
        }
    });
    let all = if found.personas.is_empty() {
        view! {
            <div class="pc-none">
                <p>{t.s("no-personas-yet", "No personas yet — create the first!")}</p>
                <ol aria-hidden="true"><li></li><li></li><li></li></ol>
            </div>
        }
        .into_any()
    } else {
        view! { <ol class="pc-shots" data-list>{found.personas.into_iter().map(headshot).collect_view()}</ol> }
            .into_any()
    };
    view! {
        {mine}
        <section class="pc-row" aria-labelledby="pc-all">
            <h2 id="pc-all">{use_t("builds").s("personas-everyone", "Everyone's characters")}</h2>
            {all}
        </section>
    }
    .into_any()
}

/// The casting sheet, and beside it the headshot it makes.
fn casting() -> impl IntoView + use<> {
    let t = use_t("feed");
    let field = |name: &'static str, label: &'static str, most: &'static str, least: Option<&'static str>| {
        view! {
            <label class="pc-field">
                <span>{label}</span>
                <input data-slot="input" name=name maxlength=most minlength=least autocomplete="off" dir="auto"/>
            </label>
        }
    };
    view! {
        <form class="pc-cast" id="pc-cast" aria-labelledby="pc-cast-title" hidden novalidate>
            <div class="pc-cast__fields">
                <h2 id="pc-cast-title">{t.s("new-persona", "New persona")}</h2>
                <div class="pc-cast__who">
                    <label class="pc-field pc-field--emoji">
                        <span>{t.s("emoji-label", "Emoji")}</span>
                        <input data-slot="input" name="emoji" maxlength="4" placeholder="🤖" autocomplete="off"/>
                    </label>
                    {field("name", t.s("name-placeholder", "Name"), "40", Some("2"))}
                </div>
                {field("tagline", t.s("tagline-placeholder", "Short tagline (optional)"), "120", None)}
                <label class="pc-field">
                    <span>{t.s("system-prompt-label", "Personality and instructions")}</span>
                    <textarea
                        name="systemPrompt"
                        maxlength="2000"
                        rows="4"
                        dir="auto"
                        placeholder=t.s(
                            "system-prompt-placeholder",
                            "Personality & instructions — who is this character, how do they talk, what do they know?",
                        )
                    ></textarea>
                </label>
                {field("greeting", t.s("greeting-placeholder", "Opening greeting (optional)"), "500", None)}
                <p class="pc-need" id="pc-need">
                    {use_t("builds").s("persona-needs", "A name of 2 letters or more and 10 characters of instructions are needed.")}
                </p>
                <p class="pc-said" role="alert" data-fallback=t.s("could-not-create", "Could not create")></p>
                <div class="pc-cast__run">
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        class=Variant::Default.class(Size::Default)
                        data-public
                        aria-pressed="true"
                    >
                        <span class="pc-when-public">{icon(Icon::Globe, "")} {t.s("public", "Public")}</span>
                        <span class="pc-when-private">{icon(Icon::Lock, "")} {t.s("private-label", "Private")}</span>
                    </button>
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="primary"
                        class=Variant::Primary.class(Size::Default)
                        aria-describedby="pc-need"
                        disabled
                    >
                        {t.s("create-persona", "Create persona")}
                    </button>
                </div>
            </div>
            <div class="pc-proof" aria-hidden="true">
                <span class="pc-shot__art"><span class="pc-shot__emoji" data-show="emoji" data-empty="🤖">"🤖"</span></span>
                <span class="pc-shot__name" dir="auto" data-show="name" data-empty=t.s("name-placeholder", "Name")>
                    {t.s("name-placeholder", "Name")}
                </span>
                <span class="pc-shot__said" dir="auto" data-show="tagline" data-empty=""></span>
            </div>
        </form>
    }
}

pub(super) fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(board(answers.found(0)?))
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let body = if early() { None } else { Some(board(answers.found(0)?)) };
    let member = use_context::<StoredValue<Viewer>>().is_some_and(|v| v.with_value(|v| v.user.is_some()));
    let t = use_t("feed");
    let b = use_t("builds");
    let sorts = [
        ("best", b.s("sort-best", "Best")),
        ("popular", b.s("sort-popular", "Popular")),
        ("newest", b.s("sort-newest", "Newest")),
    ];
    let order = sorted(address);
    drawn(view! {
        <div data-slot="site-main-column" class="cr-page st-page w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="cr-head">
                <h1 class="cr-title" style=crate::layout::poster(use_t("feed").s("create", "Create"))>{use_t("feed").s("create", "Create")}</h1>
            </header>
            {super::create::studio_tabs("/create/personas")}
            <div class="cr-body" data-gallery="/api/rs/personas">
                <section class="pc-call" aria-labelledby="pc-title">
                    <h2 id="pc-title">{b.s("casting-title", "Casting call")}</h2>
                    <p>{b.s("casting-note", "Characters with their own voice. Chat with one, or cast your own.")}</p>
                    {if member {
                        view! {
                            <button
                                type="button"
                                data-slot="button"
                                data-variant="primary"
                                class=Variant::Primary.class(Size::Default)
                                data-new
                                aria-expanded="false"
                                aria-controls="pc-cast"
                            >
                                {t.s("new-persona", "New persona")}
                            </button>
                        }
                        .into_any()
                    } else {
                        view! {
                            <a
                                data-slot="button"
                                data-variant="primary"
                                class=Variant::Primary.class(Size::Default)
                                href="/login?callbackURL=%2Fcreate%2Fpersonas"
                            >
                                {b.s("casting-sign-in", "Sign in to cast a character")}
                            </a>
                        }
                        .into_any()
                    }}
                    <select data-slot="select" class="cr-sort" aria-label=b.s("sort-label", "Sort")>
                        {sorts.map(|(id, label)| view! { <option value=id selected={id == order}>{label}</option> })}
                    </select>
                </section>
                {member.then(casting)}
                <div class="cr-found" data-busy-words=b.s("loading", "Loading…")>
                    {match body {
                        Some(board) => board,
                        None => view! { <Waiting count=6 class="pc-shots" height="18rem"/> }.into_any(),
                    }}
                </div>
                <p class="cr-more" role="status" hidden></p>
            </div>
        </div>
    })
}
