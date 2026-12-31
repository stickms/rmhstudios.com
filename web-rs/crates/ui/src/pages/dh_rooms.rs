//! /im/join, /im/join/:code (`components/worlds/WorldInvitePage.tsx`) and /controller/:code
//! (`components/party/ControllerPad.tsx`). `browser/dh_rooms.rs` works them.

use leptos::prelude::*;
use serde_json::Value;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::dh_codes;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::{Size, Variant};
use crate::viewer::use_viewer;

const GAME: &str = "Industrial Messiah";
const GET_GAME: &str = "https://github.com/rmhstudios/industrial-messiah/releases/latest";
const STAND: &str = "orbit-stand flex min-h-dvh flex-col items-center justify-center px-5 py-8";
const INPUT: &str = "flex w-full rounded-site border border-site-border bg-site-surface text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

fn big_button(extra: &str) -> String {
    [&Variant::Primary.class(Size::Default), extra].join(" ")
}

pub fn join(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("pages");
    let head = Head {
        title: "Join a world | RMH Studios".to_owned(),
        description: "Type the join code a friend gave you to get into their Industrial Messiah world.".to_owned(),
        path: address.path.to_string(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    };
    drawn(view! {
        <main class=STAND>
            <form data-dh-join="" novalidate class="w-full max-w-sm space-y-4">
                <h1 class="t-title text-center">{t.s("world-join-title", "Join a world")}</h1>
                <div class="space-y-2">
                    <label for="join-code" class="text-sm font-medium leading-snug tracking-[-0.01em] text-site-text">
                        {t.s("world-join-code", "Join code")}
                    </label>
                    <input
                        id="join-code"
                        placeholder="ABCD-EFGH"
                        dir="ltr"
                        autocomplete="off"
                        autocapitalize="characters"
                        spellcheck="false"
                        autofocus
                        class=[INPUT, " h-12 px-3 text-center font-mono text-lg tracking-widest sm:text-lg"].concat()
                    />
                </div>
                <p id="join-code-error" role="alert" class="text-center text-sm text-site-danger" hidden>
                    {t.s("world-join-code-wrong", "A code has eight letters and digits, like ABCD-EFGH.")}
                </p>
                <button type="submit" class=big_button("w-full")>{t.s("world-join-go", "Find the world")}</button>
            </form>
        </main>
    })
    .map(|page| page.with_head(head))
}

pub fn invite_asks(address: &Address) -> Vec<String> {
    vec![format!("/api/worlds/code/{}", segment(address.param("code")))]
}

pub fn invite(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("pages");
    let answer = answers.0.first()?;
    // A world, nothing by that code, or too many tries. Anything else is the app failing.
    let (world, busy) = match answer.status {
        200 => (Some(serde_json::from_slice::<Value>(&answer.body).ok()?.get("world")?.clone()), false),
        404 | 400 => (None, false),
        429 => (None, true),
        _ => return None,
    };
    let (title, description) = match &world {
        Some(world) => {
            let name = world["name"].as_str()?;
            let owner = world["owner"]["name"].as_str()?;
            (
                format!("Join {name}"),
                format!("{owner} invites you to the world {name} in {GAME}. Add it to your worlds, then play."),
            )
        }
        None => ("World invite".to_owned(), format!("An invite to a world in {GAME} that is no longer there.")),
    };
    let head = Head {
        title: format!("{title} | RMH Studios"),
        description,
        path: address.path.to_string(),
        hidden: true,
        no_canonical: true,
        // The link is the key to the world, so it goes to no other site.
        no_referrer: true,
        ..Head::default()
    };
    let inner = match world {
        Some(world) => {
            let typed = address.param("code");
            let code = dh_codes::show(&dh_codes::read(typed).unwrap_or_else(|| typed.to_owned()));
            found(&world, code)?
        }
        None => view! {
            <div class="space-y-3 text-center">
                <h1 class="t-title">
                    {if busy {
                        t.s("world-invite-busy-title", "Too many tries")
                    } else {
                        t.s("world-invite-gone-title", "No world has this code")
                    }}
                </h1>
                <p class="text-sm text-site-text-muted">
                    {if busy {
                        t.s("world-invite-busy", "Wait a minute, then open the invite again.")
                    } else {
                        t.s(
                            "world-invite-gone",
                            "Its owner may have made a new code or deleted the world. Ask them for a new invite.",
                        )
                    }}
                </p>
                <a href="/im/join" class=big_button("w-full")>{t.s("world-invite-other", "Type another code")}</a>
            </div>
        }
        .into_any(),
    };
    drawn(view! {
        <main class=STAND>
            <div class="w-full max-w-sm space-y-6">{inner}</div>
        </main>
    })
    .map(|page| page.with_head(head))
}

fn found(world: &Value, code: String) -> Option<AnyView> {
    let t = use_t("pages");
    let name = world["name"].as_str()?.to_owned();
    let owner = world["owner"]["name"].as_str()?;
    let whose = t.with("world-invite-owner", "{{owner}}'s world in {{game}}", &[("owner", owner), ("game", GAME)]);
    let playing = if world["running"].as_bool()? {
        let (players, places) = (world["players"].to_string(), world["maxPlayers"].to_string());
        t.with(
            "world-invite-playing",
            "{{players}} of {{places}} playing",
            &[("players", &players), ("places", &places)],
        )
    } else {
        t.s("world-invite-empty", "Nobody is playing right now").to_owned()
    };
    let inside = world["mine"].as_bool()? || world["member"].as_bool()?;
    let locked = world["locked"].as_bool()?;
    let member = use_viewer().with_value(|viewer| viewer.user.is_some());
    let welcome = view! {
        <p role="status" data-dh-inside="" class="flex items-start gap-2 text-sm" hidden=!inside>
            {icon(Icon::Check, "mt-0.5 size-4 shrink-0")}
            {t
                .with(
                    "world-invite-inside",
                    "It is among your worlds. Open {{game}}, choose Online and join it there.",
                    &[("game", GAME)],
                )}
        </p>
    };
    let way = if inside {
        None
    } else if member {
        let password = t.s("world-invite-password", "Password of this world");
        Some(
            view! {
                <form data-dh-enter=code.clone() novalidate class="space-y-3">
                    {locked
                        .then(|| {
                            view! {
                                <div class="relative">
                                    {icon(
                                        Icon::Lock,
                                        "pointer-events-none absolute start-3.5 top-1/2 z-10 size-4 -translate-y-1/2 text-site-text-muted",
                                    )}
                                    <input
                                        type="password"
                                        placeholder=password
                                        aria-label=password
                                        autocomplete="off"
                                        maxlength="64"
                                        class=[INPUT, " h-12 ps-11 pe-4 text-base sm:text-sm"].concat()
                                    />
                                </div>
                            }
                        })}
                    <p id="invite-error" role="alert" class="text-center text-sm text-site-danger" hidden></p>
                    <button type="submit" class=big_button("w-full")>
                        {t.s("world-invite-add", "Add to my worlds")}
                    </button>
                </form>
            }
            .into_any(),
        )
    } else {
        let login = crate::address::href("/login", &[("callbackURL", Some(&format!("/im/join/{code}")))]);
        Some(
            view! {
                <a href=login class=big_button("w-full")>{t.s("world-invite-sign-in", "Sign in to join")}</a>
            }
            .into_any(),
        )
    };
    let copy = t.s("world-invite-copy", "Copy the code");
    Some(
        view! {
            <div class="space-y-2 text-center">
                <h1 class="t-title break-words">{name}</h1>
                <p class="text-sm text-site-text-muted">{whose}</p>
                <p class="inline-flex items-center gap-1.5 text-sm">{icon(Icon::Users, "size-4")}{playing}</p>
            </div>
            {welcome}
            {way}
            <div class="space-y-2 border-t border-site-border pt-4 text-center">
                <p class="text-sm text-site-text-muted">{t.s("world-invite-code", "Or type this code in the game")}</p>
                <p class="flex items-center justify-center gap-1">
                    <span dir="ltr" class="font-mono text-xl font-semibold tracking-widest select-all">
                        {code.clone()}
                    </span>
                    <button
                        type="button"
                        data-dh-copy=code
                        aria-label=copy
                        title=copy
                        class=crate::ui::button::GHOST_ICON_SM
                    >
                        {icon(Icon::Copy, "")}
                    </button>
                </p>
                <p class="text-sm">
                    <a
                        href=GET_GAME
                        class="inline-flex min-h-11 items-center gap-1.5 text-site-text-muted underline underline-offset-4 hover:text-site-text"
                    >
                        {icon(Icon::Download, "size-4")}
                        {t.with("world-invite-get", "Get {{game}}", &[("game", GAME)])}
                    </a>
                </p>
            </div>
        }
        .into_any(),
    )
}

pub fn pad(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("f-party");
    let code = address.param("code").to_uppercase();
    let head = Head {
        title: "Phone Controller | RMH Studios".to_owned(),
        description: "Use your phone as a game controller.".to_owned(),
        path: "/controller".to_owned(),
        noindex: true,
        no_canonical: true,
        ..Head::default()
    };
    const KEY: &str =
        "flex select-none items-center justify-center text-site-text active:bg-site-accent active:text-site-accent-fg";
    let arrow = |button: &'static str, label: &str, sign: &'static str| {
        view! {
            <button type="button" data-pad-key=button aria-label=label.to_owned() class=[KEY, " h-20 w-20 rounded-site"].concat()>
                {sign}
            </button>
        }
    };
    let round = |button: &'static str, label: &str, sign: &'static str, extra: &str| {
        view! {
            <button
                type="button"
                data-pad-key=button
                aria-label=label.to_owned()
                class=[KEY, extra, " h-24 w-24 rounded-full text-xl font-bold"].concat()
            >
                {sign}
            </button>
        }
    };
    let said = [
        ("connecting", t.s("pad-connecting", "Connecting to the screen...")),
        ("full", t.s("pad-full", "This game already has four controllers.")),
        ("closed", t.s("pad-closed", "The screen closed the session.")),
        ("notfound", t.s("pad-notfound", "That code is not active. Scan the QR on the screen again.")),
    ];
    drawn(view! {
        <div data-dh-pad=code>
            <main
                data-pad-wait=""
                class="flex min-h-dvh items-center justify-center bg-site-bg pl-[calc(1.5rem+var(--safe-left))] pr-[calc(1.5rem+var(--safe-right))] py-6 text-center text-site-text"
            >
                {said
                    .into_iter()
                    .map(|(state, words)| view! { <p data-pad-state=state hidden=state != "connecting">{words}</p> })
                    .collect_view()}
            </main>
            <main
                data-pad-play=""
                hidden
                class="relative flex min-h-dvh touch-none select-none items-center justify-between gap-6 bg-site-bg pt-[calc(1.5rem+var(--safe-top))] pr-[calc(1.5rem+var(--safe-right))] pb-[calc(1.5rem+var(--safe-bottom))] pl-[calc(1.5rem+var(--safe-left))] text-site-text"
            >
                <p
                    data-pad-player=""
                    class="absolute left-[calc(0.75rem+var(--safe-left))] top-[calc(0.5rem+var(--safe-top))] text-xs text-site-text-muted"
                ></p>
                <div class="grid grid-cols-3 grid-rows-3 gap-2" style="touch-action:none">
                    <span></span>
                    {arrow("up", t.s("pad-up", "Up"), "▲")}
                    <span></span>
                    {arrow("left", t.s("pad-left", "Left"), "◀")}
                    <span></span>
                    {arrow("right", t.s("pad-right", "Right"), "▶")}
                    <span></span>
                    {arrow("down", t.s("pad-down", "Down"), "▼")}
                    <span></span>
                </div>
                <div class="flex items-end gap-4">
                    {round("b", t.s("pad-b", "Button B"), "B", " mb-10")}
                    {round("a", t.s("pad-a", "Button A"), "A", "")}
                </div>
            </main>
        </div>
    })
    .map(|page| page.with_head(head))
}
