//! A card: a plate of charred steel in its waveform's colour, the cost in a hex nut, its waveform on a small scope, and
//! rivets that count the rarity. What it says is made from its numbers, so the two cannot differ.

use kit::{Html, T, act, html, use_t};

use super::{Msg, NS, art, label};
use crate::engine::data::{Card, Rarity, Wave};

#[derive(Default)]
pub struct Look<'a> {
    pub up: bool,
    pub on_phrase: bool,
    pub disabled: bool,
    /// A price, or the key that plays it.
    pub hint: Option<String>,
    /// In a list, not in the hand.
    pub grid: bool,
    pub key: Option<i32>,
    pub does: Option<&'a Msg>,
}

fn rivets(rarity: Rarity) -> (i32, &'static str) {
    match rarity {
        Rarity::Starter => (1, "#8A6A50"),
        Rarity::Common => (2, "#B8743A"),
        Rarity::Uncommon => (3, "#8FC6D4"),
        Rarity::Rare => (4, "#FFD27A"),
        _ => (0, "#666"),
    }
}

pub fn card(card: &Card, look: &Look) -> Html {
    let t = use_t(NS);
    let glitch = card.rarity() == Rarity::Glitch;
    let color = if glitch { "#7D7D7D" } else { art::wave_color(card.wave()) };
    let plus = if look.up { "+" } else { "" };
    let name = [t.of(&format!("card.{}.name", card.id), &card.name), plus].concat();
    let lines = lines(card, t);
    let (count, rivet) = rivets(card.rarity());
    let wave = if card.wave() == Wave::Any {
        t.s("wave.any", "Any waveform")
    } else {
        label(t, &["wave.", card.wave().word()].concat())
    };
    let cost = t.with("card.cost-aria", "Cost {{n}}", &[("n", &card.cost)]);
    let says = format!("{name}. {cost}. {wave}. {}", lines.join(" "));
    let body = html! {
        svg class="sf-card-frame" viewBox="0 0 132 184" preserveAspectRatio="none" aria-hidden="true" {
            path d="M10 1 H122 L131 10 V174 L122 183 H10 L1 174 V10 Z" fill="#17110D" stroke=(color) stroke-width="2" {}
            path d="M14 6 H118 L126 14 V170 L118 178 H14 L6 170 V14 Z" fill="none" stroke=(color)
                stroke-opacity="0.35" stroke-width="1" {}
            path d="M1 60 H12 L18 66 V92 M131 110 H120 L114 116 V140" fill="none" stroke=(color) stroke-opacity="0.5"
                stroke-width="1.2" {}
            circle cx="18" cy="92" r="2.2" fill=(color) fill-opacity="0.7" {}
            circle cx="114" cy="140" r="2.2" fill=(color) fill-opacity="0.7" {}
            @if look.up { path d="M10 183 H122 L131 174" fill="none" stroke="#FFB23E" stroke-width="3" {} }
            @for i in 0..count { circle cx=(110 - i * 8) cy="174" r="2.2" fill=(rivet) {} }
        }
        span class="sf-card-cost" aria-hidden="true" {
            svg viewBox="0 0 24 24" width="100%" height="100%" {
                polygon points="12,1 22,6.5 22,17.5 12,23 2,17.5 2,6.5" fill="#2A1A0E" stroke="#FF8A2A"
                    stroke-width="1.6" {}
            }
            b { @if card.unplayable { "-" } @else { (card.cost) } }
        }
        span class="sf-card-name" { (name) }
        span class="sf-card-scope" aria-hidden="true" {
            (art::wave(card.wave(), if look.grid { 52 } else { 46 }, glitch.then_some("#888"), 2.6))
        }
        span class="sf-card-text" { @for line in &lines { span { (line) } } }
        @if let Some(hint) = &look.hint { span class="sf-card-hint" { (hint) } }
        @if look.on_phrase { span class="sf-card-notch" aria-hidden="true" {} }
    };
    let size = if look.grid { "grid" } else { "hand" };
    let class = format!(
        "sf-card sf-card--{size} sf-rarity-{}{}{}{}",
        card.rarity().word(),
        if look.on_phrase { " is-on-phrase" } else { "" },
        if look.disabled { " is-disabled" } else { "" },
        if look.up { " is-up" } else { "" },
    );
    let style = ["--sf-wave:", color].concat();
    html! {
        @if let Some(does) = look.does {
            button type="button" class=(class) data-key=[look.key] aria-label=(says)
                aria-disabled=[look.disabled.then_some("true")] style=(style) data-do=(act(does)) { (body) }
        } @else {
            div class=(class) data-key=[look.key] role="img" aria-label=(says) style=(style) { (body) }
        }
    }
}

fn lines(d: &Card, t: T) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut say = |yes: bool, key: &str, english: &'static str, n: i32| {
        if yes {
            out.push(t.with(key, english, &[("n", &n), ("hits", &d.hits.unwrap_or(1))]).into_owned());
        }
    };
    let (all, hits) = (d.aoe, d.hits.unwrap_or(1) > 1);
    say(d.unplayable, "cardtext.unplayable", "Unplayable.", 0);
    let dmg = d.dmg > 0;
    say(dmg && hits && all, "cardtext.dmg-hits-all", "Deal {{n}} damage {{hits}} times to every enemy.", d.dmg);
    say(dmg && hits && !all, "cardtext.dmg-hits", "Deal {{n}} damage {{hits}} times.", d.dmg);
    say(dmg && !hits && all, "cardtext.dmg-all", "Deal {{n}} damage to every enemy.", d.dmg);
    say(dmg && !hits && !all, "cardtext.dmg", "Deal {{n}} damage.", d.dmg);
    say(d.dmg_per_heat > 0, "cardtext.dmg-per-heat", "+{{n}} damage per Heat held.", d.dmg_per_heat);
    let per_static = d.dmg_per_static > 0;
    say(
        per_static && all && !dmg,
        "cardtext.dmg-per-static-all",
        "Deal {{n}} damage per Static to every enemy.",
        d.dmg_per_static,
    );
    say(per_static && !(all && !dmg), "cardtext.dmg-per-static", "+{{n}} damage per Static.", d.dmg_per_static);
    say(d.dmg_per_played > 0, "cardtext.dmg-per-played", "+{{n}} damage per card played this turn.", d.dmg_per_played);
    say(d.block > 0, "cardtext.block", "Gain {{n}} Block.", d.block);
    say(d.block_per_heat > 0, "cardtext.block-per-heat", "+{{n}} Block per Heat held.", d.block_per_heat);
    say(d.block_from_hurt, "cardtext.block-from-hurt", "At least the damage you took last turn.", 0);
    say(d.block_as_dmg && all, "cardtext.block-as-dmg-all", "Deal damage equal to your Block to every enemy.", 0);
    say(d.block_as_dmg && !all, "cardtext.block-as-dmg", "Deal damage equal to your Block.", 0);
    say(d.bleed > 0 && all, "cardtext.bleed-all", "Apply {{n}} Bleed to every enemy.", d.bleed);
    say(d.bleed > 0 && !all, "cardtext.bleed", "Apply {{n}} Bleed.", d.bleed);
    say(d.double_bleed, "cardtext.double-bleed", "Double its Bleed.", 0);
    say(d.weak > 0 && all, "cardtext.weak-all", "Apply {{n}} Weak to every enemy.", d.weak);
    say(d.weak > 0 && !all, "cardtext.weak", "Apply {{n}} Weak.", d.weak);
    say(d.vuln > 0 && all, "cardtext.vuln-all", "Apply {{n}} Vulnerable to every enemy.", d.vuln);
    say(d.vuln > 0 && !all, "cardtext.vuln", "Apply {{n}} Vulnerable.", d.vuln);
    say(d.jam && all, "cardtext.jam-all", "Jam every enemy.", 0);
    say(d.jam && !all, "cardtext.jam", "Jam it.", 0);
    say(d.strength > 0, "cardtext.strength", "Gain {{n}} Strength.", d.strength);
    say(d.energy > 0, "cardtext.energy", "Gain {{n}} Energy.", d.energy);
    say(d.heat > 0, "cardtext.heat", "Gain {{n}} Heat.", d.heat);
    say(d.draw == 1, "cardtext.draw-one", "Draw a card.", 1);
    say(d.draw > 1, "cardtext.draw-many", "Draw {{n}} cards.", d.draw);
    say(d.cool > 0, "cardtext.cool", "Remove {{n}} Static.", d.cool);
    say(d.purge > 0, "cardtext.purge", "Destroy up to {{n}} Glitch.", d.purge);
    say(d.burst_bonus > 0, "cardtext.burst-bonus", "Your next Forge Burst deals {{n}} more.", d.burst_bonus);
    say(d.skip_slot, "cardtext.skip-slot", "On the phrase: fills two slots.", 0);
    say(d.spend_heat, "cardtext.spend-heat", "Spend all Heat.", 0);
    say(d.noise > 0, "cardtext.static", "Add {{n}} Static.", d.noise);
    say(d.glitch > 0, "cardtext.glitch", "Add {{n}} Glitch to your discard.", d.glitch);
    say(d.self_dmg > 0, "cardtext.self-dmg", "Lose {{n}} HP.", d.self_dmg);
    say(d.heal > 0, "cardtext.heal", "Heal {{n}} HP.", d.heal);
    let tags: Vec<&str> = [
        (d.retain, t.s("cardtext.retain", "Retain")),
        (d.innate, t.s("cardtext.innate", "Innate")),
        (d.ethereal, t.s("cardtext.ethereal", "Ethereal")),
        (d.exhaust, t.s("cardtext.exhaust", "Exhaust")),
    ]
    .into_iter()
    .filter_map(|(has, word)| has.then_some(word))
    .collect();
    if !tags.is_empty() {
        out.push([&tags.join(". "), "."].concat());
    }
    if out.is_empty() {
        out.push(t.s("cardtext.nothing", "Does nothing.").to_owned());
    }
    out
}
