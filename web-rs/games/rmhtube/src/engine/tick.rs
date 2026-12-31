//! What the player's tick decides (`components/rmhtube/VideoPlayer.tsx`): the leader reports, a viewer follows. No
//! page in here: it is given what the media element says and answers with what to do to it and to the room.

use serde::Serialize;

use super::sync::{self, Plan, PlanInput, Sample, Stats, extrapolate, observe, plan, refine_lead};
use super::types::{Mode, VideoState};

const PLAY_RETRY_MS: f64 = 1_000.0;
const LIVE_EDGE_SLACK_S: f64 = 12.0;
const LIVE_EDGE_TARGET_S: f64 = 6.0;
const RATE_SETTLE_MS: f64 = 2_000.0;
const LEADER_HANDOFF_GRACE_MS: f64 = 2_000.0;
const MAX_TRUSTED_TICK_GAP_MS: f64 = sync::SYNC_TICK_INTERVAL_MS * 4.0;

/// The item playing, as far as the tick cares.
#[derive(Clone, Debug, Default)]
pub struct Playing {
    pub id: String,
    pub media_type: String,
    pub live: bool,
}

/// What the element says. `duration` is -1 where the element says Infinity, and 0 where it says nothing usable.
#[derive(Clone, Copy, Debug, Default)]
pub struct Read {
    pub sample: Sample,
    pub duration: f64,
    pub buffer_ahead: Option<f64>,
}

#[derive(Clone, Copy)]
pub struct Input<'a> {
    pub item: &'a Playing,
    pub state: &'a VideoState,
    pub read: Read,
    pub leader: bool,
    /// The page (or the window the player is in) is not seen.
    pub hidden: bool,
    pub clock_synced: bool,
    /// `Date.now()`.
    pub now: f64,
    /// The shared clock.
    pub server_now: f64,
    /// Run because the room changed, not by the interval.
    pub out_of_band: bool,
}

#[derive(Debug, PartialEq)]
pub enum Do {
    Seek(f64),
    Rate(f64),
    Play,
    Pause,
    /// An event for the hub.
    Emit(&'static str, Data),
    /// The leader's own anchor, ahead of the hub's.
    Anchor(VideoState),
    /// "Only the leader can control playback."
    Told,
}

#[derive(Clone, Copy)]
struct Probe {
    duration: f64,
    at: f64,
    decided: bool,
}

pub mod c2s {
    pub const STALL: &str = "rmhtube:sync:stall";
    pub const META: &str = "rmhtube:queue:meta";
    pub const PLAY: &str = "rmhtube:sync:play";
    pub const PAUSE: &str = "rmhtube:sync:pause";
    pub const SEEK: &str = "rmhtube:sync:seek";
    pub const SPEED: &str = "rmhtube:sync:set_speed";
    pub const HOST_STATE: &str = "rmhtube:sync:host_state";
    pub const REQUEST: &str = "rmhtube:sync:request";
}

pub struct Ticker {
    pub needs_gesture: bool,
    /// The rate the element is supposed to be at, and when that last changed.
    pub applied_rate: f64,
    applied_rate_at: f64,
    rate_settle_until: f64,
    nudging: bool,
    seek_lead: f64,
    seek_at: Option<f64>,
    seek_lead_used: f64,
    leader_since: f64,
    last_sample: Option<(f64, f64)>,
    suppress_until: f64,
    pub force_resync: bool,
    last_host_report: f64,
    last_play_attempt: f64,
    stall_ticks: u32,
    reported_stall: bool,
    was_playing: bool,
    self_paused: bool,
    user_paused: bool,
    last_applied_rev: f64,
    live_item: Option<String>,
    live_force: bool,
    probe: Option<Probe>,
    reported_meta: Option<(String, Option<f64>, bool)>,
    pub stats: Stats,
}

impl Default for Ticker {
    fn default() -> Self {
        Self {
            needs_gesture: false,
            applied_rate: 1.0,
            applied_rate_at: 0.0,
            rate_settle_until: 0.0,
            nudging: false,
            seek_lead: 0.0,
            seek_at: None,
            seek_lead_used: 0.0,
            leader_since: -1.0,
            last_sample: None,
            suppress_until: 0.0,
            force_resync: false,
            last_host_report: 0.0,
            last_play_attempt: 0.0,
            stall_ticks: 0,
            reported_stall: false,
            was_playing: false,
            self_paused: false,
            user_paused: false,
            last_applied_rev: -1.0,
            live_item: None,
            live_force: false,
            probe: None,
            reported_meta: None,
            stats: Stats { rate: 1.0, ..Stats::default() },
        }
    }
}

/// What an event carries.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum Data {
    Nothing {},
    Stall {
        stalled: bool,
    },
    At {
        #[serde(skip_serializing_if = "Option::is_none")]
        time: Option<f64>,
    },
    Meta {
        item_id: String,
        duration: Option<f64>,
        live: bool,
    },
    Speed {
        speed: f64,
    },
    Report {
        playing: bool,
        current_time: f64,
        playback_rate: f64,
        timestamp: f64,
        stalled: bool,
        live: bool,
    },
}

fn stall(stalled: bool) -> Do {
    Do::Emit(c2s::STALL, Data::Stall { stalled })
}

impl Ticker {
    /// Leadership changes hands.
    pub fn leadership(&mut self, leader: bool, now: f64) {
        if leader {
            self.leader_since = now;
            self.last_applied_rev = -1.0;
            self.last_host_report = now;
        } else {
            self.leader_since = -1.0;
            self.force_resync = true;
        }
    }

    /// Another item: everything that was about the last one goes.
    pub fn item(&mut self, out: &mut Vec<Do>) {
        self.needs_gesture = false;
        self.last_sample = None;
        self.probe = None;
        self.reported_meta = None;
        self.stall_ticks = 0;
        self.was_playing = false;
        self.user_paused = false;
        self.self_paused = false;
        self.force_resync = true;
        self.last_host_report = 0.0;
        self.last_applied_rev = -1.0;
        self.nudging = false;
        self.seek_at = None;
        self.stats.seeks = 0;
        self.release(out);
    }

    /// The player goes: the room is not left waiting for this viewer.
    pub fn release(&mut self, out: &mut Vec<Do>) {
        if self.reported_stall {
            self.reported_stall = false;
            out.push(stall(false));
        }
    }

    /// The room's rate moved.
    pub fn room_rate(&mut self, rate: f64, now: f64) {
        self.set_rate(rate, now);
    }

    fn set_rate(&mut self, rate: f64, now: f64) {
        if self.applied_rate != rate {
            self.applied_rate = rate;
            self.applied_rate_at = now;
        }
    }

    /// "Resync" from the status chip: a viewer snaps to the room, a leader re-reports.
    pub fn resync(&mut self, leader: bool, live: bool, out: &mut Vec<Do>) {
        if live {
            self.live_item = None;
            self.live_force = true;
        }
        if leader {
            self.last_host_report = 0.0;
            return;
        }
        self.user_paused = false;
        out.push(Do::Emit(c2s::REQUEST, Data::Nothing {}));
        self.force_resync = true;
    }

    /// The tap on "Paused — tap to resync".
    pub fn tapped(&mut self, out: &mut Vec<Do>) {
        self.needs_gesture = false;
        self.user_paused = false;
        out.push(Do::Emit(c2s::REQUEST, Data::Nothing {}));
        self.force_resync = true;
        out.push(Do::Play);
    }

    /// The browser refused to play.
    pub fn refused(&mut self) {
        self.needs_gesture = true;
    }

    /// The tab is seen again (after the clock is measured anew).
    pub fn seen(&mut self, leader: bool, out: &mut Vec<Do>) {
        self.last_sample = None;
        if leader {
            self.last_host_report = 0.0;
        } else {
            out.push(Do::Emit(c2s::REQUEST, Data::Nothing {}));
            self.force_resync = true;
        }
    }

    pub fn tick(&mut self, i: &Input) -> Vec<Do> {
        let mut out = Vec::new();
        let sample = i.read.sample;
        let previous = if i.out_of_band { None } else { self.last_sample };
        if !i.out_of_band {
            self.last_sample = Some((sample.position, i.now));
        }
        let suppressed = i.now < self.suppress_until;
        let gap = previous.map_or(0.0, |(_, at)| i.now - at);
        let observation = previous.filter(|_| gap <= MAX_TRUSTED_TICK_GAP_MS).map(|(position, _)| {
            observe(position, sample.position, gap, sample.rate, !sample.paused, sync::POSITION_JUMP_TOLERANCE_S)
        });
        let live = self.detect_live(i.read.duration, i.now, i.item.live);
        // Start a live item at the live edge.
        if (i.state.mode == Mode::Live || (i.leader && live))
            && sample.ready
            && !i.item.id.is_empty()
            && (self.live_force || self.live_item.as_deref() != Some(&i.item.id))
            && let Some(end) = sample.seekable_end
        {
            if self.live_force || end - sample.position > LIVE_EDGE_SLACK_S {
                self.suppress_until = i.now + sync::SEEK_COOLDOWN_MS;
                self.last_sample = None;
                out.push(Do::Seek((end - LIVE_EDGE_TARGET_S).max(sample.seekable_start.unwrap_or(0.0))));
            }
            self.live_item = Some(i.item.id.clone());
            self.live_force = false;
        }
        if i.leader {
            self.leader(i, observation, suppressed, live, &mut out);
        } else {
            self.viewer(i, observation, suppressed, &mut out);
        }
        self.was_playing = !sample.paused;
        out
    }

    fn detect_live(&mut self, duration: f64, now: f64, hint: bool) -> bool {
        if duration < 0.0 {
            return true;
        }
        if !duration.is_finite() || duration <= 0.0 {
            return self.probe.map_or(hint, |p| p.decided);
        }
        let Some(previous) = self.probe else {
            self.probe = Some(Probe { duration, at: now, decided: hint });
            return hint;
        };
        let elapsed = (now - previous.at) / 1000.0;
        if elapsed < 2.0 {
            return previous.decided;
        }
        let decided = (duration - previous.duration) / elapsed > 0.5;
        self.probe = Some(Probe { duration, at: now, decided });
        decided
    }

    fn leader(
        &mut self,
        i: &Input,
        observation: Option<sync::Observation>,
        suppressed: bool,
        live: bool,
        out: &mut Vec<Do>,
    ) {
        let sample = i.read.sample;
        let state = i.state;
        self.stats.role = Some("leader");
        self.stats.drift_s = None;
        self.stats.local_pause = false;
        self.stats.rate = sample.rate;
        self.stats.buffering = sample.buffering;
        self.stats.updated_at = i.now;
        if !i.item.id.is_empty() && sample.ready {
            let duration =
                Some(i.read.duration).filter(|d| !live && d.is_finite() && *d > 0.0).map(|d| (d + 0.5).floor());
            let report = (i.item.id.clone(), duration, live);
            if self.reported_meta.as_ref() != Some(&report) {
                self.reported_meta = Some(report);
                out.push(Do::Emit(c2s::META, Data::Meta { item_id: i.item.id.clone(), duration, live }));
            }
        }
        let playing = !sample.paused && !sample.ended;
        let stalled = observation.is_some_and(|o| o.stalled);
        let room_changed = sample.ready && state.rev != self.last_applied_rev;
        if sample.ready {
            self.last_applied_rev = state.rev;
        }
        if room_changed {
            if (sample.rate - state.playback_rate).abs() > 0.01 {
                self.rate_settle_until = i.now + RATE_SETTLE_MS;
                out.push(Do::Rate(state.playback_rate));
            }
            if playing != state.playing {
                out.push(if state.playing { Do::Play } else { Do::Pause });
                return;
            }
            if !live {
                let target = extrapolate(state, i.server_now);
                if (target - sample.position).abs() > sync::HARD_TOLERANCE_S {
                    self.suppress_until = i.now + sync::SEEK_COOLDOWN_MS;
                    self.last_sample = None;
                    out.push(Do::Seek(target.max(0.0)));
                    return;
                }
            }
        }
        if i.out_of_band {
            return;
        }
        if i.now - self.leader_since < LEADER_HANDOFF_GRACE_MS || self.needs_gesture {
            if self.needs_gesture && playing && state.playing {
                self.needs_gesture = false;
            }
            return;
        }
        if sample.ready && playing != state.playing && !suppressed {
            let time = (!live).then_some(sample.position);
            out.push(Do::Emit(if playing { c2s::PLAY } else { c2s::PAUSE }, Data::At { time }));
            self.last_applied_rev = state.rev + 1.0;
            out.push(Do::Anchor(VideoState {
                playing,
                current_time: sample.position,
                updated_at: i.server_now,
                stalled,
                rev: state.rev + 1.0,
                ..state.clone()
            }));
        } else if !live && observation.is_some_and(|o| o.jumped && !o.stalled) && !suppressed {
            out.push(Do::Emit(c2s::SEEK, Data::At { time: Some(sample.position) }));
            self.suppress_until = i.now + sync::SEEK_COOLDOWN_MS;
        }
        if sample.ready
            && !suppressed
            && i.now >= self.rate_settle_until
            && (sample.rate - state.playback_rate).abs() > 0.01
        {
            out.push(Do::Emit(c2s::SPEED, Data::Speed { speed: sample.rate }));
        }
        if i.now - self.last_host_report >= sync::HOST_STATE_INTERVAL_MS {
            self.last_host_report = i.now;
            out.push(Do::Emit(
                c2s::HOST_STATE,
                Data::Report {
                    playing,
                    current_time: sample.position,
                    playback_rate: sample.rate,
                    timestamp: i.server_now,
                    stalled,
                    live,
                },
            ));
        }
    }

    fn viewer(&mut self, i: &Input, observation: Option<sync::Observation>, suppressed: bool, out: &mut Vec<Do>) {
        let sample = i.read.sample;
        let state = i.state;
        if state.playing && sample.paused && self.was_playing && !self.self_paused {
            self.user_paused = true;
            self.needs_gesture = true;
        }
        if !state.playing {
            self.self_paused = false;
            self.user_paused = false;
        }
        if state.playing && sample.paused && !sample.ended {
            if !self.user_paused && i.now - self.last_play_attempt >= PLAY_RETRY_MS {
                self.last_play_attempt = i.now;
                self.self_paused = false;
                out.push(Do::Play);
            }
        } else if !state.playing && !sample.paused {
            if !self.was_playing {
                out.push(Do::Told);
            }
            self.self_paused = true;
            out.push(Do::Pause);
        } else if state.playing && !sample.paused {
            self.user_paused = false;
            self.needs_gesture = false;
        }
        if state.mode == Mode::Vod && observation.is_some_and(|o| o.jumped && !o.stalled) && !suppressed {
            out.push(Do::Told);
            self.force_resync = true;
        }
        if !i.out_of_band {
            self.stall_report(i, observation, out);
        }
        if let (Some(_), true, Some(o)) = (self.seek_at, state.playing, observation)
            && !sample.buffering
            && o.delta > o.expected * 0.5
        {
            let landed = sample.position - extrapolate(state, i.server_now);
            self.seek_lead = refine_lead(self.seek_lead, self.seek_lead_used, landed, state.playback_rate);
            self.seek_at = None;
        }
        let media = if i.item.media_type.is_empty() { "direct" } else { i.item.media_type.as_str() };
        let plan = plan(&PlanInput {
            state: state.clone(),
            server_now: i.server_now,
            sample,
            can_correct: !suppressed && !i.hidden && i.clock_synced && !self.user_paused,
            can_nudge: matches!(media, "direct" | "vimeo"),
            force: self.force_resync,
            nudging: self.nudging,
            seek_lead_s: self.seek_lead,
        });
        self.stats.role = Some("viewer");
        self.stats.drift_s = (state.mode == Mode::Vod && sample.ready && i.clock_synced)
            .then(|| sample.position - extrapolate(state, i.server_now));
        self.stats.local_pause = self.user_paused;
        self.stats.rate = sample.rate;
        self.stats.seek_lead_s = self.seek_lead;
        self.stats.buffering = sample.buffering;
        self.stats.updated_at = i.now;
        match plan {
            Plan::Seek { to, lead, .. } => {
                self.stats.seeks += 1;
                self.seek_lead_used = lead;
                self.force_resync = false;
                self.nudging = true;
                self.seek_at = Some(i.now);
                self.suppress_until = i.now + sync::SEEK_COOLDOWN_MS;
                self.last_sample = None;
                out.push(Do::Seek(to.max(0.0)));
            }
            Plan::Settled { rate, .. } => {
                self.force_resync = false;
                self.nudging = false;
                if self.applied_rate != rate {
                    self.set_rate(rate, i.now);
                    out.push(Do::Rate(rate));
                }
            }
            Plan::Rate { rate, .. } => {
                self.nudging = true;
                if self.applied_rate != rate {
                    self.set_rate(rate, i.now);
                    out.push(Do::Rate(rate));
                }
            }
            Plan::Hold { .. } => {}
        }
        if state.mode == Mode::Vod
            && sample.ready
            && !suppressed
            && matches!(media, "direct" | "youtube" | "vimeo")
            && i.now - self.applied_rate_at > RATE_SETTLE_MS
            && (sample.rate - self.applied_rate).abs() > 0.01
        {
            out.push(Do::Told);
            out.push(Do::Rate(self.applied_rate));
        }
    }

    fn stall_report(&mut self, i: &Input, observation: Option<sync::Observation>, out: &mut Vec<Do>) {
        if i.hidden {
            self.release(out);
            self.stall_ticks = 0;
            return;
        }
        let sample = i.read.sample;
        let stalled = observation.is_some_and(|o| o.stalled);
        if self.reported_stall {
            let recovered =
                i.read.buffer_ahead.map_or(!sample.buffering && !stalled, |ahead| ahead >= sync::MIN_BUFFER_AHEAD_S);
            if recovered {
                self.stall_ticks = 0;
                self.release(out);
            }
            return;
        }
        self.stall_ticks = if sample.buffering || stalled { self.stall_ticks + 1 } else { 0 };
        if self.stall_ticks >= sync::STALL_REPORT_TICKS {
            self.reported_stall = true;
            out.push(stall(true));
        }
    }
}
