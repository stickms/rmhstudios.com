//! The table before it starts and the list of tables (`LobbyPanel.tsx`), the host's computer players (`BotParts.tsx`)
//! and the house rules (`HouseRulesPanel.tsx`).

use kit::{Html, act, html};

use super::menu::backdrop;
use super::parts::{avatar, bot_mark, button, icon, practice_line};
use super::words::{bot_name, bots, error, level, rule_label, seat_name, t};
use super::{Horn, Msg};
use crate::engine::data::RULES;
use crate::engine::protocol::{Lobby, LobbyPlayer};
use crate::engine::rules;

fn you() -> Html {
    html! { span class="ms-1 text-app-text-dim" { (t().s("you-suffix", "(you)")) } }
}

pub fn view(game: &Horn) -> Html {
    let t = t();
    // Nothing is drawn until the hub has said what the table is.
    let Some(lobby) = &game.lobby else { return html! {} };
    let me_id = game.self_id.as_deref();
    let me = lobby.players.iter().find(|p| Some(p.socket_id.as_str()) == me_id);
    let host = game.is_host();
    let ready = lobby.players.iter().filter(|p| p.socket_id != lobby.host_socket_id).all(|p| p.ready);
    let can_start = host && lobby.players.len() as i32 >= RULES.min_players && ready;
    html! {
        div class="ghm-scene app-page app-safe-x" data-key="lobby" {
            (backdrop())
            header class="app-safe-top flex items-center justify-between gap-2 px-4 pt-4" {
                (button("ghost", act(&Msg::Leave)).small().holding(html! { (icon("logOut", "size-3.5", None)) (t.s("leave-table", "Leave")) }))
                (button("ghost", act(&Msg::Rules(true))).small().holding(html! { (t.s("read-rules", "Read the rules")) }))
            }
            main class="mx-auto flex w-full max-w-md grow flex-col gap-4 px-4 py-6" {
                div class="text-center" {
                    p class="text-xs tracking-[0.14em] text-app-text-muted uppercase" { (t.s("table-code", "Table code")) }
                    button type="button" data-do=(act(&Msg::CopyCode)) aria-label=(t.s("copy-code", "Copy the table code"))
                        class="ghm-code mt-1 inline-flex min-h-11 items-center gap-2 rounded-app-sm px-2 py-1 text-3xl font-black tracking-[0.25em] text-app-accent transition-colors hover:bg-app-surface-hover" {
                        (lobby.code)
                        @if game.code_copied > 0 { (icon("check", "size-4 text-app-success", None)) }
                        @else { (icon("copy", "size-4 text-app-text-dim", None)) }
                    }
                    div class="mt-1" {
                        (button("ghost", act(&Msg::CopyLink)).small().holding(html! {
                            @if game.link_copied > 0 { (icon("check", "size-3.5 text-app-success", None)) }
                            @else { (icon("link", "size-3.5", None)) }
                            (t.s("copy-invite-link", "Copy invite link"))
                        }))
                    }
                }
                @if let Some(seconds) = game.countdown {
                    p class="text-center text-2xl font-black text-app-accent" role="status" aria-live="assertive" {
                        (t.with("dealing-in", "Dealing in {{seconds}}…", &[("seconds", &seconds)]))
                    }
                }
                section class="gh-pane p-3.5" data-key="seats" {
                    h2 class="ghm-h2" {
                        (t.with("seats", "Seats {{n}} / {{max}}", &[("n", &lobby.players.len()), ("max", &RULES.max_players)]))
                    }
                    ul class="space-y-1.5" {
                        @for player in &lobby.players { (seat(player, me_id, host)) }
                    }
                }
                (bot_seats(game, lobby))
                @if lobby.practice { (practice_line()) }
                (rules_summary(lobby.rules.as_ref()))
                @if let Some(code) = &game.error {
                    p class="text-center text-sm text-app-danger" role="status" data-key="error" { (error(code)) }
                }
                @if host {
                    div class="grid gap-2" data-key="deal" {
                        (button("primary", act(&Msg::Start)).class("ghm-cta").off(!can_start).holding(html! {
                            (icon("play", "size-4", None)) (t.s("deal", "Deal"))
                        }))
                        label class="flex min-h-11 items-center justify-between gap-2 px-1 text-sm text-app-text-muted" {
                            span { (t.s("public-table", "Listed publicly")) }
                            input type="checkbox" checked[lobby.is_public] data-change=(act(&Msg::Public(!lobby.is_public)))
                                class="size-6 accent-app-accent";
                        }
                        @if !can_start {
                            p class="text-center text-xs text-app-text-dim" {
                                @if (lobby.players.len() as i32) < RULES.min_players {
                                    (t.with("need-players", "Needs {{min}} players.", &[("min", &RULES.min_players)]))
                                } @else {
                                    (t.s("need-ready", "Waiting on the table to be ready."))
                                }
                            }
                        }
                    }
                } @else {
                    @let is = me.is_some_and(|me| me.ready);
                    (button(if is { "secondary" } else { "primary" }, act(&Msg::Ready(!is))).class("ghm-cta").holding(html! {
                        (if is { t.s("unready", "Not ready") } else { t.s("ready-up", "Ready") })
                    }))
                }
                // The host owns the rules, so only the host has the form; everyone reads the result above.
                @if host { (house_rules(game, lobby)) }
            }
        }
    }
}

fn seat(player: &LobbyPlayer, me: Option<&str>, host: bool) -> Html {
    let t = t();
    let name = seat_name(&player.name, player.bot);
    let own = Some(player.socket_id.as_str()) == me;
    html! {
        li class="flex items-center gap-2" data-key=(player.socket_id) {
            (avatar(&name, player.avatar_url.as_deref(), 28, ""))
            span class="min-w-0 grow truncate text-sm" {
                (bot_mark(player.bot.is_some()))
                (name)
                @if own { (you()) }
            }
            @if player.is_host {
                (icon("crown", "size-3.5 shrink-0 text-app-accent", Some(t.s("host-label", "Host"))))
            } @else if player.ready {
                (icon("check", "size-3.5 shrink-0 text-app-success", Some(t.s("ready-label", "Ready"))))
            } @else {
                span class="shrink-0 text-xs text-app-text-dim" { (t.s("waiting-label", "waiting")) }
            }
            @if host && player.bot.is_none() && !own {
                @let label = t.with("kick-label", "Remove {{name}}", &[("name", &player.name)]);
                (button("ghost", act(&Msg::Kick(player.socket_id.clone()))).small().label(&label)
                    .holding(icon("userX", "size-3.5", None)))
            }
        }
    }
}

fn bot_seats(game: &Horn, lobby: &Lobby) -> Html {
    let t = bots();
    let host = game.is_host();
    let seated: Vec<&LobbyPlayer> = lobby.players.iter().filter(|p| p.bot.is_some()).collect();
    let full = lobby.players.len() as i32 >= lobby.max_players;
    // Everyone sees which seats are bots; only the host has the controls.
    if !host && seated.is_empty() {
        return html! {};
    }
    html! {
        section class="gh-pane p-3.5 space-y-3" data-key="bots" {
            h2 class="ghm-h2" { (t.s("bots-heading", "Computer players")) }
            @if seated.is_empty() {
                p class="text-xs text-app-text-muted" { (t.s("bots-empty", "No computer players. Add one to play without waiting for anyone.")) }
            } @else {
                ul class="space-y-1.5" {
                    @for player in &seated {
                        @if let Some(bot) = player.bot {
                            @let name = bot_name(bot);
                            li class="flex items-center gap-2" data-key=(player.socket_id) {
                                span class="min-w-0 grow truncate text-sm" { (bot_mark(true)) (name) }
                                @if host {
                                    @let label = t.with("remove-bot-label", "Remove {{name}}", &[("name", &name)]);
                                    (button("ghost", act(&Msg::RemoveBot(player.socket_id.clone()))).small().label(&label)
                                        .holding(html! { (t.s("remove-bot", "Remove")) }))
                                }
                            }
                        }
                    }
                }
            }
            @if host {
                div class="space-y-2" {
                    fieldset class="m-0 flex flex-wrap gap-1.5 border-0 p-0" {
                        legend class="mb-1 text-xs text-app-text-muted" { (t.s("level-legend", "Level")) }
                        @for option in RULES.bot_levels.iter() {
                            label class="inline-flex min-h-11 cursor-pointer items-center gap-1.5 rounded-app-sm border border-app-border px-3 text-sm has-[:checked]:border-app-accent" {
                                input type="radio" name="gh-bot-level" value=(option.word()) checked[game.level == *option]
                                    data-change=(act(&Msg::Level(*option))) class="size-4 accent-app-accent";
                                (level(*option))
                            }
                        }
                    }
                    (button("secondary", act(&Msg::AddBot)).class("w-full").off(full).holding(html! {
                        (icon("bot", "size-4", None)) (t.s("add-bot", "Add a bot"))
                    }))
                    @if full {
                        p class="text-center text-xs text-app-text-dim" { (t.s("table-full", "The table is full. Remove a bot to seat a person.")) }
                    }
                }
            }
        }
    }
}

/// The rules in force, for everyone at the table: only what differs from the shipped ones.
pub fn rules_summary(raw: Option<&kit::json::Raw>) -> Html {
    let changes = rules::diff(&RULES.defaults, &rules::of(raw));
    if changes.is_empty() {
        return html! {};
    }
    html! {
        div class="space-y-1" data-key="house-rules" {
            h2 class="flex items-center gap-1.5 text-xs font-semibold tracking-[0.14em] text-app-accent uppercase" {
                (icon("wand", "size-3.5", None)) (t().s("house-rules-active", "House rules"))
            }
            ul class="flex flex-wrap gap-1.5" {
                @for change in &changes {
                    li class="rounded-app-sm bg-app-accent-dim px-2 py-0.5 text-xs text-app-text" {
                        (rule_label(&change.key)) ": " strong { (change.to) }
                    }
                }
            }
        }
    }
}

fn house_rules(game: &Horn, lobby: &Lobby) -> Html {
    let t = t();
    html! {
        section class="gh-pane p-3.5 space-y-2.5" data-key="change-rules" data-code=(lobby.code) {
            h2 class="flex items-center gap-1.5 text-xs font-semibold tracking-[0.14em] text-app-text-muted uppercase" {
                (icon("wand", "size-3.5", None)) (t.s("house-rules-title", "Change the rules"))
            }
            p class="text-xs text-app-text-dim" {
                (t.s("house-rules-hint", "Say what is wrong with the game and it will be balanced for you — “the horn is too risky”, “games drag on”, “drop Scry”."))
            }
            form method="dialog" class="flex gap-2" {
                label class="sr-only" for="gh-wish" { (t.s("house-rules-label", "What should change?")) }
                input id="gh-wish" type="text" value=(game.wish) maxlength="400" data-input=(act(&Msg::Wish("$value".into())))
                    placeholder=(t.s("house-rules-placeholder", "What should change?"))
                    class="gh-inset min-w-0 grow px-3 py-2 text-sm text-app-text placeholder:text-app-text-dim focus-visible:border-app-accent";
                (button("primary", act(&Msg::Ask)).submit().off(game.asking || game.wish.trim().is_empty()).holding(html! {
                    (icon("sparkles", "size-4", None))
                    (if game.asking { t.s("house-rules-thinking", "Thinking…") } else { t.s("house-rules-ask", "Ask") })
                }))
            }
            @if let Some(proposal) = &game.proposal {
                div class="space-y-2 border-t border-app-border pt-2.5 arrive" data-key="proposal" {
                    p class="text-sm text-app-text" { (proposal.reasoning) }
                    @if !proposal.changes.is_empty() {
                        ul class="space-y-1 text-xs" {
                            @for change in &proposal.changes {
                                li class="flex items-baseline justify-between gap-2" {
                                    span class="min-w-0 truncate text-app-text-muted" { (rule_label(&change.key)) }
                                    span class="shrink-0 font-mono tabular-nums" {
                                        span class="text-app-text-dim line-through" { (change.from) }
                                        span class="mx-1 text-app-text-dim" { "→" }
                                        span class="font-bold text-app-accent" { (change.to) }
                                    }
                                }
                            }
                        }
                        div class="flex gap-2" {
                            (button("primary", act(&Msg::Apply)).class("grow").holding(html! {
                                (icon("check", "size-4", None)) (t.s("house-rules-apply", "Apply to the table"))
                            }))
                            (button("ghost", act(&Msg::Discard)).holding(html! {
                                (icon("x", "size-4", None)) (t.s("house-rules-discard", "Discard"))
                            }))
                        }
                    }
                    p class="text-[0.6875rem] text-app-text-dim" {
                        @if proposal.source == "ai" { (t.s("house-rules-by-ai", "Balanced by AI.")) }
                        @else { (t.s("house-rules-by-fallback", "Balanced locally — the AI was unavailable.")) }
                    }
                }
            }
        }
    }
}

pub fn browse(game: &Horn) -> Html {
    let t = t();
    html! {
        div class="ghm-scene app-page app-safe-x" data-key="browse" {
            (backdrop())
            header class="app-safe-top flex items-center justify-between gap-2 px-4 pt-4" {
                (button("ghost", act(&Msg::Back)).small().holding(html! { (icon("arrowLeft", "size-3.5", None)) (t.s("back", "Back")) }))
                (button("ghost", act(&Msg::Refresh)).small().holding(html! { (icon("refresh", "size-3.5", None)) (t.s("refresh", "Refresh")) }))
            }
            main class="mx-auto flex w-full max-w-md grow flex-col gap-3 px-4 py-6" {
                h1 class="ghm-title" { (t.s("open-tables", "Open tables")) }
                @if game.browsing {
                    p class="text-sm text-app-text-dim" { (t.s("browsing", "Looking…")) }
                } @else if game.tables.is_empty() {
                    section class="gh-pane p-3.5 text-sm text-app-text-muted arrive" {
                        (t.s("no-tables", "Nobody is hosting right now. Host one and send the code around."))
                    }
                } @else {
                    ul class="space-y-2 arrive" {
                        @for entry in &game.tables {
                            li data-key=(entry.code) class=(if game.new_tables.contains(&entry.code) { "arrive" } else { "" }) {
                                section class="gh-fill p-3.5 flex items-center gap-3" {
                                    span class="min-w-0 grow" {
                                        span class="block font-mono text-sm tracking-[0.2em] text-app-accent" { (entry.code) }
                                        span class="block truncate text-xs text-app-text-muted" {
                                            (t.with("hosted-by", "Hosted by {{name}}", &[("name", &entry.host_name)]))
                                        }
                                    }
                                    span class="shrink-0 text-xs text-app-text-muted tabular-nums" {
                                        @if entry.bots > 0 {
                                            (bots().count("lobby-people", "{{count}} person", "{{count}} people", i64::from(entry.player_count - entry.bots)))
                                            ", "
                                            (bots().count("lobby-bots", "{{count}} bot", "{{count}} bots", i64::from(entry.bots)))
                                        } @else {
                                            (entry.player_count) "/" (entry.max_players)
                                        }
                                    }
                                    (button("secondary", act(&Msg::Join(entry.code.clone()))).small().holding(html! { (t.s("join", "Join")) }))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
