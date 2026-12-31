//! `rulesets/options.ts`: lobby options, their defaults and what a ruleset forces.

use super::{RulesetDef, Scalar, advanced_layers, get_layer, get_ruleset};
use crate::mp::types::{GAMEMODE, LOBBY_OPTION_KEYS, LobbyKind, LobbyOptions, QueueMode, Shape};
use crate::mp::value::{Value, from_value, to_value};
use crate::mp::wire_codec::check_lobby_option;

const DEFAULTS: &str = include_str!("../../../data/default-options.json");

pub fn default_lobby_options() -> LobbyOptions {
    crate::mp::value::read(DEFAULTS).unwrap_or_else(|| LobbyOptions {
        // Only if the table and the type disagree, which a test forbids.
        ruleset: "ruleset_mp_balanced".into(),
        gamemode: GAMEMODE.into(),
        trap_cards: false,
        manhunt_hunter_lives: 7,
        starting_lives: 4,
        pvp_start_round: 2,
        timer: true,
        timer_base_seconds: 150,
        timer_increment_seconds: 60,
        timer_forgiveness: 0,
        pvp_countdown_seconds: 3,
        death_on_round_loss: true,
        gold_on_life_loss: true,
        no_gold_on_round_loss: false,
        custom_seed: "random".into(),
        the_order: true,
        hide_score_until_played: false,
        preview_disabled: false,
        normal_bosses: false,
        different_seeds: false,
        different_decks: false,
        random_loadout: false,
        multiplayer_jokers: true,
        modifier_layers: Vec::new(),
        seat_grace_ms: 120_000,
    })
}

pub fn shape_for(queue_mode: QueueMode, practice: bool) -> Shape {
    Shape {
        nemesis_pairing: queue_mode == QueueMode::PvpNemesis,
        manhunt: queue_mode == QueueMode::PvpManhunt,
        team_based: queue_mode == QueueMode::PvpTeams,
        practice: practice.then_some(true),
    }
}

pub fn default_ruleset_for(queue_mode: QueueMode) -> &'static str {
    if queue_mode == QueueMode::PvpSmallworld { "ruleset_mp_smallworld" } else { "ruleset_mp_balanced" }
}

pub fn default_options_for(queue_mode: QueueMode) -> LobbyOptions {
    LobbyOptions {
        modifier_layers: Vec::new(),
        ruleset: default_ruleset_for(queue_mode).into(),
        ..default_lobby_options()
    }
}

/// Public Nemesis is 1v1; everything else up to 16.
pub fn max_players_for(queue_mode: QueueMode, kind: LobbyKind) -> u32 {
    if kind == LobbyKind::Casual && queue_mode == QueueMode::PvpNemesis { 2 } else { 16 }
}

/// Only Advanced layers, in their own order, once each; of an exclusive group the first.
pub fn sanitize_modifier_layers<S: AsRef<str>>(layers: &[S]) -> Vec<String> {
    let mut groups: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for name in advanced_layers() {
        if !layers.iter().any(|l| l.as_ref() == name) {
            continue;
        }
        if let Some(group) = get_layer(name).and_then(|l| l.group) {
            if groups.contains(&group.0) {
                continue;
            }
            groups.push(group.0);
        }
        out.push(name.to_owned());
    }
    out
}

/// Untrusted options over a base, field by field: one that fails its check keeps the base's value.
pub fn sanitize_options(input: &Value, base: &LobbyOptions) -> LobbyOptions {
    let Some(rec) = input.as_object() else {
        // An array has none of the keys; TypeScript returns the base untouched for what is no object.
        return if input.as_array().is_some() { tidy(base.clone(), base) } else { base.clone() };
    };
    let Value::Obj(mut out) = to_value(base) else { return base.clone() };
    for key in LOBBY_OPTION_KEYS {
        if let Some(value) = rec.get(key).and_then(|v| check_lobby_option(key, v)) {
            out.insert(key, value);
        }
    }
    let out = from_value(&Value::Obj(out)).unwrap_or_else(|| base.clone());
    tidy(out, base)
}

fn tidy(mut out: LobbyOptions, base: &LobbyOptions) -> LobbyOptions {
    if get_ruleset(&out.ruleset).is_none() {
        out.ruleset.clone_from(&base.ruleset);
    }
    out.modifier_layers = sanitize_modifier_layers(&out.modifier_layers);
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForcedResult {
    pub options: LobbyOptions,
    /// The option keys the ruleset forces, shown locked.
    pub locked: Vec<String>,
}

fn force(out: &mut LobbyOptions, key: &str, value: Scalar) {
    let number = |v: Scalar| match v {
        Scalar::Num(n) => Some(n as u32),
        _ => None,
    };
    let flag = |v: Scalar| match v {
        Scalar::Flag(b) => Some(b),
        _ => None,
    };
    // The keys the tables force today; a test holds the tables to this list.
    match key {
        "theOrder" => out.the_order = flag(value).unwrap_or(out.the_order),
        "timer" => out.timer = flag(value).unwrap_or(out.timer),
        "previewDisabled" => out.preview_disabled = flag(value).unwrap_or(out.preview_disabled),
        "timerBaseSeconds" => out.timer_base_seconds = number(value).unwrap_or(out.timer_base_seconds),
        "timerForgiveness" => out.timer_forgiveness = number(value).unwrap_or(out.timer_forgiveness),
        "startingLives" => out.starting_lives = number(value).unwrap_or(out.starting_lives),
        _ => {}
    }
}

/// The ruleset's forced options; an unknown ruleset is left as it is.
pub fn apply_forced_options(options: &LobbyOptions, def: Option<&RulesetDef>) -> ForcedResult {
    let mut out = LobbyOptions { the_order: true, ..options.clone() };
    let mut locked: Vec<String> = Vec::new();
    let Some(rs) = def.or_else(|| get_ruleset(&options.ruleset)) else {
        return ForcedResult { options: out, locked };
    };
    let mut forced: Vec<&[(kit::data::Text, Scalar)]> = Vec::new();
    for name in rs.layers.0 {
        if let Some(l) = get_layer(name.0) {
            forced.push(l.force_options.0);
        }
    }
    if let Some(own) = get_layer(rs.short.0)
        && !rs.layers.0.contains(&rs.short)
    {
        forced.push(own.force_options.0);
    }
    forced.push(rs.force_options.0);
    for (key, value) in forced.into_iter().flatten() {
        force(&mut out, key.0, *value);
        if !locked.iter().any(|k| k == key.0) {
            locked.push(key.0.to_owned());
        }
    }
    ForcedResult { options: out, locked }
}

/// The Order on, PvP from ante 2, no timer.
pub fn apply_practice_options(options: LobbyOptions) -> LobbyOptions {
    LobbyOptions { the_order: true, pvp_start_round: 2, timer: false, ..options }
}
