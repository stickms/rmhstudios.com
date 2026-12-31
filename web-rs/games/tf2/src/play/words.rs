//! The names the panels look up by number (`strings.ts`), and the HUD's `#Token` words (`hudTokens`).

use std::borrow::Cow;

use crate::t;

/// By the game's class number, 0 for random.
pub fn class(cls: i32) -> &'static str {
    let t = t();
    match cls {
        0 => t.s("class_random", "Random"),
        1 => t.s("class_scout", "Scout"),
        2 => t.s("class_sniper", "Sniper"),
        3 => t.s("class_soldier", "Soldier"),
        4 => t.s("class_demoman", "Demoman"),
        5 => t.s("class_medic", "Medic"),
        6 => t.s("class_heavy", "Heavy"),
        7 => t.s("class_pyro", "Pyro"),
        8 => t.s("class_spy", "Spy"),
        9 => t.s("class_engineer", "Engineer"),
        _ => "",
    }
}

pub fn team(team: i32) -> &'static str {
    let t = t();
    match team {
        0 => t.s("team_unassigned", "Unassigned"),
        1 => t.s("team_spectator", "Spectator"),
        2 => t.s("team_red", "RED"),
        3 => t.s("team_blu", "BLU"),
        _ => "",
    }
}

/// The win panel's reason line (`WINREASON_*`).
pub fn win_reason(reason: i32, team: &str) -> Cow<'static, str> {
    let (key, english) = match reason {
        1 => ("win_all_points", "{{team}} captured all control points"),
        2 => ("win_opponents_dead", "{{team}} killed all opponents"),
        3 => ("win_flag_limit", "{{team}} captured the enemy intelligence"),
        4 => ("win_defended", "{{team}} successfully defended until time ran out"),
        6 => ("win_time_limit", "{{team}} had the most points when time ran out"),
        _ => ("win_generic", "{{team}} wins the round"),
    };
    t().with(key, english, &[("team", &team)])
}

/// The token's words, or `otherwise` for one the HUD has none for.
pub fn localize(token: &str, otherwise: &str) -> String {
    let token = token.to_lowercase();
    let found = TOKENS.iter().find(|(name, ..)| *name == token);
    found.map_or_else(|| otherwise.to_owned(), |(_, key, english)| t().s(key, english).to_owned())
}

/// Token, key and English.
const TOKENS: &[(&str, &str, &str)] = &[
    ("tf_ubercharge", "hudtok_ubercharge", "ÜBERCHARGE"),
    ("tf_uberchargeminhud", "hudtok_ubercharge", "ÜBERCHARGE"),
    ("tf_individualubercharges", "hudtok_ubercharges", "ÜBERCHARGES"),
    ("tf_individualuberchargesminhud", "hudtok_ubercharges", "ÜBERCHARGES"),
    ("tf_charge", "hudtok_charge", "CHARGE"),
    ("tf_ball", "hudtok_ball", "BALL"),
    ("freezepanel_killer", "hudtok_killed_by", "You were killed by"),
    ("freezepanel_item", "hudtok_their_weapon", "Their weapon"),
    ("winpanel_pointsthisround", "hudtok_points_round", "Points this round"),
    ("winpanel_killstreakleader", "hudtok_streak_leader", "Longest kill streak"),
    ("winpanel_killstreakmaxcount", "hudtok_streak_count", "Kills"),
    ("building_hud_building", "hudtok_building", "Building…"),
    ("building_hud_sentry_not_built", "hudtok_sentry_not_built", "Sentry Gun not built"),
    ("building_hud_dispenser_not_built", "hudtok_dispenser_not_built", "Dispenser not built"),
    ("building_hud_disp_sentry_not_built", "hudtok_not_built", "Not built"),
    ("building_hud_tele_not_built", "hudtok_entrance_not_built", "Teleporter Entrance not built"),
    ("building_hud_tele_exit_not_built", "hudtok_exit_not_built", "Teleporter Exit not built"),
    ("building_hud_sapper_not_built", "hudtok_sapper", "Sapper"),
    ("building_hud_sentry_upgrade", "hudtok_upgrade", "Upgrade"),
    ("building_hud_sentry_kills_assists", "hudtok_kills", "Kills"),
    ("building_hud_tele_charging", "hudtok_charging", "Charging…"),
    ("building_hud_tele_times_used", "hudtok_times_used", "Times used"),
    ("msg_captured", "hudtok_msg_captured", "captured"),
    ("msg_captured_multiple", "hudtok_msg_captured", "captured"),
    ("msg_defended", "hudtok_msg_defended", "defended"),
    ("msg_dominating", "hudtok_msg_dominating", "is DOMINATING"),
    ("msg_revenge", "hudtok_msg_revenge", "got REVENGE on"),
    ("msg_pickedupflag", "hudtok_msg_picked_up", "picked up the intelligence"),
    ("msg_capturedflag", "hudtok_msg_captured_flag", "captured the intelligence"),
    ("msg_defendedflag", "hudtok_msg_defended_flag", "defended the intelligence"),
    ("deathmsg_suicide", "hudtok_death_suicide", "bid farewell, cruel world"),
    ("deathmsg_assistedsuicide", "hudtok_death_finished", "finished off"),
    ("deathmsg_assistedsuicide_multiple", "hudtok_death_finished", "finished off"),
    ("deathmsg_fall", "hudtok_death_fall", "fell to a clumsy, painful death"),
    ("tf_object_dispenser", "building_dispenser", "Dispenser"),
    ("tf_object_tele", "hudtok_teleporter", "Teleporter"),
    ("tf_object_sentry", "building_sentry", "Sentry Gun"),
    ("tf_object_sapper", "hudtok_electro_sapper", "Electro Sapper"),
    ("game_respawntime_now", "hudtok_respawn_now", "Prepare to respawn"),
    ("game_respawntime_in_sec", "hudtok_respawn_in_one", "Respawn in: 1 second"),
    ("game_respawntime_in_secs", "hudtok_respawn_in_secs", "Respawn in: %s1 seconds"),
    ("game_respawntime_next_round", "hudtok_respawn_next_round", "Respawn in: Wait for next round"),
    ("game_respawntime_stalemate", "hudtok_respawn_stalemate", "No respawning in Sudden Death"),
    ("tf_arena_norespawning", "hudtok_respawn_arena", "No respawning in Arena Mode"),
    ("freezepanel_killer_dead", "hudtok_killed_by_late", "You were killed by the late"),
    ("freezepanel_nemesis", "hudtok_killed_again_by", "You were killed again by"),
    ("freezepanel_nemesis_dead", "hudtok_killed_again_by_late", "You were killed again by the late"),
    ("freezepanel_killerobject", "hudtok_killed_by_object", "You were killed by the %objectkiller% of"),
    (
        "freezepanel_killerobject_dead",
        "hudtok_killed_by_object_late",
        "You were killed by the %objectkiller% of the late",
    ),
    ("tf_newnemesis", "hudtok_new_nemesis", "New Nemesis"),
    ("tf_freezenemesis", "hudtok_nemesis", "Nemesis"),
    ("tf_gotrevenge", "hudtok_got_revenge", "Revenge"),
    ("tf_cantchangeteamnow", "hudtok_tf_cantchangeteamnow", "You can't change team at this time."),
    ("tf_cantchangeclassnow", "hudtok_tf_cantchangeclassnow", "You can't change class at this time."),
    ("tf_not_enough_resources", "hudtok_no_metal", "Not enough metal"),
    ("tf_ctf_wrong_goal", "hudtok_wrong_goal", "Take the ENEMY INTELLIGENCE back to YOUR BASE."),
    ("tf_ctf_no_tele", "hudtok_no_tele", "You cannot TELEPORT with the INTELLIGENCE"),
    ("tf_ctf_playerteampickup", "hudtok_ours_took", "Your team TOOK the ENEMY INTELLIGENCE"),
    ("tf_ctf_playerteamdrop", "hudtok_ours_dropped", "Your team DROPPED the ENEMY INTELLIGENCE"),
    ("tf_ctf_playerteamreset", "hudtok_ours_returned", "Your INTELLIGENCE was RETURNED"),
    ("tf_ctf_playerteamcapture", "hudtok_ours_captured", "Your team CAPTURED the ENEMY INTELLIGENCE"),
    ("tf_ctf_otherteampickup", "hudtok_theirs_took", "Your INTELLIGENCE has been TAKEN"),
    ("tf_ctf_otherteamdrop", "hudtok_theirs_dropped", "Your INTELLIGENCE has been DROPPED"),
    ("tf_ctf_otherteamreset", "hudtok_theirs_returned", "The ENEMY INTELLIGENCE was RETURNED"),
    ("tf_ctf_otherteamcapture", "hudtok_theirs_captured", "Your INTELLIGENCE was CAPTURED"),
];
