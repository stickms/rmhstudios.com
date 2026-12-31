//! What the game says itself, in the player's language, or in ours when the HUD's files lack it.

use source_sim::game::data::find_tf2_local_map;
use tf2_hud::language::Tokens;

use crate::hud::state::BuildingKind;

/// A token without its `#`, with `%s1` and the next filled in.
pub fn say(strings: &Tokens, token: &str, otherwise: &str, args: &[&str]) -> String {
    let text = strings.get(&token.to_lowercase()).map_or(otherwise, String::as_str);
    let mut out = text.to_owned();
    for (at, arg) in args.iter().enumerate() {
        out = out.replace(&["%s", &(at + 1).to_string()].concat(), arg);
    }
    out
}

/// The name of a map's file as the game shows it (`GetMapDisplayName`).
pub fn map_name(map: &str) -> String {
    if let Some(known) = find_tf2_local_map(map) {
        return known.title.clone();
    }
    let small = map.to_lowercase();
    let name = small.strip_suffix("_final").or_else(|| small.strip_suffix("_final1")).unwrap_or(&small);
    let kinds =
        ["cp_", "tc_", "pl_", "ad_", "sd_", "rd_", "pd_", "ctf_", "plr_", "koth_", "pass_", "mvm_", "arena_"];
    kinds.iter().find_map(|kind| name.strip_prefix(kind)).unwrap_or(name).replace('_', " ")
}

/// A class's token, and its name in English.
pub fn class(class: i32) -> Option<(&'static str, &'static str)> {
    Some(match class {
        1 => ("TF_Class_Name_Scout", "Scout"),
        2 => ("TF_Class_Name_Sniper", "Sniper"),
        3 => ("TF_Class_Name_Soldier", "Soldier"),
        4 => ("TF_Class_Name_Demoman", "Demoman"),
        5 => ("TF_Class_Name_Medic", "Medic"),
        6 => ("TF_Class_Name_HWGuy", "Heavy"),
        7 => ("TF_Class_Name_Pyro", "Pyro"),
        8 => ("TF_Class_Name_Spy", "Spy"),
        9 => ("TF_Class_Name_Engineer", "Engineer"),
        _ => return None,
    })
}

pub fn building(kind: BuildingKind) -> (&'static str, &'static str) {
    match kind {
        BuildingKind::Sentry => ("TF_Object_Sentry", "Sentry Gun"),
        BuildingKind::Dispenser => ("TF_Object_Dispenser", "Dispenser"),
        BuildingKind::Entrance | BuildingKind::Exit => ("TF_Object_Tele", "Teleporter"),
    }
}

/// `%changeclass%` becomes the key it is on (`UTIL_ReplaceKeyBindings`).
pub fn with_keys(text: &str, keys: Option<&Tokens>) -> String {
    let is_action = |name: &str| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'+' | b' '))
    };
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        match after.split_once('%').filter(|(name, _)| is_action(name)) {
            Some((name, after)) => {
                let action = name.strip_prefix('+').unwrap_or(name).to_lowercase();
                out.push_str(keys.and_then(|keys| keys.get(&action)).map_or("< not bound >", String::as_str));
                rest = after;
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}
