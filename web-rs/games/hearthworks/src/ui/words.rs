//! The words the screens share, with the keys the React page has for them.

use std::borrow::Cow;

use kit::{T, use_t};

use crate::engine::city_cells::DEFAULT_TAX_RATE;
use crate::engine::city_commands::MIN_TAX_RATE;
use crate::engine::ids::*;

pub fn t() -> T {
    use_t("c-hearthworks")
}

pub fn saves() -> T {
    use_t("hearthworks-saves")
}

pub fn signed(n: i64) -> String {
    if n > 0 { ["+", &n.to_string()].concat() } else { n.to_string() }
}

pub fn zone_name(zone: ZoneId) -> &'static str {
    match zone {
        ZoneId::Homes => t().s("zone-homes", "Homes"),
        ZoneId::Market => t().s("zone-market", "Shops"),
        ZoneId::Workshop => t().s("zone-workshop", "Workshops"),
    }
}

pub fn utility_name(kind: UtilityId) -> &'static str {
    match kind {
        UtilityId::Well => t().s("util-well", "Well"),
        UtilityId::Windmill => t().s("util-windmill", "Windmill"),
        UtilityId::Pump => t().s("util-pump", "Pumping station"),
        UtilityId::Waterwheel => t().s("util-waterwheel", "Water wheel"),
    }
}

/// A milestone's name and goal. One that this build does not know has its id for a name.
pub fn milestone_text(id: &str) -> (&str, &'static str) {
    let t = t();
    match id {
        "hamlet" => (
            t.s("ms-hamlet", "Hamlet"),
            t.s("ms-hamlet-goal", "16 residents, light and water for most of them, and a shop."),
        ),
        "village" => (
            t.s("ms-village", "Village"),
            t.s("ms-village-goal", "30 residents, 12 jobs, and neighbours who are content."),
        ),
        "commons" => (t.s("ms-commons", "Green commons"), t.s("ms-commons-goal", "3 parks and a happy village of 40.")),
        "town" => {
            (t.s("ms-town", "Town"), t.s("ms-town-goal", "80 residents, 3 dense lots, and the books in the black."))
        }
        "city" => {
            (t.s("ms-city", "City"), t.s("ms-city-goal", "200 residents, 3 workshops, and the lights on everywhere."))
        }
        _ => (id, ""),
    }
}

/// A town event: its name, and what it does.
pub fn event_text(id: CityEventId) -> (&'static str, &'static str) {
    let t = t();
    match id {
        CityEventId::Festival => (
            t.s("event-festival", "Festival"),
            t.s("event-festival-effect", "People are happier and shops do a little more business."),
        ),
        CityEventId::TradeFair => (
            t.s("event-trade-fair", "Market fair"),
            t.s("event-trade-fair-effect", "Shops and workshops earn half as much again."),
        ),
        CityEventId::Harvest => {
            (t.s("event-harvest", "Harvest windfall"), t.s("event-harvest-effect", "Taxes bring in a third more."))
        }
        CityEventId::Storm => (
            t.s("event-storm", "Power-line storm"),
            t.s("event-storm-effect", "Windmills and water wheels give less power. Nobody leaves."),
        ),
        CityEventId::DrySpell => (
            t.s("event-dry-spell", "Dry spell"),
            t.s("event-dry-spell-effect", "Wells and pumps give less water. Nobody leaves."),
        ),
    }
}

pub fn tax_effect(rate: i64) -> &'static str {
    let t = t();
    if rate == DEFAULT_TAX_RATE {
        t.s("tax-effect-standard", "Standard rate. People are neither pleased nor bothered.")
    } else if rate > DEFAULT_TAX_RATE {
        t.s(
            "tax-effect-high",
            "Higher taxes bring in more from each resident, but people are less happy and fewer move in.",
        )
    } else if rate == MIN_TAX_RATE {
        t.s("tax-effect-none", "No taxes. People are glad and more move in, but the town earns nothing from them.")
    } else {
        t.s("tax-effect-low", "Lower taxes keep people happy and draw more in, but the town earns less.")
    }
}

/// What a milestone opens: `zone:workshop`, `utility:pump`.
pub fn unlock_name<'a>(unlock: &'a str) -> &'a str {
    match unlock.split_once(':') {
        Some(("zone", word)) => ZoneId::of(word).map_or(unlock, |zone| zone_name(zone)),
        Some(("utility", word)) => UtilityId::of(word).map_or(unlock, |kind| utility_name(kind)),
        _ => unlock,
    }
}

/// Why something was refused.
pub fn reason(word: &str) -> Cow<'static, str> {
    let t = t();
    Cow::Borrowed(match word {
        "unknown-player" => t.s("err-unknown-player", "You are not in this world yet."),
        "out-of-bounds" => t.s("err-out-of-bounds", "That is off the map."),
        "bad-terrain" => t.s("err-bad-terrain", "You can only build on open grass."),
        "occupied" => t.s("err-occupied", "That spot is already taken."),
        "nothing-there" => t.s("err-nothing-there", "There is nothing there."),
        "no-plot" => t.s("err-no-plot", "Seeds need a farm plot first."),
        "not-ripe" => t.s("err-not-ripe", "It is not ripe yet."),
        "cannot-afford" => t.s("err-cannot-afford", "Not enough money."),
        "missing-ingredients" => t.s("err-missing", "You do not have enough of that."),
        "no-kitchen" => t.s("err-no-kitchen", "Build a kitchen first."),
        "no-stall" => t.s("err-no-stall", "Build a market stall to sell things."),
        "unknown-recipe" => t.s("err-unknown-recipe", "You do not know that recipe."),
        "bad-amount" => t.s("err-bad-amount", "That is not a valid amount."),
        "too-far" => t.s("err-too-far", "Get closer first."),
        "depleted" => t.s("err-depleted", "Nothing left there for now."),
        "no-such-npc" => t.s("err-no-such-npc", "They have already gone."),
        "no-cottage" => t.s("err-no-cottage", "Hire people at a cottage."),
        "too-many-workers" => t.s("err-too-many-workers", "That cottage is full."),
        "unknown-skin" => t.s("err-unknown-skin", "That look does not exist."),
        "already-owned" => t.s("err-already-owned", "You already own that look."),
        "not-owned" => t.s("err-not-owned", "Buy that look first."),
        "contraband" => t.s("err-contraband", "No stall will buy that. Hustle it on the street."),
        "unknown-weapon" => t.s("err-unknown-weapon", "There is no such gun."),
        "no-weapon" => t.s("err-no-weapon", "Buy that gun and equip it first."),
        "no-ammo" => t.s("err-no-ammo", "Out of ammo."),
        "bad-aim" => t.s("err-bad-aim", "Aim somewhere else."),
        "downed" => t.s("err-downed", "You are down."),
        "bad-shape" => t.s("err-bad-shape", "Roads run in straight lines. Drag out an L if you need a corner."),
        "locked" => t.s("err-locked", "Not unlocked yet. Reach the next milestone."),
        "no-shore" => t.s("err-no-shore", "That needs open water right beside it."),
        "unknown-milestone" => t.s("err-unknown-milestone", "There is no such milestone."),
        "not-reached" => t.s("err-not-reached", "You have not reached that milestone yet."),
        "already-claimed" => t.s("err-already-claimed", "That reward has already been claimed."),
        _ => t.s("err-generic", "That did not work."),
    })
}
