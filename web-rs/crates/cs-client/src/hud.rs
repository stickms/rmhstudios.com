//! `client/hud.ts`: Counter-Strike's part of the HUD, from the newest snapshot.

use source_cs::data::WeaponTable;
use source_sim::game::rules::LIFE_ALIVE;
use source_sim::game::v::js;
use source_sim::net::snapshot::{EntityState, NetValue};
use tf2_net::snapshots::{Snapshots, field};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    Freeze,
    #[default]
    Live,
    Planted,
    Over,
    GameOver,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weapon {
    pub slot: usize,
    pub name: String,
    pub short: String,
    pub clip: f64,
    pub reserve: f64,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bomb {
    pub time_left: f64,
    pub defusing: bool,
    pub defuse_left: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CsHud {
    pub deathmatch: bool,
    pub money: f64,
    pub armor: f64,
    pub helmet: bool,
    pub defuser: bool,
    pub has_c4: bool,
    pub can_buy: bool,
    /// 0 when it never ends.
    pub buy_time_left: f64,
    pub phase: Phase,
    /// None while the bomb ticks and between rounds.
    pub time_left: Option<f64>,
    pub round: f64,
    pub bomb: Option<Bomb>,
    pub round_winner: i32,
    pub win_reason: i32,
    /// How white the view is, to 1.
    pub flash: f64,
    pub planting: bool,
    pub defusing: bool,
    pub respawn_in: Option<f64>,
    pub protected: bool,
    pub weapons: Vec<Weapon>,
}

/// Seconds a flashbang's white takes to go at its end.
const FLASH_FADE: f64 = 3.0;

pub fn flash_opacity(now: f64, at: f64, duration: f64, alpha: f64) -> f64 {
    let left = at + duration - now;
    if duration <= 0.0 || left <= 0.0 {
        return 0.0;
    }
    js::min(1.0, left / FLASH_FADE) * js::min(1.0, alpha / 255.0)
}

pub(crate) fn num(of: Option<&EntityState>, name: &str) -> f64 {
    match of.and_then(|of| field(of, name)) {
        Some(NetValue::Num(n)) => *n,
        _ => 0.0,
    }
}

pub(crate) fn flag(of: Option<&EntityState>, name: &str) -> bool {
    match of.and_then(|of| field(of, name)) {
        Some(NetValue::Bool(on)) => *on,
        Some(NetValue::Num(n)) => *n != 0.0,
        _ => false,
    }
}

/// None before the round's record is here. `now` is the server's time.
pub fn build(snap: &Snapshots, table: &WeaponTable, now: f64) -> Option<CsHud> {
    let of = |kind: &'static str| snap.entities().filter(move |e| e.schema.kind == kind);
    let rules = of("cs_rules").next()?;
    let me = snap.local_player();
    let (r, m) = (|name: &str| num(Some(rules), name), |name: &str| num(me, name));
    let deathmatch = field(rules, "mode") == Some(&NetValue::Str("dm".into()));
    let c4 = of("cs_planted_c4").find(|c| !flag(Some(c), "exploded") && !flag(Some(c), "defused"));
    let winner = r("roundWinner");
    let phase = if flag(Some(rules), "gameOver") {
        Phase::GameOver
    } else if winner > 0.0 {
        Phase::Over
    } else if flag(Some(rules), "bombPlanted") {
        Phase::Planted
    } else if now < r("freezeEndsAt") {
        Phase::Freeze
    } else {
        Phase::Live
    };
    let until = |at: f64| js::max(0.0, at - now);
    let buy_time_left = if deathmatch { f64::INFINITY } else { until(r("buyEndsAt")) };
    let alive = me.is_some() && m("lifeState") as i32 == LIFE_ALIVE;
    let active = m("activeSlot");
    let weapons = snap.local_weapons().into_iter().filter_map(|(slot, x)| {
        let info = table.by_defindex(num(Some(x), "defindex") as i32)?;
        Some(Weapon {
            slot,
            name: info.name.clone(),
            short: info.short.clone(),
            clip: num(Some(x), "clip"),
            reserve: num(Some(x), "reserve"),
            active: active == slot as f64,
        })
    });
    let respawn_at = m("respawnAt");
    Some(CsHud {
        deathmatch,
        money: m("money"),
        armor: m("armor"),
        helmet: flag(me, "helmet"),
        defuser: flag(me, "defuser"),
        has_c4: flag(me, "hasC4"),
        can_buy: alive
            && flag(me, "inBuyZone")
            && buy_time_left > 0.0
            && !matches!(phase, Phase::Over | Phase::GameOver),
        buy_time_left: if buy_time_left.is_finite() { buy_time_left } else { 0.0 },
        phase,
        time_left: match phase {
            Phase::Freeze => Some(until(r("freezeEndsAt"))),
            Phase::Live => Some(until(r("roundEndsAt"))),
            _ => None,
        },
        round: r("roundNumber"),
        bomb: c4.map(|c4| {
            let n = |name: &str| num(Some(c4), name);
            let (defusing, ends) = (n("defuser") > 0.0, n("defuseEndsAt"));
            Bomb {
                time_left: until(n("explodesAt")),
                defusing,
                defuse_left: (defusing && ends > 0.0).then(|| until(ends)),
            }
        }),
        round_winner: winner as i32,
        win_reason: r("roundWinReason") as i32,
        flash: flash_opacity(now, m("flashAt"), m("flashDuration"), m("flashAlpha")),
        planting: flag(me, "planting"),
        defusing: flag(me, "defusing"),
        respawn_in: (deathmatch && !alive && respawn_at > 0.0).then(|| until(respawn_at)),
        protected: m("immuneUntil") > now,
        weapons: weapons.collect(),
    })
}
