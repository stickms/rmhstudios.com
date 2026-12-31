//! `rulesets/resolve.ts`: a ruleset's chain of layers composed into what the host sends.

use kit::data::{List, Text};

use super::{
    LayerDef, RulesetDef, Scalar, apply_forced_options, apply_practice_options, attrition_bans, get_layer, get_ruleset,
    sanitize_modifier_layers, trap_packs,
};
use crate::mp::types::{Comeback, LobbyOptions, ResolvedFlags, ResolvedRuleset, ResolvedTimer, RulesetTimerMode};
use crate::mp::value::{Record, Value};
use crate::mp::wire_codec::require_resolved_ruleset;

#[derive(Clone, Debug)]
pub struct ResolveInput {
    pub options: LobbyOptions,
    pub practice: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolveResult {
    pub resolved: ResolvedRuleset,
    /// The options with the forced values applied.
    pub options: LobbyOptions,
    pub locked: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ResolveError {
    UnknownRuleset(String),
    /// The result failed its schema.
    Invalid(String),
}

/// The active layers, in order, once each.
pub fn layer_chain(rs: &RulesetDef, options: &LobbyOptions) -> Vec<String> {
    let mut chain: Vec<String> = Vec::new();
    let mut add = |n: &str| {
        if get_layer(n).is_some() && !chain.iter().any(|c| c == n) {
            chain.push(n.to_owned());
        }
    };
    for n in rs.layers.0 {
        add(n.0);
    }
    add(rs.short.0);
    for n in rs.default_modifiers.0 {
        add(n.0);
    }
    if options.trap_cards {
        add("traps");
    }
    for n in sanitize_modifier_layers(&options.modifier_layers) {
        add(&n);
    }
    chain
}

/// The runtime modifiers that end up active.
pub fn modifier_layers_of(rs: &RulesetDef, options: &LobbyOptions) -> Vec<String> {
    let mut chain = layer_chain(rs, options);
    chain.retain(|l| l != rs.short.0 && !rs.layers.0.iter().any(|b| b.0 == l));
    chain
}

pub fn resolve_ruleset(input: &ResolveInput) -> Result<ResolveResult, ResolveError> {
    match get_ruleset(&input.options.ruleset) {
        Some(rs) => resolve_def(rs, input),
        None => Err(ResolveError::UnknownRuleset(input.options.ruleset.clone())),
    }
}

const BANNED: usize = 0;
const BANNED_SILENT: usize = 1;
const REWORKED: usize = 2;
const INCLUDED: usize = 3;

/// What a layer and a ruleset both have.
struct Source {
    lists: [List<Text>; 6],
    overrides: List<Text>,
    game_modifiers: List<(Text, Scalar)>,
    starting_params: List<(Text, f64)>,
}

macro_rules! source {
    ($s:expr, $overrides:expr) => {
        Source {
            lists: [
                $s.banned,
                $s.banned_silent,
                $s.reworked,
                $s.included,
                $s.spectral_banned_enhancements,
                $s.stickers,
            ],
            overrides: $overrides,
            game_modifiers: $s.game_modifiers,
            starting_params: $s.starting_params,
        }
    };
}

fn push_unique(out: &mut Vec<String>, keys: &[Text]) {
    for k in keys {
        if !out.iter().any(|o| o == k.0) {
            out.push(k.0.to_owned());
        }
    }
}

pub fn resolve_def(rs: &RulesetDef, input: &ResolveInput) -> Result<ResolveResult, ResolveError> {
    let forced = apply_forced_options(&input.options, Some(rs));
    let options = if input.practice { apply_practice_options(forced.options) } else { forced.options };
    let chain = layer_chain(rs, &options);
    let layers: Vec<&LayerDef> = chain.iter().filter_map(|n| get_layer(n)).collect();
    let mut sources: Vec<Source> = layers.iter().map(|l| source!(l, l.overrides)).collect();
    sources.push(source!(rs, List(&[])));

    let mut lists: [Vec<String>; 6] = Default::default();
    push_unique(&mut lists[BANNED], attrition_bans());
    for src in &sources {
        for list in &mut lists {
            list.retain(|k| !src.overrides.0.iter().any(|o| o.0 == k));
        }
        for (list, keys) in lists.iter_mut().zip(src.lists) {
            push_unique(list, keys.0);
        }
    }
    if !chain.iter().any(|l| l == "traps") {
        push_unique(&mut lists[BANNED_SILENT], trap_packs());
    }
    let all_bans: Vec<String> = lists[BANNED].iter().chain(&lists[BANNED_SILENT]).cloned().collect();
    lists[REWORKED].retain(|k| !all_bans.contains(k));
    lists[INCLUDED].retain(|k| !all_bans.contains(k));

    let mut game_modifiers: Record<Value> = Record::new();
    let mut starting_params: Record<f64> = Record::new();
    for src in &sources {
        for (key, value) in src.game_modifiers.0 {
            let value = match value {
                Scalar::Flag(b) => Value::Bool(*b),
                Scalar::Num(n) => Value::Num(*n),
                Scalar::Word(w) => Value::Str(w.0.to_owned()),
            };
            game_modifiers.insert(key.0, value);
        }
        for (key, value) in src.starting_params.0 {
            starting_params.insert(key.0, *value);
        }
    }

    let mut multiplayer_content = false;
    let mut enemy_location_disabled = false;
    let mut timer_display_threshold = None;
    let mut comeback = Comeback::Default;
    let mut pvp_base = None;
    let mut pvp_hand_increment = 0.0;
    let mut mode = RulesetTimerMode::Default;
    let mut mult = 1.0;
    let mut pressure_plus_hand = 0.0;
    for l in &layers {
        multiplayer_content = l.multiplayer_content.unwrap_or(multiplayer_content);
        if let Some(flags) = &l.flags {
            enemy_location_disabled = flags.enemy_location_disabled.unwrap_or(enemy_location_disabled);
            timer_display_threshold = flags.timer_display_threshold.or(timer_display_threshold);
            comeback = match flags.comeback.map(|c| c.0) {
                Some("majorleague") => Comeback::Majorleague,
                Some("sandbox") => Comeback::Sandbox,
                Some(_) => Comeback::Default,
                None => comeback,
            };
        }
        if let Some(timer) = &l.timer {
            pvp_base = timer.pvp_base.or(pvp_base);
            pvp_hand_increment = timer.pvp_hand_increment.unwrap_or(pvp_hand_increment);
            mode = match timer.mode.map(|m| m.0) {
                Some("pressure") => RulesetTimerMode::Pressure,
                Some("no_animation") => RulesetTimerMode::NoAnimation,
                Some("speedlatro") => RulesetTimerMode::Speedlatro,
                Some(_) => RulesetTimerMode::Default,
                None => mode,
            };
            mult = timer.mult.unwrap_or(mult);
            pressure_plus_hand = timer.pressure_plus_hand.unwrap_or(pressure_plus_hand);
        }
    }
    multiplayer_content = rs.multiplayer_content.unwrap_or(multiplayer_content);

    let [banned, banned_silent, reworked, included, spectral_banned_enhancements, stickers] = lists;
    let resolved = ResolvedRuleset {
        key: rs.key.0.to_owned(),
        multiplayer_content,
        banned,
        banned_silent,
        included,
        reworked,
        spectral_banned_enhancements,
        stickers,
        game_modifiers,
        starting_params,
        setup_hooks: layers.iter().filter(|l| l.hook).map(|l| l.name.0.to_owned()).collect(),
        layers: chain,
        flags: ResolvedFlags {
            the_order: options.the_order,
            enemy_location_disabled,
            timer_display_threshold,
            comeback,
        },
        timer: ResolvedTimer {
            enabled: options.timer,
            // To 1e-6, so that two thirds of 150 is 100.
            base: (f64::from(options.timer_base_seconds) * mult * 1e6 + 0.5).floor() / 1e6,
            increment: f64::from(options.timer_increment_seconds),
            forgiveness: i64::from(options.timer_forgiveness),
            pvp_base,
            pvp_hand_increment,
            mode,
            pressure_plus_hand,
            countdown: f64::from(options.pvp_countdown_seconds),
            mult,
        },
    };
    require_resolved_ruleset(&resolved).map_err(ResolveError::Invalid)?;
    Ok(ResolveResult { resolved, options, locked: forced.locked })
}

/// MP content is in the pool only with both gates on.
pub fn mp_content_pooled(resolved: &ResolvedRuleset, options: &LobbyOptions) -> bool {
    resolved.multiplayer_content && options.multiplayer_jokers
}

pub fn mp_decks_visible(resolved: &ResolvedRuleset, show_anyway: bool) -> bool {
    resolved.multiplayer_content || show_anyway
}
