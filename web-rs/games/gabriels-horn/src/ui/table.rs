//! The table (`TableScreen.tsx`, `TableLog.tsx`, `TableChat.tsx`): drawn from what this seat was sent and nothing
//! else. In order of need: what is happening, the dice, who is here, the decision, the hand, the record.

use kit::{Html, act, html};

use super::lobby::rules_summary;
use super::parts::{avatar, bot_mark, button, card_face, dice, icon, practice_line};
use super::words::{bot_name, effect_description, effect_label, seat_name, t};
use super::{Horn, Msg};
use crate::engine::data::{Effect, RULES};
use crate::engine::deck::{effect_of, needs_target};
use crate::engine::protocol::{LogEntry, Player, View};
use crate::engine::rules;

fn name_of<'a>(view: &'a View, id: Option<&str>) -> Option<&'a Player> {
    view.players.iter().find(|p| Some(p.socket_id.as_str()) == id)
}

fn called(player: Option<&Player>) -> String {
    player.map_or_else(String::new, |p| seat_name(&p.name, p.bot).into_owned())
}

fn headline(view: &View, mine: bool) -> String {
    let t = t();
    let name = called(name_of(view, Some(&view.active_socket_id)));
    let them = |key, english| t.with(key, english, &[("name", &name)]).into_owned();
    match view.phase.as_str() {
        "action" if mine => t.s("phase-action-you", "Your turn. Play cards, then roll.").to_owned(),
        "action" => them("phase-action-them", "{{name}} is deciding."),
        "claim" if mine => t.s("phase-claim-you", "Listening. What did you roll?").to_owned(),
        "claim" => them("phase-claim-them", "{{name}} cannot see the dice. Tell them a total."),
        "call" if mine => t.s("phase-call-you", "Pick somebody. Truth, or lie?").to_owned(),
        "call" => them("phase-call-them", "{{name}} is choosing who to call."),
        "reveal" => t.s("phase-reveal", "Dice up.").to_owned(),
        "final" if mine => t.s("phase-final-you", "Your last turn. Cards only.").to_owned(),
        "final" => them("phase-final-them", "{{name}} is taking their last turn."),
        _ => t.s("phase-over", "Counting hands.").to_owned(),
    }
}

fn roster(view: &View) -> Html {
    let t = t();
    html! {
        ul class="app-scroll-x flex gap-2 pb-1" data-key="roster" {
            @for player in &view.players {
                @let name = seat_name(&player.name, player.bot);
                li data-key=(player.socket_id) class={ "gh-fill flex w-20 shrink-0 flex-col items-center gap-1 p-2 text-center "
                    (if player.socket_id == view.active_socket_id { "border-app-accent" } else { "" }) } {
                    (avatar(&name, player.avatar_url.as_deref(), 30, if player.connected { "" } else { "opacity-40" }))
                    span class="w-full truncate text-xs text-app-text-muted" {
                        @if player.socket_id == view.self_socket_id { (t.s("you-suffix", "(you)")) }
                        @else { (bot_mark(player.bot.is_some())) (name) }
                    }
                    span class="flex items-center gap-1 font-mono text-sm font-bold tabular-nums" {
                        (player.hand_count)
                        @if player.warded { (icon("shield", "size-3 text-(--gh-verdant)", Some(t.s("warded", "Warded")))) }
                    }
                    @if !player.connected {
                        span class="flex items-center gap-1 text-xs text-app-warning" {
                            (icon("wifiOff", "size-3", None)) (t.s("away", "away"))
                        }
                    }
                }
            }
        }
    }
}

fn claim_prompt(view: &View, dice_count: i32) -> Html {
    let t = t();
    html! {
        section class="gh-pane p-3.5 space-y-2" data-key="claim" {
            p class="text-xs text-app-text-muted" { (t.s("claim-prompt", "Say a total. It does not have to be the right one.")) }
            div class="grid grid-cols-4 gap-1.5 min-[420px]:grid-cols-6 sm:grid-cols-8" {
                @for total in dice_count..=dice_count * RULES.die_faces {
                    (button(if Some(total) == view.dice.total { "primary" } else { "secondary" }, act(&Msg::Claim(total)))
                        .class("px-0 tabular-nums").holding(html! { (total) }))
                }
            }
            p class="text-xs text-app-text-dim" { (t.s("claim-truth-hint", "The true total is highlighted.")) }
        }
    }
}

fn claims(view: &View, mine: bool) -> Html {
    let t = t();
    html! {
        section class="gh-pane p-3.5 space-y-1.5" data-key="claims" {
            h2 class="text-xs font-semibold tracking-[0.14em] text-app-text-muted uppercase" { (t.s("the-table-says", "The table says")) }
            ul class="space-y-1.5" {
                @for claim in &view.claims {
                    @let who = name_of(view, Some(&claim.socket_id));
                    @let target = view.outcome.as_ref().is_some_and(|o| o.target_socket_id == claim.socket_id);
                    li class="flex flex-wrap items-center gap-x-2 gap-y-1.5" data-key=(claim.socket_id) {
                        span class="min-w-0 grow truncate text-sm" { (who.map_or_else(|| "—".to_owned(), |who| called(Some(who)))) }
                        span class="font-mono text-base font-bold tabular-nums" {
                            @match claim.total { Some(total) => (total), None => "—" }
                        }
                        @if let Some(lie) = claim.lie {
                            span class={ "text-xs font-semibold " (if lie { "text-app-danger" } else { "text-app-success" }) } {
                                (if lie { t.s("was-lie", "lie") } else { t.s("was-truth", "true") })
                            }
                        }
                        @if target { span class="text-xs text-app-accent" { (t.s("called", "called")) } }
                        @if view.phase == "call" && mine && claim.total.is_some() {
                            span class="flex shrink-0 gap-1.5" {
                                (button("secondary", act(&Msg::Call(claim.socket_id.clone(), false))).holding(html! { (t.s("call-truth", "True")) }))
                                (button("danger", act(&Msg::Call(claim.socket_id.clone(), true))).holding(html! { (t.s("call-lie", "Lie")) }))
                            }
                        }
                    }
                }
            }
        }
    }
}

fn hand(game: &Horn, view: &View, mine: bool, penalty: i32, play_draw: i32) -> Html {
    let t = t();
    // Cards are spent on your own turn, before the roll: a look after the claims would win by itself.
    let can = mine && (view.phase == "action" || view.phase == "final");
    let chosen = view.hand.iter().find(|card| Some(&card.id) == game.selected.as_ref());
    html! {
        section class="gh-pane p-3.5 space-y-2" data-key="hand" {
            h2 class="flex items-center gap-1.5 text-xs font-semibold tracking-[0.14em] text-app-text-muted uppercase" {
                (icon("hand", "size-3.5", None))
                (t.with("your-hand", "Your hand — {{n}}", &[("n", &view.hand.len())]))
            }
            @if view.hand.is_empty() {
                p class="text-sm text-app-success" { (t.s("hand-empty", "Nothing at all. Sound the horn.")) }
            } @else {
                div class="gh-hand" data-key="cards" {
                    @for card in &view.hand {
                        (card_face(card, "w-[4.25rem]", Some((act(&Msg::Select(card.id.clone())), Some(&card.id) == game.selected.as_ref(), !can))))
                    }
                }
            }
            @if !can {
                p class="text-xs text-app-text-dim" { (t.s("hand-locked", "Cards are played on your own turn, before you roll.")) }
            } @else if let Some(card) = chosen {
                @let effect = effect_of(card);
                div class="space-y-2 border-t border-app-border pt-2" data-key="chosen" {
                    p class="text-sm" {
                        strong class="text-app-text" { (effect_label(effect)) }
                        " "
                        span class="text-app-text-muted" { (effect_description(effect)) }
                    }
                    p class="text-xs text-app-text-dim" {
                        (t.with("play-cost", "Costs you {{draw}} cards for the one you spend — net one worse.", &[("draw", &play_draw)]))
                    }
                    @if needs_target(card) {
                        div class="space-y-1.5" {
                            p class="text-xs text-app-text-muted" { (t.s("pick-target", "On whom?")) }
                            div class="flex flex-wrap gap-1.5" {
                                @for player in view.players.iter().filter(|p| p.socket_id != view.self_socket_id) {
                                    (button("secondary", act(&Msg::Play(Some(player.socket_id.clone())))).small().holding(html! {
                                        (seat_name(&player.name, player.bot))
                                        span class="font-mono text-app-text-dim" { (player.hand_count) }
                                    }))
                                }
                            }
                        }
                    } @else {
                        (button("primary", act(&Msg::Play(None))).holding(html! { (t.s("play-card", "Play it")) }))
                    }
                }
            } @else {
                p class="text-xs text-app-text-dim" {
                    (t.with("hand-hint", "Tap a card to see what it does. A caught lie costs {{penalty}}.", &[("penalty", &penalty)]))
                }
            }
        }
    }
}

fn chat(game: &Horn) -> Html {
    let t = t();
    html! {
        div class="flex flex-col gap-2" data-key="chat" {
            ol class="app-scroll-y max-h-32 space-y-1 text-xs gh-chat" {
                @if game.chat.is_empty() {
                    li class="text-app-text-dim" { (t.s("chat-empty", "Say something. Lying is allowed.")) }
                }
                @for message in &game.chat {
                    li data-key=(message.id) {
                        span class=(if Some(&message.socket_id) == game.self_id.as_ref() { "font-semibold text-app-accent" } else { "font-semibold text-app-text" }) {
                            (message.name)
                        }
                        span class="text-app-text-muted" { ": " (message.text) }
                    }
                }
            }
            form method="dialog" class="flex gap-2" {
                label class="sr-only" for="gh-chat" { (t.s("chat-label", "Message the table")) }
                input id="gh-chat" type="text" value=(game.say) maxlength=(RULES.chat_max_length) data-input=(act(&Msg::Typed("$value".into())))
                    placeholder=(t.s("chat-placeholder", "Talk to the table…")) autocomplete="off"
                    class="min-w-0 grow rounded-app-sm border border-app-border bg-app-bg-subtle px-3 py-1.5 text-sm text-app-text placeholder:text-app-text-dim focus-visible:border-app-accent";
                (button("secondary", act(&Msg::Say)).small().submit().off(game.say.trim().is_empty())
                    .label(t.s("chat-send", "Send")).holding(icon("send", "size-3.5", None)))
            }
        }
    }
}

/// The hub sends the pieces of a line, never a sentence. A roll has no total: the roller reads this too.
fn line(entry: &LogEntry) -> String {
    let t = t();
    let named = |bot: Option<crate::engine::protocol::Bot>, name: &Option<String>| match bot {
        Some(bot) => bot_name(bot),
        None => name.clone().unwrap_or_default(),
    };
    let actor = named(entry.actor_bot, &entry.actor_name);
    let target = named(entry.target_bot, &entry.target_name);
    let total = entry.total.map_or_else(String::new, |n| n.to_string());
    let amount = entry.amount.map_or_else(String::new, |n| n.to_string());
    let effect = entry.effect.as_deref().and_then(effect_named).map_or("", effect_label);
    let vars: &[(&str, &dyn std::fmt::Display)] =
        &[("actor", &actor), ("target", &target), ("total", &total), ("amount", &amount), ("effect", &effect)];
    let say = |key, english| t.with(key, english, vars).into_owned();
    match entry.kind.as_str() {
        "deal" => t
            .count(
                "log-deal",
                "Dealt {{amount}} card each.",
                "Dealt {{amount}} cards each.",
                i64::from(entry.amount.unwrap_or(0)),
            )
            .replace("{{amount}}", &amount),
        "roll" => say("log-roll", "{{actor}} rolled — blind."),
        "claim" => say("log-claim", "{{actor}} says it is {{total}}."),
        "call" if entry.correct == Some(true) => {
            say("log-call-right", "{{actor}} called {{target}} — right. It was {{total}}.")
        }
        "call" => say("log-call-wrong", "{{actor}} called {{target}} — wrong. It was {{total}}."),
        "draw" => say("log-draw", "{{actor}} draws {{amount}}."),
        "play" if !target.is_empty() => say("log-play-target", "{{actor}} played {{effect}} on {{target}}."),
        "play" => say("log-play", "{{actor}} played {{effect}}."),
        "swap" => say("log-swap", "{{actor}} swapped hands with {{target}}."),
        "ward" => say("log-ward", "{{actor}} is warded — nothing lands."),
        "scry" => say("log-scry", "{{actor}} looked at {{target}}’s hand."),
        "glimpse" => say("log-glimpse", "{{actor}} bought a look at the dice."),
        "end-called" => say("log-end", "{{actor}} sounded the horn. One turn each, then hands are counted."),
        "pass" => say("log-pass", "{{actor}} passed."),
        "away" => say("log-away", "{{actor}} dropped out. Their seat is held for a minute or two."),
        "returned" => say("log-returned", "{{actor}} is back."),
        "skipped" => say("log-skipped", "{{actor}} is away — turn skipped."),
        "left" => say("log-left", "{{actor}} left the table."),
        "house-rules" => {
            let changes: Vec<String> =
                entry.changes.iter().flatten().map(|c| [&c.key, " ", &c.from, " → ", &c.to].concat()).collect();
            t.with(
                "log-house-rules",
                "{{actor}} changed the rules: {{changes}}.",
                &[("actor", &actor), ("changes", &changes.join(", "))],
            )
            .into_owned()
        }
        "over" => t.s("log-over", "Hands counted.").to_owned(),
        _ => String::new(),
    }
}

fn effect_named(word: &str) -> Option<Effect> {
    [Effect::Glimpse, Effect::Accuse, Effect::Ward, Effect::Scry, Effect::Swap].into_iter().find(|e| e.word() == word)
}

fn log(view: &View) -> Html {
    if view.log.is_empty() {
        return html! { p class="text-xs text-app-text-dim" { (t().s("log-empty", "Nothing has happened yet.")) } };
    }
    html! {
        ol class="app-scroll-y max-h-40 space-y-1 text-xs text-app-text-muted gh-log" {
            @for entry in &view.log {
                li data-key=(entry.id) { (line(entry)) }
            }
        }
    }
}

pub fn view(game: &Horn) -> Html {
    let t = t();
    let Some(view) = &game.view else { return html! {} };
    let mine = view.active_socket_id == view.self_socket_id;
    let house = rules::of(view.rules.as_ref());
    let said = view.claims.iter().find(|c| c.socket_id == view.self_socket_id).and_then(|c| c.total);
    html! {
        div class="gh-scene app-page app-safe-x text-app-text" data-key="table" {
            header class="app-safe-top flex items-center justify-between gap-2 px-4 pt-3" {
                span class="min-w-0 truncate font-mono text-xs tracking-[0.15em] text-app-text-dim" { (view.code) }
                span class="shrink-0 text-xs text-app-text-muted" {
                    (t.with("round", "Round {{n}}", &[("n", &view.round)]))
                    @if let Some(seconds) = game.seconds {
                        span class="ms-2 font-mono tabular-nums" aria-live="off" { (seconds) "s" }
                    }
                }
                span class="flex shrink-0 items-center gap-1" {
                    (button("ghost", act(&Msg::Rules(true))).small().label(t.s("read-rules", "Read the rules"))
                        .holding(icon("bookOpen", "size-3.5", None)))
                    (button("ghost", act(&Msg::Leave)).small().label(t.s("leave-table", "Leave"))
                        .holding(icon("logOut", "size-3.5", None)))
                }
            }
            main class="mx-auto flex w-full max-w-lg grow flex-col gap-3 px-4 py-4" {
                p class="text-center text-sm font-semibold" role="status" aria-live="polite" data-key="headline" { (headline(view, mine)) }
                @if view.practice { (practice_line()) }
                @if view.end_called_by.is_some() {
                    p class="flex items-center justify-center gap-1.5 text-center text-xs text-app-accent" data-key="horn" {
                        (icon("megaphone", "size-3.5", None)) (t.s("horn-sounded", "The horn has sounded. Last turns."))
                    }
                }
                @if view.phase != "final" {
                    (dice(view.dice.faces.as_deref(), view.dice.total, view.dice.glimpsed))
                }
                (roster(view))
                (rules_summary(view.rules.as_ref()))
                @if view.phase == "action" && mine {
                    section class="gh-pane p-3.5 grid gap-2" data-key="action" {
                        (button("primary", act(&Msg::Roll)).holding(html! { (t.s("roll", "Roll the dice")) }))
                        (button("secondary", act(&Msg::Horn)).holding(html! {
                            (icon("megaphone", "size-4", None)) (t.s("sound-horn", "Sound the horn"))
                        }))
                        p class="text-center text-xs text-app-text-dim" {
                            (t.s("sound-horn-hint", "You must be strictly lowest when the counting stops."))
                        }
                    }
                }
                @if view.phase == "claim" && !mine && said.is_none_or(|n| n == 0) {
                    (claim_prompt(view, house.dice_count))
                }
                @if !view.claims.is_empty() && view.phase != "action" && view.phase != "final" {
                    (claims(view, mine))
                }
                @if view.phase == "reveal" {
                    @if let Some(outcome) = &view.outcome {
                        p class={ "text-center text-sm font-semibold " (if outcome.correct { "text-app-success" } else { "text-app-danger" }) }
                            role="status" data-key="outcome" {
                            @if outcome.drew_socket_id.is_none() {
                                (t.s("outcome-warded", "Warded — nobody draws."))
                            } @else {
                                (t.with("outcome", "{{name}} draws {{count}}.", &[
                                    ("name", &called(name_of(view, outcome.drew_socket_id.as_deref()))),
                                    ("count", &outcome.drawn),
                                ]))
                            }
                        }
                    }
                }
                @if view.phase == "final" && mine {
                    (button("primary", act(&Msg::Pass)).holding(html! { (t.s("pass", "Pass")) }))
                }
                (hand(game, view, mine, house.penalty_draw, house.play_draw))
                @if let Some(scry) = &view.scry {
                    section class="gh-pane p-3.5 space-y-2" data-key="scry" {
                        h2 class="flex items-center gap-1.5 text-xs font-semibold tracking-[0.14em] text-(--gh-amber) uppercase" {
                            (icon("scanEye", "size-3.5", None))
                            (t.with("scried-hand", "{{name}}’s hand", &[("name", &seat_name(&scry.name, scry.bot))]))
                        }
                        div class="app-scroll-x flex gap-2 pt-1.5 pb-1" {
                            @for card in &scry.cards { (card_face(card, "w-16 shrink-0", None)) }
                        }
                    }
                }
                section class="gh-pane p-3.5 space-y-3" data-key="talk" {
                    (chat(game))
                    div class="border-t border-app-border pt-2" { (log(view)) }
                }
                p class="text-center text-xs text-app-text-dim" data-key="deck" {
                    (t.count("deck-left", "{{count}} card left in the deck", "{{count}} cards left in the deck", i64::from(view.deck_count)))
                }
            }
        }
    }
}
