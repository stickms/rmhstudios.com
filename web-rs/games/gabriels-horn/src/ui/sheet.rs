//! The rules, in the game (`RulesSheet.tsx`): a new game with its premise turned over, so reachable from every screen.

use kit::{Html, act, html};

use super::Msg;
use super::parts::{button, icon};
use super::words::{effect_description, effect_label, t};
use crate::engine::data::{Effect, RULES};

fn section(title: &str, inside: Html) -> Html {
    html! {
        section class="space-y-1.5" {
            h3 class="text-xs font-semibold tracking-[0.14em] text-app-accent uppercase" { (title) }
            div class="space-y-1.5 text-sm text-app-text-muted" { (inside) }
        }
    }
}

fn colour(var: &str, name: &str, line: &str) -> Html {
    html! {
        li {
            span class="gh-pip me-2 align-middle" style={ "--gh-card:var(" (var) ")" } {}
            strong class="text-app-text" { (name) }
            " — " (line)
        }
    }
}

pub fn view() -> Html {
    let t = t();
    let deck = RULES.colors.len() * RULES.ranks.len();
    let away = i64::from(kit::js::round(f64::from(RULES.reconnect_grace_ms) / 1000.0));
    let secs = |ms: i32| kit::js::round(f64::from(ms) / 1000.0);
    let turn = html! {
        p { (t.s("rules-turn-1", "Three dice are rolled and you are the only person at the table who cannot see them. Everyone else can.")) }
        p { (t.s("rules-turn-2", "Each of them tells you a total. They may tell the truth or they may not. You pick one of them and call it — truth, or lie.")) }
        p { (t.with("rules-turn-3", "Right, and they draw {{penalty}}. Wrong, and you draw {{penalty}}.", &[("penalty", &RULES.penalty_draw)])) }
    };
    let cards = html! {
        p {
            (t.with("rules-cards-1", "Everyone starts with {{start}}. Drawing is never one card: the card you drew brings two more, so being caught costs {{penalty}}.",
                &[("start", &RULES.starting_hand), ("penalty", &RULES.penalty_draw)]))
        }
        p {
            (t.with("rules-cards-2", "Playing a card is a discard, and a discard draws {{draw}} — so every card you use leaves you one card worse off. Use one anyway when it costs somebody else three.",
                &[("draw", &RULES.play_draw)]))
        }
        p { (t.s("rules-cards-3", "Your own cards are always yours to look at. Cards are played on your own turn, before you roll.")) }
    };
    let colors = html! {
        p { (t.s("rules-colors-intro", "Rank means nothing. Colour means everything.")) }
        ul class="space-y-1.5" {
            (colour("--gh-azure", effect_label(Effect::Glimpse), effect_description(Effect::Glimpse)))
            (colour("--gh-crimson", effect_label(Effect::Accuse), effect_description(Effect::Accuse)))
            (colour("--gh-verdant", effect_label(Effect::Ward), effect_description(Effect::Ward)))
            (colour("--gh-amber", effect_label(Effect::Scry), effect_description(Effect::Scry)))
            (colour("--gh-swap", t.s("rules-seven", "Any seven"),
                &t.with("rules-seven-desc", "the one rank that matters: trade your entire hand with anyone you like. It ignores the colour.",
                    &[("rank", &RULES.swap_rank)])))
        }
    };
    let end = html! {
        p { (t.s("rules-end-1", "On your turn, instead of rolling, you may call the End. Everyone else then takes one last turn — cards only, no dice — and hands are counted.")) }
        p { (t.s("rules-end-2", "Fewest cards wins. But whoever sounded the horn has to be strictly lowest: tie the field or lose to it and the call backfires, and they finish last however few cards they are holding.")) }
        p { (t.s("rules-end-3", "Which is why that last turn is dangerous. The player sitting on a seven can still take your three-card hand off you.")) }
    };
    let table = html! {
        p {
            (t.count("rules-table-1",
                "{{min}} to {{max}} player. Everyone can see how many cards everyone else is holding — that is the score, and hiding it would hide the race. What is in those hands is private.",
                "{{min}} to {{max}} players. Everyone can see how many cards everyone else is holding — that is the score, and hiding it would hide the race. What is in those hands is private.",
                i64::from(RULES.max_players))
                .replace("{{min}}", &RULES.min_players.to_string())
                .replace("{{max}}", &RULES.max_players.to_string()))
        }
        p { (t.s("rules-table-3", "Talk to each other. The numbers are the only structured part of a claim — the persuading, the pattern-spotting and the outright lying happen in the chat, and a bluffing game without it is a coin flip.")) }
        p { (t.with("rules-table-4", "One deck of {{deck}} — four colours, thirteen ranks. When it runs out the discards are shuffled back in, so it never actually runs dry.", &[("deck", &deck)])) }
    };
    let clock = html! {
        p {
            (t.with("rules-clock-1", "Every phase is timed, and every timeout has a defined outcome rather than a stall: {{action}}s to play cards and roll, {{claim}}s to say a number, {{call}}s to make the call.",
                &[("action", &secs(RULES.phase_ms.action)), ("claim", &secs(RULES.phase_ms.claim)), ("call", &secs(RULES.phase_ms.call))]))
        }
        p { (t.s("rules-clock-2", "Say nothing and you are recorded as having told the TRUTH — silence is never scored as a lie. Let the call run out and the roller draws, because they had the whole phase to make one.")) }
    };
    let gone = html! {
        p {
            (t.count("rules-away-1",
                "Losing signal does not lose you the game. Your seat, your cards and your place in the order are held for about {{seconds}} second, and coming back — reconnecting, or reloading the page — puts you straight back in them.",
                "Losing signal does not lose you the game. Your seat, your cards and your place in the order are held for about {{seconds}} seconds, and coming back — reconnecting, or reloading the page — puts you straight back in them.",
                away)
                .replace("{{seconds}}", &away.to_string()))
        }
        p { (t.s("rules-away-2", "The table does not wait, though. While you are away your turns are skipped and your answers default to the truth, so nobody is stuck watching a clock run down on somebody who is not there.")) }
    };
    html! {
        div class="gh-dialog fixed inset-0 z-[60] flex items-center justify-center bg-app-scrim p-4" data-key="rules" {
            div class="max-h-full w-full max-w-xl overflow-y-auto" role="dialog" aria-modal="true" aria-labelledby="gh-rules-title" {
                div class="gh-overlay w-full p-5 text-app-text" {
                    div class="mb-4 flex items-start justify-between gap-3" {
                        h2 id="gh-rules-title" class="text-lg font-bold text-app-text" { (t.s("rules-title", "How Gabriel’s Horn works")) }
                        (button("ghost", act(&Msg::Rules(false))).small().label(t.s("rules-close", "Close the rules"))
                            .holding(icon("x", "size-4", None)))
                    }
                    div class="space-y-4" {
                        (section(t.s("rules-turn-title", "Your turn"), turn))
                        (section(t.s("rules-cards-title", "Cards are the punishment"), cards))
                        (section(t.s("rules-colors-title", "Colour is the card"), colors))
                        (section(t.s("rules-end-title", "Sounding the horn"), end))
                        (section(t.s("rules-table-title", "The table"), table))
                        (section(t.s("rules-clock-title", "The clock"), clock))
                        (section(t.s("rules-away-title", "If you drop out"), gone))
                    }
                    div class="mt-5 flex justify-end" {
                        (button("primary", act(&Msg::Rules(false))).holding(html! { (t.s("rules-got-it", "Got it")) }))
                    }
                }
            }
        }
    }
}
