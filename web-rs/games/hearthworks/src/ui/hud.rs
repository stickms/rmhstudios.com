//! What stands over the town (`Hud.tsx`, `Customers.tsx`, `ViewControls.tsx`). "Play together" is React's.

use kit::{Html, act, html, number};

use super::art::icon;
use super::words::{milestone_text, t, unlock_name, utility_name, zone_name};
use super::{Dock, Msg, Panel, Town, armory, city, wardrobe};
use crate::engine::actions::{HIRE_COST, customer_premium};
use crate::engine::city::{utility_unlocked, zone_unlocked};
use crate::engine::city_commands::ROAD_COST;
use crate::engine::data::{BUILDINGS, CROPS, MILESTONES, RECIPES, UTILITIES, ZONES};
use crate::engine::ids::*;
use crate::play::store::{Tool, ViewKind};

fn building_icon(building: BuildingId) -> &'static str {
    match building {
        BuildingId::Road => "Route",
        BuildingId::Plot => "Sprout",
        BuildingId::Cottage => "House",
        BuildingId::Stall => "Store",
        BuildingId::Kitchen => "CookingPot",
        BuildingId::Park => "Trees",
        BuildingId::Harvester => "Cog",
    }
}

fn zone_icon(zone: ZoneId) -> &'static str {
    match zone {
        ZoneId::Homes => "House",
        ZoneId::Market => "Store",
        ZoneId::Workshop => "Factory",
    }
}

fn utility_icon(utility: UtilityId) -> &'static str {
    match utility {
        UtilityId::Well => "Droplet",
        UtilityId::Windmill => "Wind",
        UtilityId::Pump => "Droplets",
        UtilityId::Waterwheel => "Waves",
    }
}

/// Why a town tool is greyed out: the milestone that opens it.
fn lock_hint(unlock: &str) -> String {
    let by = MILESTONES.iter().find(|m| m.unlocks.iter().any(|one| one.0 == unlock));
    let milestone = by.map_or("", |m| milestone_text(m.id.0).0);
    t().with(
        "locked-until",
        "Reach {{milestone}} to unlock {{what}}.",
        &[("milestone", &milestone), ("what", &unlock_name(unlock))],
    )
    .into_owned()
}

fn tool_button(
    town: &Town,
    tool: Tool,
    label: &str,
    icon_name: &str,
    hint: Option<i64>,
    locked: Option<String>,
) -> Html {
    let active = town.store.tool == tool;
    let hint = hint.map(|hint| hint.to_string());
    let title = locked.clone().unwrap_or_else(|| match &hint {
        Some(hint) => [label, " · ", hint].concat(),
        None => label.to_owned(),
    });
    let next = if active { Tool::Inspect } else { tool };
    html! {
        button.hw-tool type="button" aria-pressed=(active) disabled[locked.is_some()] title=(title)
            data-do=(act(&Msg::Tool(next))) {
            (icon(icon_name, 20))
            span { (label) }
            @if let Some(hint) = &hint { span.hw-tool__hint { (hint) } }
        }
    }
}

fn chip(panel: Panel, open: Option<Panel>, icon_name: &str, label: &str, badge: usize) -> Html {
    html! {
        button class="hw-chip hw-chip--button" type="button" aria-expanded=(open == Some(panel))
            data-do=(act(&Msg::Panel(panel))) {
            (icon(icon_name, 18))
            span { (label) }
            @if badge > 0 { b.hw-badge { (badge) } }
        }
    }
}

fn top(town: &Town) -> Html {
    let t = t();
    let world = &town.store.world;
    let money = town.player().map_or(0, |p| p.money);
    let walking = town.store.view == ViewKind::Third;
    let waiting = world.npcs.iter().filter(|n| n.mode != CustomerMode::Leaving).count();
    let unclaimed = world.city.reached.len().saturating_sub(world.city.claimed.len());
    let open = town.panel;
    html! {
        header.hw-top {
            img.hw-logo src="/images/hearthworks/logo.png" alt="Hearthworks" height="40";
            div.hw-chip role="status" aria-label=(t.s("money-label", "Money")) {
                (icon("Coins", 18))
                span.hw-chip__value { (number(money as f64)) }
            }
            button class="hw-chip hw-chip--button" type="button" aria-pressed=(walking)
                title=(t.s("view-toggle-hint", "Switch view (V)")) data-do=(act(&Msg::ToggleView)) {
                (icon(if walking { "Map" } else { "Footprints" }, 18))
                span { @if walking { (t.s("view-plan", "Plan")) } @else { (t.s("view-walk", "Walk")) } }
            }
            (chip(Panel::City, open, "Landmark", t.s("city-title", "Town"), unclaimed))
            (chip(Panel::Customers, open, "Users", t.s("customers-title", "Customers"), waiting))
            (chip(Panel::Armory, open, "Crosshair", t.s("armory-title", "Back alley"), 0))
            (chip(Panel::Wardrobe, open, "Shirt", t.s("wardrobe-title", "Wardrobe"), 0))
            (chip(Panel::Pantry, open, "Wheat", t.s("pantry-title", "Pantry"), 0))
            button class="hw-chip hw-chip--button" type="button" data-do=(act(&Msg::MainMenu)) {
                (icon("Menu", 18))
                span { (t.s("main-menu", "Main menu")) }
            }
        }
    }
}

fn customers(town: &Town) -> Html {
    let t = t();
    let world = &town.store.world;
    // Someone already walking off has had their turn.
    let waiting: Vec<_> = world.npcs.iter().filter(|n| n.mode != CustomerMode::Leaving).collect();
    html! {
        section.hw-panel aria-label=(t.s("customers-title", "Customers")) {
            h2.hw-panel__title { (t.s("customers-title", "Customers")) }
            @if waiting.is_empty() {
                p.hw-muted {
                    (t.s("customers-empty", "No one is waiting. Customers come by once you have a market stall."))
                }
            } @else {
                ul.hw-list {
                    @for n in waiting {
                        @let pay = (n.want.def().price as f64 * n.qty as f64 * customer_premium(world)).floor();
                        @let have = town.player().and_then(|p| p.inventory.get(&n.want)).copied().unwrap_or(0);
                        li.hw-row data-key=(n.id) {
                            span { (n.want.def().name) " " b { "×" (n.qty) } }
                            button.hw-small type="button" disabled[have < n.qty] data-do=(act(&Msg::Serve(n.id))) {
                                (t.s("serve", "Serve")) " · +" (number(pay))
                            }
                        }
                    }
                }
            }
        }
    }
}

fn pantry(town: &Town) -> Html {
    let t = t();
    let held: Vec<(ItemId, i64)> = town
        .player()
        .map(|p| p.inventory.iter().filter(|(_, n)| **n > 0).map(|(item, n)| (*item, *n)).collect())
        .unwrap_or_default();
    html! {
        section.hw-panel aria-label=(t.s("pantry-title", "Pantry")) {
            h2.hw-panel__title { (t.s("pantry-title", "Pantry")) }
            @if held.is_empty() {
                p.hw-muted { (t.s("pantry-empty", "Nothing yet — plant something and wait for it to ripen.")) }
            } @else {
                ul.hw-list {
                    @for (item, n) in held {
                        li.hw-row data-key=(item.word()) {
                            span { (item.def().name) " " b { "×" (n) } }
                            @if item.def().contraband {
                                span.hw-muted { (t.s("street-only", "Street only")) }
                            } @else {
                                button.hw-small type="button" data-do=(act(&Msg::Sell(item))) {
                                    (t.s("sell-all", "Sell all")) " · " (number((item.def().price * n) as f64))
                                }
                            }
                        }
                    }
                }
            }
            h3.hw-panel__sub { (t.s("kitchen-title", "Kitchen")) }
            ul.hw-list {
                @for recipe in RECIPES.iter() {
                    li.hw-row data-key=(recipe.id) {
                        span { (recipe.name) }
                        button.hw-small type="button" data-do=(act(&Msg::Cook(recipe.id.0.into()))) {
                            (t.s("cook", "Cook"))
                        }
                    }
                }
            }
        }
    }
}

fn walk_controls() -> Html {
    let t = t();
    html! {
        p.hw-hint aria-hidden="true" { (t.s("hint-walk", "WASD move · Q/E turn · Space use · V plan view")) }
        // The thumb stick is drawn and not yet listened to: the kit says nothing of where a finger moves to.
        div.hw-stick role="presentation" { div.hw-stick__knob {} }
        button.hw-use type="button" aria-label=(t.s("use-label", "Use tool")) data-do=(act(&Msg::Use)) {
            (icon("Hand", 26))
        }
    }
}

fn dock(town: &Town) -> Html {
    let t = t();
    let world = &town.store.world;
    let farm = town.dock == Dock::Farm;
    let mode = |dock: Dock, icon_name: &str, label: &str| {
        html! {
            button.hw-mode type="button" aria-pressed=(town.dock == dock) data-do=(act(&Msg::Dock(dock))) {
                (icon(icon_name, 16))
                span { (label) }
            }
        }
    };
    html! {
        nav.hw-dock aria-label=(t.s("tools-label", "Tools")) data-mode=(if farm { "farm" } else { "city" }) {
            div.hw-dock__modes role="group" aria-label=(t.s("dock-modes", "Tool set")) {
                (mode(Dock::Farm, "Sprout", t.s("dock-farm", "Farm")))
                (mode(Dock::City, "Landmark", t.s("dock-city", "Town")))
            }
            (tool_button(town, Tool::Inspect, t.s("tool-look", "Look"), "MousePointer2", None, None))
            @if farm {
                @for &building in BuildingId::ALL.iter().filter(|&&b| b != BuildingId::Road) {
                    @let def = &BUILDINGS[building.index()];
                    (tool_button(town, Tool::Build { building }, def.name.0, building_icon(building), Some(def.cost),
                        None))
                }
                @for &crop in CropId::ALL {
                    @let def = &CROPS[crop.index()];
                    (tool_button(town, Tool::Plant { crop }, def.name.0, "Sprout", Some(def.seed_price), None))
                }
                (tool_button(town, Tool::Harvest, t.s("tool-harvest", "Harvest"), "Wheat", None, None))
                (tool_button(town, Tool::Hire, t.s("tool-hire", "Hire"), "Handshake", Some(HIRE_COST), None))
            } @else {
                (tool_button(town, Tool::Road, t.s("tool-road", "Road"), "Route", Some(ROAD_COST), None))
                @for &zone in ZoneId::ALL {
                    @let locked = (!zone_unlocked(world, zone)).then(|| lock_hint(&["zone:", zone.word()].concat()));
                    (tool_button(town, Tool::Zone { zone }, zone_name(zone), zone_icon(zone),
                        Some(ZONES[zone.index()].cost), locked))
                }
                @for &utility in UtilityId::ALL {
                    @let locked = (!utility_unlocked(world, utility))
                        .then(|| lock_hint(&["utility:", utility.word()].concat()));
                    (tool_button(town, Tool::Utility { utility }, utility_name(utility), utility_icon(utility),
                        Some(UTILITIES[utility.index()].cost), locked))
                }
            }
            (tool_button(town, Tool::Remove, t.s("tool-clear", "Clear"), "Trash2", None, None))
        }
    }
}

pub fn view(town: &Town) -> Html {
    html! {
        (top(town))
        @match town.panel {
            Some(Panel::Wardrobe) => { (wardrobe::view(town)) }
            Some(Panel::Customers) => { (customers(town)) }
            Some(Panel::City) => { (city::panel(town)) }
            Some(Panel::Armory) => { (armory::armory(town)) }
            _ => {}
        }
        (armory::vitals(town))
        @if town.panel == Some(Panel::Pantry) { (pantry(town)) }
        @if town.store.view == ViewKind::Third { (walk_controls()) }
        (dock(town))
        @if town.dock == Dock::City { (city::readout(town)) }
    }
}
