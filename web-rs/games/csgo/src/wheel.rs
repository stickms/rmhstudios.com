//! The buy menu: a wheel of the six groups, then one of the group's items (`BuyMenu` of
//! `components/csgo-game/CsHud.tsx`). A number key or a press chooses; what is too dear is dimmed.

use cs_client::buy::{Entry, Group, entries};
use cs_client::client::Look;
use cs_client::hud::CsHud;
use kit::js::short;
use kit::{Html, Key, act, html, number};
use serde::{Deserialize, Serialize};

use crate::hud::dollars;
use crate::{Msg, t};

/// What of the HUD is open.
#[derive(Default)]
pub struct Open {
    pub buy: bool,
    pub group: Option<Group>,
    /// The slice that the pointer or the keyboard is on.
    pub over: Option<usize>,
    /// The keyboard is on the wheel.
    pub focused: bool,
    pub scores: bool,
}

#[derive(Serialize, Deserialize)]
pub enum Act {
    Buy(bool),
    /// A slice, by its number.
    Pick(usize),
    Over(Option<usize>),
    /// The keyboard goes round the wheel.
    Step(i32),
    Back,
    Scores(bool),
}

/// In its own units: a square of 240, a ring of wedges between `INNER` and `OUTER`, and the labels on its middle.
const SIZE: f64 = 240.0;
const C: f64 = 120.0;
const OUTER: f64 = 116.0;
const INNER: f64 = 50.0;
const GAP: f64 = 3.0;
const LABEL: f64 = 84.0;

/// Clockwise from the left. The number keys go by [`Group::ALL`].
const ORDER: [Group; 6] = [Group::Gear, Group::Pistols, Group::Heavy, Group::Smgs, Group::Rifles, Group::Grenades];

/// Two decimals, as `toFixed(2)`.
fn num(n: f64) -> String {
    let all = (n.abs() * 100.0).round() as i64;
    let rest = (all % 100).to_string();
    let sign = if n < 0.0 && all > 0 { "-" } else { "" };
    [sign, &(all / 100).to_string(), if rest.len() < 2 { ".0" } else { "." }, &rest].concat()
}

/// Clockwise from the top.
fn polar(degrees: f64, r: f64) -> (f64, f64) {
    let a = degrees.to_radians();
    (C + r * a.sin(), C - r * a.cos())
}

/// The ring from one angle to another, with half the gap off each side.
pub fn wedge(from: f64, to: f64) -> String {
    let at = |(x, y): (f64, f64)| [&num(x), " ", &num(y)].concat();
    let arc = |r: f64, large: &str, turn: &str, to: &str| {
        let r = short(r);
        ["A", &r, " ", &r, " 0 ", large, " ", turn, " ", to].concat()
    };
    if to - from >= 359.9 {
        let ring = |r: f64, turn: &str| {
            let end = |y: f64| [&short(C), " ", &short(y)].concat();
            let (top, foot) = (end(C - r), end(C + r));
            ["M", &top, &arc(r, "1", turn, &foot), &arc(r, "1", turn, &top), "Z"].concat()
        };
        return ring(OUTER, "1") + &ring(INNER, "0");
    }
    let pad = |r: f64| (GAP / 2.0 / r).to_degrees();
    let (out, inside) = (pad(OUTER), pad(INNER));
    let large = |pad: f64| if to - from - 2.0 * pad > 180.0 { "1" } else { "0" };
    [
        "M",
        &at(polar(from + out, OUTER)),
        &arc(OUTER, large(out), "1", &at(polar(to - out, OUTER))),
        "L",
        &at(polar(to - inside, INNER)),
        &arc(INNER, large(inside), "0", &at(polar(from + inside, INNER))),
        "Z",
    ]
    .concat()
}

/// As large as the slice has room for.
fn label_size(text: &str, sweep: f64, most: f64) -> f64 {
    let chord = if sweep >= 180.0 { f64::INFINITY } else { 2.0 * LABEL * (sweep / 2.0).to_radians().sin() };
    let room = (chord * 0.8).min((OUTER - INNER) * 0.95);
    most.min(room / (text.chars().count().max(1) as f64 * 0.62))
}

pub struct Slice {
    /// Its number, from 1. Those past 9 have no key.
    pub key: usize,
    pub name: String,
    pub price: Option<f64>,
    pub off: bool,
    /// What it does: opens a group, or buys.
    pub group: Option<Group>,
    pub command: String,
}

fn group_name(group: Group) -> &'static str {
    let t = t();
    match group {
        Group::Pistols => t.s("cs_buy_pistols", "Pistols"),
        Group::Heavy => t.s("cs_buy_heavy", "Heavy"),
        Group::Smgs => t.s("cs_buy_smgs", "SMGs"),
        Group::Rifles => t.s("cs_buy_rifles", "Rifles"),
        Group::Gear => t.s("cs_buy_gear", "Gear"),
        Group::Grenades => t.s("cs_buy_grenades", "Grenades"),
    }
}

fn item_name(entry: &Entry) -> String {
    let t = t();
    match entry.command.as_str() {
        "vest" => t.s("cs_armor", "Armor").to_owned(),
        "vesthelm" => t.s("cs_armor_helmet", "Armor + helmet").to_owned(),
        "defuser" => t.s("cs_defuse_kit", "Defuse kit").to_owned(),
        command => command.to_uppercase(),
    }
}

pub fn slices(look: &Look, team: i32, group: Option<Group>) -> Vec<Slice> {
    let Some(group) = group else {
        let slice = |group: &Group| Slice {
            key: Group::ALL.iter().position(|one| one == group).map_or(0, |at| at + 1),
            name: group_name(*group).to_owned(),
            price: None,
            off: false,
            group: Some(*group),
            command: String::new(),
        };
        return ORDER.iter().map(slice).collect();
    };
    let money = look.hud.as_ref().map_or(0.0, |hud| hud.money);
    let all = look.items.as_ref().map(|items| entries(items, team, money, group)).unwrap_or_default();
    let slice = |(at, entry): (usize, Entry)| Slice {
        key: at + 1,
        name: item_name(&entry),
        price: Some(entry.price),
        off: !entry.affordable,
        group: None,
        command: entry.command,
    };
    all.into_iter().enumerate().map(slice).collect()
}

/// The slices, for the keyboard to go to.
pub const FOCUS: [&str; 16] = [
    "[data-slice='0']",
    "[data-slice='1']",
    "[data-slice='2']",
    "[data-slice='3']",
    "[data-slice='4']",
    "[data-slice='5']",
    "[data-slice='6']",
    "[data-slice='7']",
    "[data-slice='8']",
    "[data-slice='9']",
    "[data-slice='10']",
    "[data-slice='11']",
    "[data-slice='12']",
    "[data-slice='13']",
    "[data-slice='14']",
    "[data-slice='15']",
];

impl Open {
    /// A key while the game runs. `wheel` is whether the wheel is up, `may` whether it could be.
    pub fn key(&self, key: &Key, wheel: bool, may: bool) -> Option<Act> {
        if key.repeat {
            return None;
        }
        match key.code.as_str() {
            "KeyB" if wheel => return Some(Act::Buy(false)),
            // Not while there is nothing to buy: it would come up by itself in the next zone.
            "KeyB" => return may.then_some(Act::Buy(true)),
            "Tab" => return Some(Act::Scores(true)),
            _ if !wheel => return None,
            _ => {}
        }
        let digit = key.code.strip_prefix("Digit").or_else(|| key.code.strip_prefix("Numpad"));
        if let Some(at) = digit.and_then(|digit| digit.parse().ok()).filter(|n| (1..=9).contains(n)) {
            return Some(Act::Pick(at));
        }
        Some(match key.key.as_str() {
            "Escape" => Act::Buy(false),
            "Backspace" if self.group.is_some() => Act::Back,
            "ArrowRight" | "ArrowDown" => Act::Step(1),
            "ArrowLeft" | "ArrowUp" => Act::Step(-1),
            _ => return None,
        })
    }

    pub fn view(&self, look: &Look, hud: &CsHud, team: i32) -> Html {
        let t = t();
        let all = slices(look, team, self.group);
        let sweep = if all.is_empty() { 360.0 } else { 360.0 / all.len() as f64 };
        // The groups begin with the gear on the left, a group's items at the top left.
        let start = if self.group.is_some() { -sweep } else { 270.0 - sweep / 2.0 };
        let shown = self.over.and_then(|at| all.get(at));
        let title = t.s("cs_buy_title", "Buy menu");
        let heading = match (self.group, shown) {
            (Some(group), _) => group_name(group),
            (None, Some(slice)) => &slice.name,
            (None, None) => title,
        };
        let say = |what: Act| act(&Msg::Hud(what));
        let back = say(Act::Back);
        html! {
            section class="csg-buy" data-key="buy" aria-label=(title) data-context=[self.group.is_some().then_some(&back)] {
                div class="csg-wheel" data-over=(say(Act::Over(None))) {
                    svg viewBox={ "0 0 " (short(SIZE)) " " (short(SIZE)) } role="group"
                        aria-label=(self.group.map_or_else(|| t.s("cs_buy_groups", "Categories"), group_name)) {
                        circle class="csg-wheel-hub" cx=(short(C)) cy=(short(C)) r=(short(INNER - GAP)) aria-hidden="true" {}
                        @if all.is_empty() { path class="csg-wheel-wedge" d=(wedge(0.0, 360.0)) aria-hidden="true" {} }
                        @for (at, slice) in all.iter().enumerate() {
                            (part(at, slice, start + at as f64 * sweep, sweep, self.over == Some(at)))
                        }
                    }
                    div class="csg-wheel-centre" {
                        span class="csg-wheel-heading" { (heading) }
                        @if self.group.is_some() && all.is_empty() {
                            span class="csg-wheel-time" { (t.s("cs_buy_empty", "Nothing to buy here")) }
                        } @else if let Some((slice, price)) = shown.and_then(|slice| Some((slice, slice.price?))) {
                            span class="csg-wheel-item" { (slice.name) }
                            span class="csg-wheel-money" data-short=[slice.off.then_some("true")] { (dollars(price)) }
                        } @else {
                            span class="csg-wheel-money" { (dollars(hud.money)) }
                            span class="csg-wheel-time" {
                                (t.with("cs_buy_time", "{{s}} s left", &[("s", &(hud.buy_time_left.ceil() as i64))]))
                            }
                        }
                        @if self.group.is_some() {
                            button type="button" class="csg-wheel-back" data-do=(back) { (t.s("cs_buy_back", "Back")) }
                        }
                    }
                    button type="button" class="csg-wheel-close" data-do=(say(Act::Buy(false))) aria-label=(t.s("cs_buy_close", "Close the buy menu")) { "×" }
                }
                p class="csg-wheel-hint" {
                    @if self.group.is_some() {
                        (t.s("cs_buy_hint_items", "Number key or click to buy · right click or Backspace to go back"))
                    } @else {
                        (t.s("cs_buy_hint_groups", "Number key or click to choose · B to close"))
                    }
                }
            }
        }
    }
}

fn part(at: usize, slice: &Slice, from: f64, sweep: f64, over: bool) -> Html {
    let (x, y) = polar(from + sweep / 2.0, LABEL);
    let item = slice.price.is_some();
    let label = match slice.price {
        Some(price) => t()
            .with("cs_buy_item", "{{name}}, ${{price}}", &[("name", &slice.name), ("price", &number(price))])
            .into_owned(),
        None => slice.name.clone(),
    };
    let key = (slice.key <= 9).then_some(slice.key);
    html! {
        g class="csg-wheel-slice" data-key={ (slice.name) (slice.command) } data-slice=(at) role="button" tabindex="0" aria-label=(label)
            aria-keyshortcuts=[key] aria-disabled=[slice.off.then_some("true")] data-hover=[over.then_some("true")]
            data-over=(act(&Msg::Hud(Act::Over(Some(at))))) data-do=(act(&Msg::Hud(Act::Pick(slice.key)))) {
            path class="csg-wheel-wedge" d=(wedge(from, from + sweep)) aria-hidden="true" {}
            g class="csg-wheel-text" aria-hidden="true" {
                @if let Some(key) = key {
                    text class="csg-wheel-key" x=(num(x)) y=(num(y - if item { 15.0 } else { 11.0 })) { (key) }
                }
                text class="csg-wheel-name" x=(num(x)) y=(num(if item { y } else { y + 4.0 }))
                    font-size=(num(label_size(&slice.name, sweep, if item { 10.0 } else { 11.0 }))) { (slice.name) }
                @if let Some(price) = slice.price {
                    text class="csg-wheel-price" x=(num(x)) y=(num(y + 13.0)) { (dollars(price)) }
                }
            }
        }
    }
}
