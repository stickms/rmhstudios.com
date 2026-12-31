//! `economy.ts`: rewards, the loss bonus, and what a `buy` is checked against on the host.

use crate::constants::*;
use crate::data::{Category, WeaponInfo, WeaponTable};
use crate::tables::TABLES;
use source_formats::keyvalues::js_trim;
use source_sim::game::v::js;
use std::sync::Arc;

/// After `streak` losses in a row.
pub fn loss_bonus(streak: f64) -> f64 {
    if streak <= 0.0 {
        return 0.0;
    }
    js::min(LOSS_BONUS_MAX, LOSS_BONUS_BASE + LOSS_BONUS_STEP * (streak - 1.0))
}

/// What each of the winners gets.
pub fn win_reward(reason: i32) -> f64 {
    match reason {
        CS_WIN_TARGET_BOMBED => CASH_WIN_BOMB,
        CS_WIN_BOMB_DEFUSED => CASH_WIN_DEFUSE,
        CS_WIN_TARGET_SAVED => CASH_WIN_TIME,
        _ => CASH_WIN_ELIMINATION,
    }
}

/// What one of the losers gets. A Terrorist who is alive when the time runs out gets nothing.
pub fn loss_reward(team: i32, streak: f64, reason: i32, alive_at_end: bool, bomb_planted: bool) -> f64 {
    if team == CS_TEAM_T && reason == CS_WIN_TARGET_SAVED && alive_at_end {
        return 0.0;
    }
    loss_bonus(streak) + if team == CS_TEAM_T && bomb_planted { CASH_LOSS_PLANTED } else { 0.0 }
}

pub fn kill_reward(table: &WeaponTable, weapon_def_index: i32) -> f64 {
    let w = if weapon_def_index >= 0 { table.by_defindex(weapon_def_index) } else { None };
    w.map_or(DEFAULT_KILL_AWARD, |w| w.kill_award)
}

// ── Buying ───────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub enum BuyItem {
    Weapon(Arc<WeaponInfo>),
    Armor { helmet: bool },
    Defuser,
}

/// The item a name means, and its price.
pub fn resolve_buy_item(table: &WeaponTable, name: &str) -> Option<(BuyItem, f64)> {
    let lower = name.to_lowercase();
    let n = js_trim(&lower);
    let full = TABLES.buy_aliases.get(n).map_or(n, String::as_str);
    let gear = |key: &str, price: f64| table.gear.get(key).map_or(price, |g| g.price);
    match full {
        "item_kevlar" => return Some((BuyItem::Armor { helmet: false }, gear(full, 650.0))),
        "item_assaultsuit" => return Some((BuyItem::Armor { helmet: true }, gear(full, 1000.0))),
        "item_defuser" => return Some((BuyItem::Defuser, gear(full, 400.0))),
        _ => {}
    }
    let info = table.get(full)?;
    if matches!(info.category, Category::Knife | Category::C4 | Category::Taser | Category::Equipment) {
        return None;
    }
    Some((BuyItem::Weapon(info.clone()), info.price))
}

/// What the checks read of the player and the round.
pub struct BuyContext<'a> {
    pub alive: bool,
    pub team: i32,
    pub money: f64,
    pub in_buy_zone: bool,
    pub buy_time: bool,
    /// Deathmatch: everything is free.
    pub free: bool,
    pub armor: f64,
    pub helmet: bool,
    pub defuser: bool,
    /// The name of the weapon in a slot, or ''.
    pub slot_weapon: &'a dyn Fn(i32) -> String,
    /// Whether one more grenade of this short name may be carried.
    pub can_carry: &'a dyn Fn(&str) -> bool,
}

/// The item and what the player pays, or why not.
pub fn check_buy(table: &WeaponTable, name: &str, cx: &BuyContext) -> Result<(BuyItem, f64), String> {
    let (item, mut price) = resolve_buy_item(table, name).ok_or_else(|| format!("unknown item \"{name}\""))?;
    let no = |why: &str| Err(why.to_string());
    if !cx.alive {
        return no("dead players cannot buy");
    }
    if !cx.in_buy_zone {
        return no("not in a buy zone");
    }
    if !cx.buy_time {
        return no("the buy time has expired");
    }
    match &item {
        BuyItem::Weapon(info) => {
            let short = &info.short;
            if info.team != 0 && info.team != cx.team {
                return Err(format!("{short} is not available to your team"));
            }
            if info.category == Category::Grenade {
                if !(cx.can_carry)(short) {
                    return Err(format!("you cannot carry any more {short}"));
                }
            } else if (cx.slot_weapon)(info.slot) == info.name {
                return Err(format!("you already have a {short}"));
            }
        }
        BuyItem::Armor { helmet } => {
            let full = cx.armor >= CS_MAX_ARMOR;
            if full && (!helmet || cx.helmet) {
                return no("you already have armor");
            }
            if *helmet && full && !cx.helmet {
                price = HELMET_ONLY_PRICE;
            } else if *helmet && cx.helmet {
                // The helmet is on and the vest worn down: only the vest is paid for.
                price = resolve_buy_item(table, "vest").map_or(price, |v| v.1);
            }
        }
        BuyItem::Defuser => {
            if cx.team != CS_TEAM_CT {
                return no("only Counter-Terrorists can buy a defuse kit");
            }
            if cx.defuser {
                return no("you already have a defuse kit");
            }
        }
    }
    if cx.free {
        price = 0.0;
    }
    if price > cx.money {
        return no("you have insufficient funds");
    }
    Ok((item, price))
}
