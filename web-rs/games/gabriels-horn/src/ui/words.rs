//! The words the screens share: the namespaces, a seat's name, an error code as a sentence, a rule's and an effect's.

use std::borrow::Cow;

use kit::{T, use_t};

use crate::engine::data::{BotLevel, Effect, RULES};
use crate::engine::protocol::Bot;

pub fn t() -> T {
    use_t("c-gabriels-horn")
}

/// Computer players have their own namespace.
pub fn bots() -> T {
    use_t("gabriels-horn-bots")
}

pub fn level(level: BotLevel) -> &'static str {
    let t = bots();
    match level {
        BotLevel::Easy => t.s("level-easy", "Easy"),
        BotLevel::Steady => t.s("level-steady", "Steady"),
        BotLevel::Sharp => t.s("level-sharp", "Sharp"),
    }
}

/// The hub sends no English name for a bot: it is made here.
pub fn bot_name(bot: Bot) -> String {
    bots().with("bot-name", "Bot {{n}} · {{level}}", &[("n", &bot.n), ("level", &level(bot.level))]).into_owned()
}

/// What a seat is called on screen.
pub fn seat_name<'a>(name: &'a str, bot: Option<Bot>) -> Cow<'a, str> {
    match bot {
        Some(bot) => Cow::Owned(bot_name(bot)),
        None => Cow::Borrowed(name),
    }
}

pub fn effect_label(effect: Effect) -> &'static str {
    let t = t();
    match effect {
        Effect::Glimpse => t.s("effect-glimpse", "Glimpse"),
        Effect::Accuse => t.s("effect-accuse", "Accuse"),
        Effect::Ward => t.s("effect-ward", "Ward"),
        Effect::Scry => t.s("effect-scry", "Scry"),
        Effect::Swap => t.s("effect-swap", "Swap"),
    }
}

pub fn effect_description(effect: Effect) -> &'static str {
    let t = t();
    match effect {
        Effect::Glimpse => t.s("effect-glimpse-desc", "See your own dice this turn."),
        Effect::Accuse => t.s("effect-accuse-desc", "A player of your choice draws."),
        Effect::Ward => t.s("effect-ward-desc", "Nothing can make you draw until your next turn."),
        Effect::Scry => t.s("effect-scry-desc", "Look at a player's hand."),
        Effect::Swap => t.s("effect-swap-desc", "Trade your whole hand with a player."),
    }
}

pub fn rule_label(key: &str) -> Cow<'_, str> {
    let t = t();
    Cow::Borrowed(match key {
        "penaltyDraw" => t.s("rule-penalty-draw", "Cards drawn when caught"),
        "playDraw" => t.s("rule-play-draw", "Cards drawn on a discard"),
        "startingHand" => t.s("rule-starting-hand", "Starting hand"),
        "diceCount" => t.s("rule-dice-count", "Dice"),
        "actionMs" => t.s("rule-action-ms", "Turn clock"),
        "claimMs" => t.s("rule-claim-ms", "Claim clock"),
        "callMs" => t.s("rule-call-ms", "Call clock"),
        "minTurnsBeforeEnd" => t.s("rule-min-turns", "Turns before the horn"),
        "hornMustBeStrictlyLowest" => t.s("rule-horn-strict", "Horn must be strictly lowest"),
        "swapEnabled" => t.s("rule-swap", "Sevens swap hands"),
        "azure" => effect_label(Effect::Glimpse),
        "crimson" => effect_label(Effect::Accuse),
        "verdant" => effect_label(Effect::Ward),
        "amber" => effect_label(Effect::Scry),
        _ => return Cow::Borrowed(key),
    })
}

/// The hub sends a code, so that the wire has no language; this is where it becomes a sentence.
pub fn error(code: &str) -> Cow<'static, str> {
    let t = t();
    Cow::Borrowed(match code {
        "sign-in-required" => t.s("err-sign-in", "Sign in to take a seat."),
        "lobby-full" => t.s("err-full", "That table is full."),
        "lobby-not-found" => t.s("err-not-found", "No table with that code."),
        "game-in-progress" => {
            t.s("err-in-progress", "That game has already been dealt — hands and turn order are set.")
        }
        "invalid-code" => t.s("err-invalid-code", "That is not a table code."),
        "need-more-players" => {
            return t.with("err-need-players", "You need at least {{min}} players.", &[("min", &RULES.min_players)]);
        }
        "not-everyone-ready" => t.s("err-not-ready", "Not everyone is ready yet."),
        "host-only" => t.s("err-host-only", "Only the host can do that."),
        "too-early" => t.s("err-too-early", "The horn cannot sound until everyone has had a turn."),
        "already-rolled" => t.s("err-already-rolled", "The dice are already on the table."),
        "not-your-turn" => t.s("err-not-your-turn", "It is not your turn."),
        "invalid-target" => t.s("err-invalid-target", "Pick somebody else at the table."),
        "no-such-card" => t.s("err-no-card", "That card is not in your hand any more."),
        "already-claimed" => t.s("err-already-claimed", "You have already said a number."),
        "roller-cannot-claim" => t.s("err-roller-claim", "You rolled — you do not get to answer."),
        "kicked" => t.s("err-kicked", "The host removed you from the table."),
        "rate-limited" => t.s("err-rate-limited", "Slow down a moment."),
        "lobby-capacity" => t.s("err-capacity", "Too many tables open. Try again shortly."),
        _ => t.s("err-generic", "That did not work."),
    })
}
