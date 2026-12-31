//! What there is between fights, and the bar above all of it.

use kit::js::short;
use kit::{Html, act, html, use_t};

use super::card::{Look, card};
use super::{Msg, NS, art};
use crate::engine::combat::effective;
use crate::engine::data::{self, Picking, Rarity};
use crate::engine::run::{Action, Resting};
use crate::engine::state::{Inst, Mode, Phase, Run};
use crate::engine::tutorial::{Did, Expects, Tutorial, steps};

/// A relic: a brass token, its ring by rarity and its mark by its name.
pub fn relic(id: &str, size: i32) -> Html {
    const MARKS: [&str; 10] =
        ["heat", "block", "energy", "static", "anvil", "coolant", "strength", "gold", "elite", "bleed"];
    let t = use_t(NS);
    let def = data::relic(id);
    let name = t.of(&format!("relic.{id}.name"), &def.name);
    let text = t.of(&format!("relic.{id}.text"), &def.text);
    let mark = MARKS[id.bytes().map(usize::from).sum::<usize>() % MARKS.len()];
    let ring = match def.rarity {
        Rarity::Boss => "#FF4D3D",
        Rarity::Rare => "#FFD27A",
        Rarity::Uncommon => "#8FC6D4",
        _ => "#B8743A",
    };
    html! {
        span class="sf-relic" tabindex="0" role="img" aria-label=(format!("{name}: {text}"))
            data-tip=(format!("{name}\n{text}")) style=(format!("width:{size}px;height:{size}px")) {
            svg viewBox="0 0 34 34" width=(size) height=(size) aria-hidden="true" {
                polygon points="17,1 31,9 31,25 17,33 3,25 3,9" fill="#2A1C12" stroke=(ring) stroke-width="2" {}
                circle cx="17" cy="17" r="9.5" fill="#120C08" stroke=(ring) stroke-opacity="0.5" {}
            }
            span class="sf-relic-glyph" { (art::icon(mark, f64::from(size) * 0.46, ring)) }
        }
    }
}

pub fn hud(run: &Run, muted: bool) -> Html {
    let t = use_t(NS);
    let share = f64::from(run.hp) / f64::from(run.max_hp.max(1)) * 100.0;
    let press = |does: Msg, says: &str, inside: Html| {
        html! { button type="button" class="sf-iconbtn" data-do=(act(&does)) aria-label=(says) { (inside) } }
    };
    html! {
        header class="sf-hud" {
            div class="sf-hud-hp" role="meter" aria-valuemin="0" aria-valuemax=(run.max_hp) aria-valuenow=(run.hp)
                aria-label=(t.s("hud.hp", "HP")) {
                (art::icon("hp", 16.0, "#FF6B5A"))
                span class="sf-gauge" { span class="sf-gauge-fill" style={ "width:" (short(share.clamp(0.0, 100.0))) "%" } {} }
                span class="sf-mono" { (run.hp) "/" (run.max_hp) }
            }
            div class="sf-hud-stat" role="img" aria-label=(t.with("hud.gold-aria", "{{n}} gold", &[("n", &run.gold)])) {
                (art::icon("gold", 16.0, art::GOLD))
                span class="sf-mono" { (run.gold) }
            }
            div class="sf-hud-stat sf-hud-floor" {
                span class="sf-label" { (t.with("hud.act", "Act {{n}}", &[("n", &run.act)])) }
                span class="sf-mono" { (t.with("hud.floor", "Floor {{n}}", &[("n", &run.floor())])) }
                @if run.ascension > 0 {
                    span class="sf-asc-chip" { (t.with("hud.asc", "A{{n}}", &[("n", &run.ascension)])) }
                }
                span class="sf-mode-chip" {
                    @if run.mode == Mode::Timed { (t.s("mode.timed", "Timed")) }
                    @else { (t.s("mode.steady", "Steady")) }
                }
            }
            div class="sf-hud-relics" role="group" aria-label=(t.s("hud.relics", "Relics")) {
                @for id in &run.relics { (relic(id, 30)) }
            }
            div class="sf-hud-actions" {
                (press(
                    Msg::Open(super::Overlay::Deck),
                    &t.with("hud.deck-aria", "View deck ({{n}} cards)", &[("n", &run.deck.len())]),
                    html! { (art::icon("deck", 18.0, art::INK)) span class="sf-mono" { (run.deck.len()) } },
                ))
                button type="button" class="sf-iconbtn" data-do=(act(&Msg::Sound)) aria-pressed=(!muted)
                    aria-label=(if muted { t.s("hud.sound-on", "Turn sound on") } else { t.s("hud.sound-off", "Turn sound off") }) {
                    (art::icon(if muted { "mute" } else { "sound" }, 18.0, art::INK))
                }
                (press(Msg::Open(super::Overlay::Help), t.s("hud.help", "How to play"), art::icon("help", 18.0, art::INK)))
                (press(Msg::Flag, t.s("hud.menu", "Menu"), art::icon("flag", 18.0, art::INK)))
            }
        }
    }
}

fn panel(title: &str, kicker: Option<&str>, inside: Html) -> Html {
    html! {
        section class="sf-panel" aria-label=(title) {
            @if let Some(kicker) = kicker { span class="sf-label" { (kicker) } }
            h2 class="sf-title" { (title) }
            (inside)
        }
    }
}

fn button(class: &str, action: Action, disabled: bool, inside: Html) -> Html {
    html! {
        button type="button" class={ "sf-btn " (class) } disabled[disabled] data-do=(act(&Msg::Do(action))) { (inside) }
    }
}

/// A relic with what it does, and the button that takes it.
fn relic_row(id: &str, take: Option<(Action, Option<i32>, bool)>) -> Html {
    let t = use_t(NS);
    let def = data::relic(id);
    html! {
        div class="sf-relic-row" data-key=(id) {
            (relic(id, 44))
            div class="sf-relic-row-text" {
                b { (t.of(&format!("relic.{id}.name"), &def.name)) }
                span { (t.of(&format!("relic.{id}.text"), &def.text)) }
            }
            @if let Some((action, price, disabled)) = take {
                (button("", action, disabled, html! {
                    @if let Some(price) = price { (art::icon("gold", 14.0, art::GOLD)) " " (price) }
                    @else { (t.s("reward.take", "Take")) }
                }))
            }
        }
    }
}

fn offer(id: &str, action: Action, disabled: bool, hint: Option<String>) -> Html {
    card(data::card(id), &Look { grid: true, disabled, hint, does: Some(&Msg::Do(action)), ..Look::default() })
}

pub fn reward(run: &Run) -> Html {
    let t = use_t(NS);
    let Some(won) = &run.reward else { return html! {} };
    let boss = run.phase == Phase::BossReward;
    let title = if boss { t.s("reward.boss-title", "The boss is slag") } else { t.s("reward.title", "Spoils") };
    let choice = won.relics.as_deref().unwrap_or_default();
    panel(
        title,
        Some(t.s("reward.kicker", "Victory")),
        html! {
            div class="sf-reward-list" {
                @if !won.gold_taken {
                    (button("sf-reward-gold", Action::RewardGold, false, html! {
                        (art::icon("gold", 16.0, art::GOLD)) " " (t.with("reward.gold", "Take {{n}} gold", &[("n", &won.gold)]))
                    }))
                }
                @if let Some(id) = won.relic.as_ref().filter(|_| !won.relic_taken) {
                    (relic_row(id, Some((Action::RewardRelic, None, false))))
                }
            }
            @if boss && !choice.is_empty() && !won.relic_taken {
                h3 class="sf-subtitle" { (t.s("reward.boss-relic", "Choose a boss relic")) }
                div class="sf-reward-list" {
                    @for id in choice { (relic_row(id, Some((Action::BossRelic { id: *id }, None, false)))) }
                }
            }
            @if !won.card_taken {
                h3 class="sf-subtitle" { (t.s("reward.card", "Add a card to your deck")) }
                div class="sf-card-grid" {
                    @for id in &won.cards { (offer(id, Action::RewardCard { id: Some(*id) }, false, None)) }
                }
                (button("sf-btn-ghost", Action::RewardCard { id: None }, false, html! {
                    (t.s("reward.skip-card", "Skip the card"))
                }))
            }
            div class="sf-panel-foot" {
                (button("sf-btn-hot", Action::Leave, boss && !choice.is_empty() && !won.relic_taken, html! {
                    @if boss { (t.with("reward.next-act", "Descend to Act {{n}}", &[("n", &(run.act + 1))])) }
                    @else { (t.s("reward.continue", "Continue")) }
                }))
            }
        },
    )
}

pub fn shop(run: &Run) -> Html {
    let t = use_t(NS);
    let Some(shop) = &run.shop else { return html! {} };
    panel(
        t.s("shop.title", "The Scrap Market"),
        None,
        html! {
            div class="sf-card-grid" {
                @for (i, ware) in shop.cards.iter().enumerate() {
                    div .sf-shop-item .is-sold[ware.sold] {
                        @let hint = if ware.sold { t.s("shop.sold", "Sold").to_owned() } else { ware.price.to_string() };
                        (offer(&ware.id, Action::BuyCard { i }, ware.sold || run.gold < ware.price, Some(hint)))
                    }
                }
            }
            div class="sf-reward-list" {
                @for (i, ware) in shop.relics.iter().enumerate() {
                    @let take = (Action::BuyRelic { i }, Some(ware.price), run.gold < ware.price);
                    (relic_row(&ware.id, (!ware.sold).then_some(take)))
                }
                div class="sf-relic-row" {
                    span class="sf-remove-icon" aria-hidden="true" { (art::icon("anvil", 28.0, art::AMBER)) }
                    div class="sf-relic-row-text" {
                        b { (t.s("shop.remove", "Melt down a card")) }
                        span { (t.s("shop.remove-text", "Remove one card from your deck.")) }
                    }
                    (button("", Action::BuyRemove, shop.removed || run.gold < shop.remove_price, html! {
                        (art::icon("gold", 14.0, art::GOLD)) " " (shop.remove_price)
                    }))
                }
            }
            div class="sf-panel-foot" {
                (button("sf-btn-hot", Action::Leave, false, html! { (t.s("shop.leave", "Leave the market")) }))
            }
        },
    )
}

pub fn rest(run: &Run) -> Html {
    let t = use_t(NS);
    let heal = run.rest_heal().min(run.max_hp - run.hp);
    let choice = |choice: Resting, icon: Html, name: &str, text: &str| {
        html! {
            button type="button" class="sf-choice" data-do=(act(&Msg::Do(Action::Rest { choice }))) {
                (icon) b { (name) } span { (text) }
            }
        }
    };
    panel(
        t.s("rest.title", "The Cooling Bay"),
        None,
        html! {
            p class="sf-muted" { (t.s("rest.body", "Quench water hisses on hot steel. Rest, or temper one card.")) }
            div class="sf-choice-row" {
                (choice(
                    Resting::Heal,
                    art::icon("coolant", 36.0, art::CYAN),
                    t.s("rest.heal", "Rest"),
                    &t.with("rest.heal-text", "Heal {{n}} HP.", &[("n", &heal)]),
                ))
                (choice(
                    Resting::Temper,
                    art::icon("anvil", 36.0, art::AMBER),
                    t.s("rest.temper", "Temper"),
                    t.s("rest.temper-text", "Upgrade a card."),
                ))
            }
        },
    )
}

pub fn treasure() -> Html {
    let t = use_t(NS);
    panel(
        t.s("treasure.title", "A sealed cache"),
        None,
        html! {
            p class="sf-muted" { (t.s("treasure.body", "A strongbox bolted to the floor, still warm.")) }
            div class="sf-panel-foot" {
                (button("sf-btn-hot", Action::Treasure, false, html! {
                    (art::icon("chest", 16.0, art::INK)) " " (t.s("treasure.open", "Open it"))
                }))
            }
        },
    )
}

pub fn event(run: &Run) -> Html {
    let t = use_t(NS);
    let Some(met) = &run.event else { return html! {} };
    let event = data::event(&met.id);
    let title = t.of(&format!("event.{}.title", event.id), &event.title);
    panel(
        title,
        Some(t.s("node.event", "Event")),
        html! {
            p class="sf-event-body" { (t.of(&format!("event.{}.body", event.id), &event.body)) }
            @if let Some(resolved) = &met.resolved {
                p class="sf-muted" role="status" {
                    @if resolved.ends_with(":alt") { (t.s("event.went-wrong", "It did not go to plan.")) }
                    @else { (t.s("event.done", "Done.")) }
                }
                div class="sf-panel-foot" {
                    (button("sf-btn-hot", Action::Leave, false, html! { (t.s("reward.continue", "Continue")) }))
                }
            } @else {
                div class="sf-event-choices" {
                    @for choice in &event.choices {
                        (button(
                            "sf-event-choice",
                            Action::Event { choice: choice.id.to_string() },
                            !run.can_choose(&event.id, &choice.id),
                            html! { (t.of(&format!("event.{}.{}", event.id, choice.id), &choice.label)) },
                        ))
                    }
                }
            }
        },
    )
}

pub fn pick(run: &Run) -> Html {
    let t = use_t(NS);
    let Some(pick) = &run.pick else { return html! {} };
    let title = match pick.kind {
        Picking::Remove => t.s("pick.remove", "Melt down a card"),
        Picking::Temper => t.s("pick.temper", "Temper a card"),
        Picking::Transform => t.s("pick.transform", "Transform a card"),
        Picking::Duplicate => t.s("pick.duplicate", "Duplicate a card"),
    };
    let temper = pick.kind == Picking::Temper;
    panel(
        title,
        None,
        html! {
            div class="sf-card-grid sf-card-grid-dense" {
                @for inst in run.candidates(pick.kind) {
                    @let shown = Inst { up: temper || inst.up, ..*inst };
                    (card(&effective(&shown), &Look {
                        up: shown.up,
                        grid: true,
                        key: Some(inst.uid),
                        does: Some(&Msg::Do(Action::Pick { uid: Some(inst.uid) })),
                        ..Look::default()
                    }))
                }
            }
            div class="sf-panel-foot" {
                (button("sf-btn-ghost", Action::Pick { uid: None }, false, html! { (t.s("pick.cancel", "Cancel")) }))
            }
        },
    )
}

/// What the tutorial says now. A step to read has a button; one to do waits for it.
pub fn coach(lesson: Tutorial) -> Html {
    let t = use_t(NS);
    let Some(step) = lesson.step() else { return html! {} };
    let last = lesson.at + 1 == steps().len();
    let at = [("n", &(lesson.at + 1) as &dyn std::fmt::Display), ("total", &steps().len())];
    html! {
        aside class="sf-coach" aria-live="polite" aria-label=(t.s("tut.label", "Tutorial")) {
            span class="sf-label" { (t.with("tut.progress", "Tutorial {{n}} of {{total}}", &at)) }
            h3 class="sf-subtitle" { (t.of(&format!("tut.{}.title", step.id), &step.title)) }
            p { (t.of(&format!("tut.{}.body", step.id), &step.body)) }
            div class="sf-coach-actions" {
                @if step.expects == Expects::Next {
                    button type="button" class="sf-btn sf-btn-hot" data-do=(act(&Msg::Teach(Did::Next))) {
                        @if last { (t.s("tut.finish", "Finish")) } @else { (t.s("tut.next", "Next")) }
                    }
                } @else {
                    span class="sf-muted sf-small" {
                        (match step.expects {
                            Expects::PlayPhrase => t.s("tut.hint-play", "Click the card or press its number."),
                            Expects::Vent => t.s("tut.hint-vent", "Click Vent or press V."),
                            _ => t.s("tut.hint-end", "Click End turn or press E."),
                        })
                    }
                }
                @if !last {
                    button type="button" class="sf-btn sf-btn-ghost" data-do=(act(&Msg::Teach(Did::Skip))) {
                        (t.s("tut.skip", "Skip tutorial"))
                    }
                }
            }
        }
    }
}
