//! /join, where the code of somebody's world is typed, and /join/:code, an invite to it (docs/hosted-worlds.md):
//! `app/routes/join.tsx`, `join_.$code.tsx` and `components/worlds/WorldInvitePage.tsx`. `browser/join.rs` sends the
//! forms and copies the code.
//!
//! The link is the key to the world: the page sends it to no other site and stays out of search.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, drawn};
use crate::address::{Address, segment};
use crate::calc::join_code;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::ui::{Size, Variant};
use crate::viewer::Viewer;

const STAND: &str = "orbit-stand flex min-h-dvh flex-col items-center justify-center px-5 py-8";

/// `Input` of `components/ui/input.tsx`, less its height and text size.
const FIELD: &str = "flex w-full rounded-site border border-site-border bg-site-surface px-3 text-site-text \
    transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted \
    aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

const CELL: &str = "col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]";

fn big() -> String {
    [Variant::Primary.class(Size::Default), " w-full"].concat()
}

pub fn form(address: &Address, _: &Answers) -> Option<Drawn> {
    let t = use_t("pages");
    let view = view! {
        <main class=STAND>
            <form data-world-door novalidate class="w-full max-w-sm space-y-4">
                <h1 class="t-title text-center">{t.s("world-join-title", "Join a world")}</h1>
                <div class="space-y-2">
                    <label
                        data-slot="label"
                        class="text-sm font-medium leading-snug tracking-[-0.01em] text-site-text peer-disabled:cursor-not-allowed peer-disabled:opacity-70"
                        for="join-code"
                    >
                        {t.s("world-join-code", "Join code")}
                    </label>
                    <input
                        data-slot="input"
                        id="join-code"
                        value=""
                        placeholder="ABCD-EFGH"
                        dir="ltr"
                        autocomplete="off"
                        autocapitalize="characters"
                        spellcheck="false"
                        autofocus
                        class=[FIELD, " h-12 text-center font-mono text-lg tracking-widest sm:text-lg"].concat()
                    />
                </div>
                <p id="join-code-error" role="alert" hidden class="text-center text-sm text-site-danger">
                    {t.s("world-join-code-wrong", "A code has eight letters and digits, like ABCD-EFGH.")}
                </p>
                <button data-slot="button" data-variant="primary" data-size="lg" type="submit" class=big()>
                    <span data-slot="button-label" class="contents">
                        {t.s("world-join-go", "Find the world")}
                    </span>
                </button>
            </form>
        </main>
    };
    Some(drawn(view)?.with_head(Head {
        title: "Join a world | RMH Studios".to_owned(),
        description: "Type the join code a friend gave you to get into their world, and add it to your own.".to_owned(),
        path: address.path.to_string(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    }))
}

#[derive(Deserialize)]
struct Looked {
    world: World,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct World {
    game: String,
    name: String,
    owner: Owner,
    locked: bool,
    running: bool,
    players: u32,
    max_players: u32,
    mine: bool,
    member: bool,
}

#[derive(Deserialize)]
struct Owner {
    name: String,
}

struct Game {
    name: &'static str,
    /// Where a player gets it (`downloadPath` in `lib/games/downloads.ts`).
    get: &'static str,
}

/// `WORLD_GAMES` in `lib/worlds/games.ts`.
fn game(id: &str) -> Option<Game> {
    match id {
        "industrial-messiah" => {
            Some(Game { name: "Industrial Messiah", get: "/api/games/industrial-messiah/download" })
        }
        _ => None,
    }
}

/// A code that a path cannot carry is not asked about.
fn asked(address: &Address) -> Option<&str> {
    Some(address.param("code")).filter(|code| !matches!(*code, "." | ".."))
}

/// The lookup React's loader makes, with the same limit on it.
pub fn asks(address: &Address) -> Vec<String> {
    asked(address).map_or_else(Vec::new, |code| vec![["/api/worlds/code/", &segment(code)].concat()])
}

pub fn invite(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("pages");
    let typed = address.param("code");
    let looked = match asked(address) {
        None => Err(false),
        Some(_) => match answers.0.first()?.status {
            429 => Err(true),
            404 => Err(false),
            _ => Ok(answers.found::<Looked>(0)?.world),
        },
    };
    let mut head = Head {
        title: "World invite | RMH Studios".to_owned(),
        description: "An invite to a world in a game, but that world is no longer there.".to_owned(),
        path: address.path.to_string(),
        hidden: true,
        no_canonical: true,
        no_referrer: true,
        ..Head::default()
    };
    let inner = match looked {
        Err(busy) => {
            let (title, said) = if busy {
                (
                    t.s("world-invite-busy-title", "Too many tries"),
                    t.s("world-invite-busy", "Wait a minute, then open the invite again."),
                )
            } else {
                (
                    t.s("world-invite-gone-title", "No world has this code"),
                    t.s(
                        "world-invite-gone",
                        "Its owner may have made a new code or deleted the world. Ask them for a new invite.",
                    ),
                )
            };
            view! {
                <div class="space-y-3 text-center">
                    <h1 class="t-title">{title}</h1>
                    <p class="text-sm text-site-text-muted">{said}</p>
                    <a data-slot="button" data-variant="primary" data-size="lg" class=big() href="/join">
                        {t.s("world-invite-other", "Type another code")}
                    </a>
                </div>
            }
            .into_any()
        }
        Ok(world) => {
            let game = game(&world.game)?;
            head.title = format!("Join {} in {} | RMH Studios", world.name, game.name);
            head.description = format!(
                "{} invites you to play {}. Add {} to your worlds, then find it in the game.",
                world.owner.name, game.name, world.name
            );
            head.path = format!("/join/{typed}");
            head.image = Some(Image {
                url: ["/api/og/world/", &segment(typed)].concat(),
                size: Some((1200, 630)),
                alt: Some(format!("{}: an invite to {}, the world of {}.", game.name, world.name, world.owner.name)),
            });
            found(world, game, join_code::show(&join_code::read(typed).unwrap_or_else(|| typed.to_owned())))
        }
    };
    let view = view! {
        <main class=STAND>
            <div class="w-full max-w-sm space-y-6">{inner}</div>
        </main>
    };
    Some(drawn(view)?.with_head(head))
}

fn found(world: World, game: Game, code: String) -> AnyView {
    let t = use_t("pages");
    let owner = t.with(
        "world-invite-owner",
        "{{owner}}'s world in {{game}}",
        &[("owner", &world.owner.name), ("game", &game.name)],
    );
    let playing = if world.running {
        t.with(
            "world-invite-playing",
            "{{players}} of {{places}} playing",
            &[("players", &world.players), ("places", &world.max_players)],
        )
    } else {
        t.s("world-invite-empty", "Nobody is playing right now").into()
    };
    let inside = world.mine || world.member;
    let signed_in = use_context::<StoredValue<Viewer>>().is_some_and(|v| v.with_value(|v| v.user.is_some()));
    let added = t.with(
        "world-invite-inside",
        "It is among your worlds. Open {{game}}, choose Online and join it there.",
        &[("game", &game.name)],
    );
    let added = move || {
        view! {
            <p role="status" class="flex items-start gap-2 text-sm">
                {icon(Icon::Check, "mt-0.5 size-4 shrink-0")}
                {added}
            </p>
        }
    };
    let way_in = if inside {
        added().into_any()
    } else if signed_in {
        let password = t.s("world-invite-password", "Password of this world");
        view! {
            <form data-enter=code.clone() novalidate class="space-y-3">
                {world
                    .locked
                    .then(|| {
                        view! {
                            <div class="relative">
                                {icon(
                                    Icon::Lock,
                                    "pointer-events-none absolute start-3.5 top-1/2 z-10 size-4 -translate-y-1/2 text-site-text-muted",
                                )}
                                <input
                                    data-slot="input"
                                    type="password"
                                    placeholder=password
                                    aria-label=password
                                    autocomplete="off"
                                    maxlength="64"
                                    class=[FIELD, " text-base sm:text-sm h-12 ps-11 pe-4"].concat()
                                />
                            </div>
                        }
                    })}
                <p id="invite-error" role="alert" hidden class="text-center text-sm text-site-danger"></p>
                <button data-slot="button" data-variant="primary" data-size="lg" type="submit" class=big()>
                    <span data-slot="button-content" class="inline-grid min-w-0 items-center justify-items-center gap-[inherit]">
                        <span class=CELL>{t.s("world-invite-add", "Add to my worlds")}</span>
                        <span class=[CELL, " invisible"].concat() aria-hidden="true">
                            {icon(Icon::Loader2, "")}
                        </span>
                    </span>
                </button>
                // What the browser says about a refusal, and what takes the form's place.
                <template data-said="password_needed">
                    {t.s("world-invite-need-password", "This world has a password. Ask its owner for it.")}
                </template>
                <template data-said="wrong_password">{t.s("world-invite-wrong-password", "That is not the password.")}</template>
                <template data-said="banned">{t.s("world-invite-banned", "The owner has shut you out of this world.")}</template>
                <template data-said="too_many">{t.s("world-invite-too-many", "Too many tries. Wait a few minutes.")}</template>
                <template data-said="">{t.s("generic-error", "Something went wrong. Please try again.")}</template>
                <template data-inside>{added()}</template>
            </form>
        }
        .into_any()
    } else {
        let back = ["/login?callbackURL=", &segment(&["/join/", &code].concat())].concat();
        view! {
            <a data-slot="button" data-variant="primary" data-size="lg" class=big() href=back>
                {t.s("world-invite-sign-in", "Sign in to join")}
            </a>
        }
        .into_any()
    };
    let copy = t.s("world-invite-copy", "Copy the code");
    view! {
        <div class="space-y-2 text-center">
            <h1 class="t-title break-words">{world.name}</h1>
            <p class="text-sm text-site-text-muted">{owner}</p>
            <p class="inline-flex items-center gap-1.5 text-sm">{icon(Icon::Users, "size-4")} {playing}</p>
        </div>
        {way_in}
        <div class="space-y-2 border-t border-site-border pt-4 text-center">
            <p class="text-sm text-site-text-muted">{t.s("world-invite-code", "Or type this code in the game")}</p>
            <p class="flex items-center justify-center gap-1">
                <span dir="ltr" class="font-mono text-xl font-semibold tracking-widest select-all">
                    {code.clone()}
                </span>
                <button
                    data-slot="button"
                    data-variant="ghost"
                    data-size="icon"
                    type="button"
                    class=Variant::Ghost.class(Size::IconSm)
                    aria-label=copy
                    title=copy
                    data-copy-code=code
                >
                    <span data-idle class="contents">{icon(Icon::Copy, "")}</span>
                    <span data-done class="contents" hidden>{icon(Icon::Check, "text-site-success")}</span>
                    <span class="sr-only" role="status" aria-live="polite"></span>
                </button>
            </p>
            <p class="text-sm">
                <a
                    href=game.get
                    class="inline-flex min-h-11 items-center gap-1.5 text-site-text-muted underline underline-offset-4 hover:text-site-text"
                >
                    {icon(Icon::Download, "size-4")}
                    {t.with("world-invite-get", "Get {{game}}", &[("game", &game.name)])}
                </a>
            </p>
        </div>
    }
    .into_any()
}
