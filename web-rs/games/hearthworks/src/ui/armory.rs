//! Health, heat and the gun in hand, and the back alley (`Armory.tsx`).

use kit::{Html, act, html, number};

use super::art::icon;
use super::city::filled;
use super::words::t;
use super::{Msg, Town};
use crate::engine::crime::{HEAT_MAX, HUSTLE_MARKUP, MAX_HP, WANTED_HEAT};
use crate::engine::data::WEAPONS;
use crate::engine::ids::{ItemId, WeaponId};
use crate::play::store::ViewKind;

fn meter(label: &str, value: i64, max: i64, class: &str, hot: bool) -> Html {
    html! {
        div class=(class) data-hot=[hot.then_some("true")] {
            span.hw-meter__label { (label) }
            div.hw-meter__track role="meter" aria-label=(label) aria-valuemin="0" aria-valuemax=(max)
                aria-valuenow=(value) {
                div.hw-meter__fill style=(filled(value, max)) {}
            }
            span.hw-meter__value { (value) }
        }
    }
}

fn health(hp: i64) -> Html {
    meter(t().s("vital-hp", "Health"), hp, MAX_HP, "hw-meter hw-meter--hp", false)
}

fn heat(heat: i64) -> Html {
    meter(t().s("vital-heat", "Heat"), heat, HEAT_MAX, "hw-meter hw-meter--heat", heat >= WANTED_HEAT)
}

/// Hidden until there is something to show.
pub fn vitals(town: &Town) -> Html {
    let t = t();
    let Some(me) = town.player() else { return html! {} };
    if me.hp >= MAX_HP && me.heat == 0 && me.arms.equipped.is_none() {
        return html! {};
    }
    let gun = me.arms.equipped.and_then(|id| Some((id, me.arms.guns.get(&id)?)));
    html! {
        div.hw-vitals aria-live="off" {
            (health(me.hp))
            (heat(me.heat))
            @if let Some((id, gun)) = gun {
                p.hw-vitals__ammo {
                    (icon("Crosshair", 14)) " " (id.def().name) " · " b { (gun.mag) " / " (gun.reserve) }
                    @if me.arms.reload_done_at > 0 { span { " · " (t.s("reloading", "Reloading…")) } }
                }
            }
            @if me.arms.downed_until > 0 {
                p.hw-vitals__ammo { (t.s("downed", "You are down. Waking at the meadow…")) }
            }
        }
        @if town.store.view == ViewKind::Third && me.arms.equipped.is_some() {
            button.hw-fire type="button" aria-label=(t.s("fire-label", "Fire (F)")) data-do=(act(&Msg::Fire)) {
                (icon("Crosshair", 26))
            }
        }
    }
}

/// What a street deal brings.
pub fn street_price(item: ItemId, qty: i64) -> f64 {
    ((item.def().price * qty) as f64 * HUSTLE_MARKUP).floor()
}

pub fn armory(town: &Town) -> Html {
    let t = t();
    let Some(me) = town.player() else { return html! {} };
    let held: Vec<(ItemId, i64)> = me.inventory.iter().filter(|(_, n)| **n > 0).map(|(item, n)| (*item, *n)).collect();
    let wanted = me.heat >= WANTED_HEAT;
    let markup = kit::js::short(HUSTLE_MARKUP);
    html! {
        section class="hw-panel hw-panel--tall" aria-label=(t.s("armory-title", "Back alley")) {
            h2.hw-panel__title { (t.s("armory-title", "Back alley")) }
            (health(me.hp))
            (heat(me.heat))
            p.hw-muted {
                @if wanted {
                    (t.s("heat-wanted", "The police are looking for you. Armed, they shoot; unarmed, they arrest."))
                } @else {
                    (t.s("heat-calm", "Street deals pay well and draw attention. Heat fades slowly."))
                }
            }
            h3.hw-panel__sub { (t.s("street-title", "Street deals")) }
            @if held.is_empty() {
                p.hw-muted { (t.s("street-empty", "Nothing to sell. Brew something in a kitchen.")) }
            } @else {
                ul.hw-list {
                    @for (item, n) in held {
                        li.hw-row data-key=(item.word()) {
                            span { (item.def().name) " " b { "×" (n) } }
                            button.hw-small type="button" data-do=(act(&Msg::Hustle(item)))
                                title=(t.with("hustle-hint", "Sold on the street at ×{{markup}}; you gain heat",
                                    &[("markup", &markup)])) {
                                (t.s("hustle", "Hustle")) " · " (number(street_price(item, n)))
                            }
                        }
                    }
                }
            }
            h3.hw-panel__sub { (t.s("guns-title", "Guns")) }
            ul.hw-list {
                @for &id in WeaponId::ALL {
                    @let def = &WEAPONS[id.index()];
                    @let gun = me.arms.guns.get(&id);
                    @let equipped = me.arms.equipped == Some(id);
                    @let full = gun.is_some_and(|gun| gun.reserve >= def.max_mags * def.magazine);
                    @let price = if gun.is_some() { def.ammo_price } else { def.price };
                    li.hw-gun data-key=(id.word()) {
                        div.hw-row { span { b { (def.name) } " " span.hw-muted { (def.inspired_by) } } }
                        p class="hw-muted hw-gun__stats" {
                            (t.with("gun-stats",
                                "{{damage}} dmg × {{pellets}} · {{range}} tiles · {{mag}} rounds",
                                &[("damage", &kit::js::short(def.damage)), ("pellets", &def.pellets),
                                    ("range", &kit::js::short(def.range)), ("mag", &def.magazine)]))
                            @if let Some(gun) = gun { " · " b { (gun.mag) " / " (gun.reserve) } }
                        }
                        div class="hw-row hw-gun__actions" {
                            button.hw-small type="button" disabled[full || me.money < price]
                                data-do=(act(&Msg::BuyWeapon(id))) {
                                @if gun.is_some() { (t.s("gun-ammo", "Buy magazine")) }
                                @else { (t.s("gun-buy", "Buy")) }
                                " · " (number(price as f64))
                            }
                            @if gun.is_some() {
                                button.hw-small type="button" aria-pressed=(equipped)
                                    data-do=(act(&Msg::Equip((!equipped).then_some(id)))) {
                                    @if equipped { (t.s("gun-holster", "Holster")) }
                                    @else { (t.s("gun-equip", "Equip")) }
                                }
                            }
                            @if gun.is_some() && equipped {
                                button.hw-small type="button" data-do=(act(&Msg::Reload)) {
                                    (icon("RotateCcw", 14)) " " (t.s("gun-reload", "Reload (R)"))
                                }
                            }
                        }
                    }
                }
            }
            p.hw-muted {
                (icon("Flame", 14)) " " (t.s("gun-keys", "F fire in the direction you face · R reload"))
            }
            p.hw-muted {
                (icon("Heart", 14)) " "
                (t.s("gun-law", "Armed or firing, you are shot at. Unarmed, you are arrested."))
            }
        }
    }
}
