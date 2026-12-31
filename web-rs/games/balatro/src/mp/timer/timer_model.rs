//! `timer/timer-model.ts`: the timers every peer runs for itself, a pure machine.

use serde::{Deserialize, Serialize};

use crate::mp::types::{LobbyOptions, ResolvedRuleset, RulesetTimerMode};

pub const SPEEDLATRO_BASE: f64 = 147.0;
pub const SPEEDLATRO_PVP: f64 = 73.5;
pub const SPEEDLATRO_GRACE: f64 = 4.0;
pub const ANIM_BUDGET_CAP: f64 = 40.0;
pub const ANIM_BUDGET_REFILL_PER_S: f64 = 2.5;
pub const PRESSURE_SPEEDUP: f64 = 2.0;
pub const SPEEDLATRO_SPEEDUP: f64 = 2.0;
/// Whole seconds above this, one decimal at or below.
pub const DECIMAL_BELOW: f64 = 9.95;
pub const PREVIEW_COST: f64 = 3.5;
pub const PREVIEW_FLOOR: f64 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CueMode {
    #[default]
    Always,
    Once,
    Off,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerConfig {
    pub enabled: bool,
    /// The layer's multiplier applied.
    pub base: f64,
    pub increment: f64,
    pub forgiveness: i64,
    pub pvp_base: Option<f64>,
    pub pvp_hand_increment: f64,
    pub mode: RulesetTimerMode,
    pub pressure_plus_hand: f64,
    pub display_threshold: Option<f64>,
    pub hide_score_until_played: bool,
    pub cue: CueMode,
    pub speedup: f64,
}

pub fn timer_config_from(resolved: &ResolvedRuleset, options: Option<&LobbyOptions>, cue: CueMode) -> TimerConfig {
    let t = &resolved.timer;
    TimerConfig {
        enabled: t.enabled,
        base: t.base,
        increment: t.increment,
        forgiveness: t.forgiveness,
        pvp_base: t.pvp_base,
        pvp_hand_increment: t.pvp_hand_increment,
        mode: t.mode,
        pressure_plus_hand: t.pressure_plus_hand,
        display_threshold: resolved.flags.timer_display_threshold,
        hide_score_until_played: options.is_some_and(|o| o.hide_score_until_played),
        cue,
        speedup: 1.0,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerFlags {
    pub ready: bool,
    pub countdown: bool,
    pub anim_busy: bool,
    pub paused: bool,
    pub round_eval: bool,
    pub new_round: bool,
    pub hands_left: u32,
}

/// The flags that changed, and Lua's game state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlagsPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub countdown: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anim_busy: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_eval: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_round: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hands_left: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerScore {
    pub me: f64,
    pub them: f64,
    pub first: bool,
    pub got_info: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerModelState {
    pub cfg: TimerConfig,
    pub value: f64,
    /// The last tick (ms).
    pub now: Option<f64>,
    pub timering: bool,
    pub being_timered: bool,
    pub consumed: bool,
    pub forgiven: i64,
    pub on_pvp: bool,
    pub pvp_ended: bool,
    pub awaiting_hand_lost: bool,
    /// A press above the display threshold, not yet announced.
    pub pending_announce: bool,
    pub anim_budget: f64,
    pub cued_this_cycle: bool,
    pub suspended: bool,
    pub grace: f64,
    pub flags: TimerFlags,
    pub score: TimerScore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerOp {
    Start,
    Pause,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum TimerInput {
    Tick {
        now: f64,
    },
    Flags {
        flags: FlagsPatch,
    },
    Press,
    Remote {
        op: TimerOp,
        time: f64,
        #[serde(rename = "isPvP")]
        is_pvp: bool,
    },
    Skip,
    OppSkip,
    HandPlayed,
    /// A Score Preview calculation.
    Preview,
    PvpStart,
    PvpEnd,
    Score {
        me: f64,
        them: f64,
        first: bool,
        #[serde(default, rename = "gotInfo", skip_serializing_if = "Option::is_none")]
        got_info: Option<bool>,
    },
    /// The referee confirmed my PvP-timer hand loss.
    HandLost,
    Suspend {
        on: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum TimerEmit {
    SendTimer {
        op: TimerOp,
        time: f64,
        #[serde(rename = "isPvP")]
        is_pvp: bool,
    },
    FailTimer,
    FailPvpTimer,
    Cue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerViewMode {
    Ante,
    Pvp,
    Speedlatro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerColor {
    Normal,
    Orange,
    Important,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerView {
    pub value: f64,
    pub mode: TimerViewMode,
    pub ticking: bool,
    pub being_timered: bool,
    pub timering: bool,
    pub pressable: bool,
    pub auto: bool,
    pub color: TimerColor,
    /// `>>` or null.
    pub display: Option<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
pub struct TimerStep {
    pub state: TimerModelState,
    pub view: TimerView,
    pub emits: Vec<TimerEmit>,
}

pub fn timer_init(cfg: &TimerConfig, now: Option<f64>) -> TimerModelState {
    TimerModelState {
        value: if cfg.mode == RulesetTimerMode::Speedlatro { SPEEDLATRO_BASE } else { cfg.base },
        cfg: cfg.clone(),
        now,
        timering: false,
        being_timered: false,
        consumed: false,
        forgiven: 0,
        on_pvp: false,
        pvp_ended: false,
        awaiting_hand_lost: false,
        pending_announce: false,
        anim_budget: ANIM_BUDGET_CAP,
        cued_this_cycle: false,
        suspended: false,
        grace: 0.0,
        flags: TimerFlags::default(),
        score: TimerScore::default(),
    }
}

fn pvp_timer_active(s: &TimerModelState) -> bool {
    s.on_pvp && s.cfg.pvp_base.is_some() && s.cfg.mode != RulesetTimerMode::Speedlatro
}

fn ahead(s: &TimerModelState) -> bool {
    s.score.me > s.score.them || (s.score.me == s.score.them && s.score.first)
}

pub fn is_ticking(s: &TimerModelState) -> bool {
    let c = &s.cfg;
    let f = &s.flags;
    if !c.enabled || s.suspended || s.value <= 0.0 || f.countdown {
        return false;
    }
    if c.mode == RulesetTimerMode::Speedlatro {
        if s.consumed {
            return false;
        }
        if s.on_pvp {
            return f.hands_left > 0 && s.score.me < s.score.them && s.grace <= 0.0;
        }
        return !f.ready;
    }
    if s.on_pvp {
        return pvp_timer_active(s)
            && s.being_timered
            && f.hands_left > 0
            && !f.round_eval
            && !f.new_round
            && !s.pvp_ended;
    }
    if s.consumed {
        return false;
    }
    match c.mode {
        RulesetTimerMode::Pressure => !f.ready || s.being_timered,
        RulesetTimerMode::NoAnimation => s.being_timered && !f.ready && !f.anim_busy,
        _ => (s.timering || s.being_timered) && !(f.ready && s.being_timered && !s.timering),
    }
}

fn speed_of(s: &TimerModelState) -> f64 {
    if !s.being_timered || s.on_pvp {
        return 1.0;
    }
    match s.cfg.mode {
        RulesetTimerMode::Pressure => PRESSURE_SPEEDUP,
        RulesetTimerMode::Speedlatro => SPEEDLATRO_SPEEDUP,
        RulesetTimerMode::Default => s.cfg.speedup,
        RulesetTimerMode::NoAnimation => 1.0,
    }
}

fn uses_anim_budget(s: &TimerModelState) -> bool {
    pvp_timer_active(s) || (!s.on_pvp && s.cfg.mode == RulesetTimerMode::Pressure)
}

pub fn is_pressable(s: &TimerModelState) -> bool {
    let c = &s.cfg;
    let f = &s.flags;
    if !c.enabled || s.suspended || s.value <= 0.0 || s.being_timered || s.timering || f.countdown {
        return false;
    }
    if s.on_pvp {
        if !pvp_timer_active(s) || s.pvp_ended || f.round_eval || f.new_round || s.awaiting_hand_lost {
            return false;
        }
        if c.hide_score_until_played && !s.score.got_info {
            return false;
        }
        return ahead(s);
    }
    f.ready && !s.consumed
}

fn is_auto(s: &TimerModelState) -> bool {
    !s.on_pvp && s.cfg.mode == RulesetTimerMode::Pressure && !s.being_timered && is_ticking(s)
}

pub fn timer_view(s: &TimerModelState) -> TimerView {
    let ticking = is_ticking(s);
    let pressable = is_pressable(s);
    let auto = is_auto(s);
    let value = match s.cfg.display_threshold {
        Some(th) if !s.on_pvp && s.value > th && (!s.timering || s.pending_announce) && !s.being_timered => th,
        _ => s.value,
    };
    let speedlatro = s.cfg.mode == RulesetTimerMode::Speedlatro;
    TimerView {
        value: value.max(0.0),
        mode: if speedlatro {
            TimerViewMode::Speedlatro
        } else if pvp_timer_active(s) {
            TimerViewMode::Pvp
        } else {
            TimerViewMode::Ante
        },
        ticking,
        being_timered: s.being_timered,
        timering: s.timering,
        pressable,
        auto,
        color: if auto {
            TimerColor::Orange
        } else if ticking {
            TimerColor::Important
        } else if pressable {
            TimerColor::Orange
        } else {
            TimerColor::Normal
        },
        display: speedlatro.then_some(">>"),
    }
}

/// Whole seconds above 9.95, one decimal at or below.
pub fn format_timer(value: f64) -> String {
    let v = value.max(0.0);
    if v > DECIMAL_BELOW {
        crate::mp::referee::score::script_string((v - 1e-9).ceil())
    } else {
        crate::mp::referee::score::to_fixed(v, 1)
    }
}

fn expire(s: &mut TimerModelState, emits: &mut Vec<TimerEmit>) {
    s.value = 0.0;
    if pvp_timer_active(s) {
        if s.being_timered {
            s.being_timered = false;
            s.awaiting_hand_lost = true;
            emits.push(TimerEmit::FailPvpTimer);
        }
        return;
    }
    let timered = s.being_timered;
    s.consumed = true;
    s.timering = false;
    s.being_timered = false;
    s.pending_announce = false;
    let auto = matches!(s.cfg.mode, RulesetTimerMode::Pressure | RulesetTimerMode::Speedlatro);
    if !(auto || timered) {
        return;
    }
    if s.cfg.mode != RulesetTimerMode::Speedlatro && s.forgiven < s.cfg.forgiveness {
        s.forgiven += 1;
        return;
    }
    emits.push(TimerEmit::FailTimer);
}

fn tick(s: &mut TimerModelState, now: f64, emits: &mut Vec<TimerEmit>) {
    let prev = s.now;
    s.now = Some(now);
    let Some(prev) = prev else { return };
    let mut dt = (now - prev) / 1000.0;
    if dt.is_nan() || dt <= 0.0 {
        return;
    }
    if s.cfg.mode == RulesetTimerMode::Speedlatro && s.on_pvp && s.grace > 0.0 {
        let g = s.grace.min(dt);
        s.grace -= g;
        dt -= g;
    }
    let ticking = is_ticking(s);
    let drawing = ticking && uses_anim_budget(s) && s.flags.anim_busy && !s.flags.paused;
    if !drawing {
        s.anim_budget = ANIM_BUDGET_CAP.min(s.anim_budget + ANIM_BUDGET_REFILL_PER_S * dt);
    }
    if !ticking || dt <= 0.0 {
        return;
    }
    let mut amount = dt * speed_of(s);
    if drawing {
        let take = s.anim_budget.min(amount);
        s.anim_budget -= take;
        amount -= take;
    }
    s.value -= amount;
    if let Some(th) = s.cfg.display_threshold
        && s.pending_announce
        && s.value <= th
    {
        s.pending_announce = false;
        emits.push(TimerEmit::SendTimer { op: TimerOp::Start, time: th, is_pvp: false });
    }
    if s.value <= 1e-9 {
        expire(s, emits);
    }
}

fn cue(s: &mut TimerModelState, emits: &mut Vec<TimerEmit>) {
    if s.cfg.cue == CueMode::Off || (s.cfg.cue == CueMode::Once && s.cued_this_cycle) {
        return;
    }
    s.cued_this_cycle = true;
    emits.push(TimerEmit::Cue);
}

fn pause(s: &mut TimerModelState, emits: &mut Vec<TimerEmit>) {
    s.timering = false;
    if s.pending_announce {
        s.pending_announce = false;
        return;
    }
    emits.push(TimerEmit::SendTimer { op: TimerOp::Pause, time: s.value, is_pvp: s.on_pvp });
}

/// What both ends of a PvP blind reset.
fn reset_cycle(s: &mut TimerModelState) {
    s.pvp_ended = false;
    s.timering = false;
    s.being_timered = false;
    s.pending_announce = false;
    s.awaiting_hand_lost = false;
    s.consumed = false;
}

pub fn timer_step(state: &TimerModelState, input: &TimerInput) -> TimerStep {
    let mut s = state.clone();
    let mut emits = Vec::new();
    let auto_increment = matches!(s.cfg.mode, RulesetTimerMode::Pressure | RulesetTimerMode::NoAnimation);
    match input {
        TimerInput::Tick { now } => tick(&mut s, *now, &mut emits),
        TimerInput::Flags { flags: patch } => {
            let was_ready = s.flags.ready;
            let f = &mut s.flags;
            f.ready = patch.ready.unwrap_or(f.ready);
            f.countdown = patch.countdown.unwrap_or(f.countdown);
            f.anim_busy = patch.anim_busy.unwrap_or(f.anim_busy);
            f.paused = patch.paused.unwrap_or(f.paused);
            f.round_eval = patch.round_eval.unwrap_or(f.round_eval);
            f.new_round = patch.new_round.unwrap_or(f.new_round);
            f.hands_left = patch.hands_left.unwrap_or(f.hands_left);
            if let Some(game) = &patch.state {
                f.new_round = game == "NEW_ROUND";
            }
            // Unready pauses my own press.
            if was_ready && !s.flags.ready && s.timering && !s.on_pvp {
                pause(&mut s, &mut emits);
            }
        }
        TimerInput::Press => {
            if s.cfg.enabled {
                if s.timering {
                    pause(&mut s, &mut emits);
                } else if is_pressable(&s) {
                    s.timering = true;
                    if !s.on_pvp && s.cfg.display_threshold.is_some_and(|th| s.value > th) {
                        s.pending_announce = true;
                    } else {
                        emits.push(TimerEmit::SendTimer { op: TimerOp::Start, time: s.value, is_pvp: s.on_pvp });
                    }
                }
            }
        }
        TimerInput::Remote { op, time, is_pvp } => {
            if !s.cfg.enabled {
            } else if *is_pvp {
                if pvp_timer_active(&s) && !s.pvp_ended {
                    if *op == TimerOp::Pause {
                        s.being_timered = false;
                    } else if s.flags.hands_left > 0 {
                        s.being_timered = true;
                        cue(&mut s, &mut emits);
                    }
                }
            } else if !s.on_pvp && time.is_finite() {
                s.value = time.max(0.0);
                if *op == TimerOp::Start {
                    s.being_timered = true;
                    if s.value > 0.0 {
                        s.consumed = false;
                    }
                    cue(&mut s, &mut emits);
                } else {
                    s.being_timered = false;
                }
            }
        }
        TimerInput::Skip => {
            if s.cfg.mode == RulesetTimerMode::Default
                && !s.timering
                && !s.being_timered
                && !s.consumed
                && s.cfg.increment > 0.0
            {
                s.value += s.cfg.increment;
            }
        }
        TimerInput::OppSkip => {
            if auto_increment && !s.timering && !s.being_timered {
                s.value += s.cfg.increment;
            }
        }
        TimerInput::HandPlayed => {
            if pvp_timer_active(&s) {
                s.value += s.cfg.pvp_hand_increment;
            } else if !s.on_pvp && s.cfg.mode == RulesetTimerMode::Pressure {
                s.value += s.cfg.pressure_plus_hand;
            }
        }
        TimerInput::Preview => {
            let cost = if auto_increment { PREVIEW_COST } else { 0.0 };
            if cost > 0.0
                && s.cfg.enabled
                && !s.on_pvp
                && !s.timering
                && !s.being_timered
                && !s.consumed
                && s.value > PREVIEW_FLOOR.max(cost)
            {
                s.value -= cost;
            }
        }
        TimerInput::PvpStart => {
            s.on_pvp = true;
            reset_cycle(&mut s);
            s.score = TimerScore { first: s.score.first, ..TimerScore::default() };
            if s.cfg.mode == RulesetTimerMode::Speedlatro {
                s.value = SPEEDLATRO_PVP;
                s.grace = SPEEDLATRO_GRACE;
            } else {
                s.value = s.cfg.pvp_base.unwrap_or(s.cfg.base);
            }
        }
        TimerInput::PvpEnd => {
            s.on_pvp = false;
            reset_cycle(&mut s);
            s.cued_this_cycle = false;
            s.grace = 0.0;
            s.value = if s.cfg.mode == RulesetTimerMode::Speedlatro { SPEEDLATRO_BASE } else { s.cfg.base };
        }
        TimerInput::Score { me, them, first, got_info } => {
            let number = |v: f64| if v.is_nan() { f64::INFINITY } else { v };
            s.score =
                TimerScore { me: number(*me), them: number(*them), first: *first, got_info: got_info.unwrap_or(true) };
            if pvp_timer_active(&s) {
                if ahead(&s) {
                    s.being_timered = false;
                } else {
                    s.timering = false;
                }
            }
        }
        TimerInput::HandLost => {
            s.awaiting_hand_lost = false;
            s.timering = false;
            s.being_timered = false;
            s.value = s.value.max(0.0) + s.cfg.pvp_hand_increment;
        }
        TimerInput::Suspend { on } => s.suspended = *on,
    }
    let view = timer_view(&s);
    TimerStep { state: s, view, emits }
}
