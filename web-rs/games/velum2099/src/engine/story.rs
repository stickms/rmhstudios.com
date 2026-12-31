//! The campaign's missions (`story/StoryManager.ts`): objectives, their markers, who speaks when, and what a finished
//! mission gives.

use serde::{Deserialize, Serialize};

use super::mission::{Mission, Said};
use super::save::{Save, Val};
use super::tables::{self, Kind, Objective};
use super::vehicle::{Bump, Vehicle};
use super::world::{Hit, World, find_road_target};
use super::{At, Dice, Event, STORY, ToastKind, hypot, mission_by};

pub const ARRIVE: f64 = 9.0;
const GATE_PASS: f64 = 8.0;
const HOLD_RADIUS: f64 = 13.0;
const CAPTURE_RADIUS: f64 = 15.0;

pub fn color_for(target: Option<&str>) -> u32 {
    match target {
        Some("dropoff") => 0xff2bd0,
        Some("safehouse") => 0xb98cff,
        Some("dataNode") => 0x39ff14,
        Some("rival") => 0xff8a3c,
        Some("police") => 0xff3b5c,
        Some("cityCore") => 0x9ff7ff,
        _ => 0x00ffd5,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    #[default]
    Idle,
    Running,
    AwaitChoice,
    Done,
    Failed,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Beacon {
    pub pos: At,
    pub done: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Zone {
    pub pos: At,
    pub radius: f64,
    pub life: f64,
    pub hit: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Current {
    pub index: usize,
    pub need: i32,
    pub got: i32,
    pub hold_sec: f64,
    pub held: f64,
    pub timer: Option<f64>,
    pub timer_max: Option<f64>,
    timer_low_fired: bool,
    /// Beacons, gates and checkpoints, as the kind has them.
    pub beacons: Vec<Beacon>,
    pub zones: Vec<Zone>,
    pub target: Option<At>,
    pub race_idx: usize,
    pub ghost: Option<[f64; 3]>,
    zone_spawn_t: f64,
    ghost_t: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Summary {
    pub credits: i64,
    pub evidence: usize,
    pub vela: i32,
    pub alert: i32,
    pub last: bool,
}

/// The panel that waits for the reader.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Modal {
    /// The objective at the current index asks.
    Choice,
    /// The endings on offer.
    Endings(Vec<String>),
    /// The ending that was chosen, told.
    Ending(String),
    Complete(Summary),
    Fail,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Story {
    pub mission: String,
    pub state: State,
    pub current: Option<Current>,
    pub obj_index: usize,
    pub clock: f64,
    /// When each waiting line is said, and which it is.
    queue: Vec<(f64, usize)>,
    fired: Vec<usize>,
    pub cargo_integrity: i32,
    pub carrying: bool,
    cargo_cd: f64,
    first_clear: bool,
    credits_this_run: i64,
    escaped: bool,
    busted: bool,
    kills: i32,
    pub capture_pressed: bool,
    pub beacon_t: f64,
    pub modal: Option<Modal>,
    /// Back to the story menu.
    pub exit: bool,
}

/// What a step of the story may touch.
pub struct With<'a, 'd> {
    pub car: &'a Vehicle,
    pub world: &'a World,
    pub mission: &'a mut Mission,
    pub save: &'a mut Save,
    pub dice: Dice<'d>,
    pub out: &'a mut Vec<Event>,
}

impl Story {
    pub fn data(&self) -> Option<&'static tables::Mission> {
        mission_by(&self.mission)
    }

    fn objective(&self) -> Option<&'static Objective> {
        self.data()?.objectives.0.get(self.current.as_ref()?.index)
    }

    /// `startMission`, which `_retry` calls again.
    pub fn start(&mut self, id: &str, w: &mut With) {
        let Some(m) = mission_by(id) else {
            self.exit = true;
            return;
        };
        self.modal = None;
        self.mission = id.to_owned();
        self.first_clear = !w.save.is_completed(id);
        self.credits_this_run = 0;
        self.obj_index = 0;
        self.current = None;
        self.cargo_integrity = 100;
        self.carrying = false;
        self.clock = 0.0;
        self.queue.clear();
        self.fired.clear();
        self.escaped = false;
        self.busted = false;
        self.kills = 0;

        w.mission.story_mode = true;
        w.mission.clear_pursuit();
        w.mission.target = None;
        w.mission.said.clear();
        w.save.set_current(id, m.act);
        self.fire("missionStart", None);
        self.state = State::Running;
        self.begin(0, w);
    }

    /// Takes what the police did since the last look (`_onMissionEvent`).
    pub fn hear(&mut self, mission: &mut Mission) {
        for said in std::mem::take(&mut mission.said) {
            match said {
                Said::Escaped => {
                    self.escaped = true;
                    self.fire("policeEscaped", None);
                }
                Said::Busted => {
                    self.busted = true;
                    self.fire("playerBusted", None);
                }
                Said::CopDestroyed => self.kills += 1,
                Said::HeatRaised => self.fire("wantedRaised", None),
            }
        }
    }

    pub fn update(&mut self, dt: f64, w: &mut With) {
        self.clock += dt;
        self.drain(w.out);
        self.beacon_t += dt;
        if self.state != State::Running {
            return;
        }
        match self.step(dt, w) {
            Some(true) => {
                let id = self.objective().map(|o| &*o.id);
                self.fire("objectiveComplete", id);
                self.clear_markers();
                w.mission.target = None;
                let next = self.obj_index + 1;
                self.begin(next, w);
            }
            Some(false) => self.fail(w),
            None => {}
        }
        self.capture_pressed = false;
    }

    pub fn report_collisions(&mut self, bumps: &[Bump]) {
        if !self.carrying || self.cargo_cd > 0.0 {
            return;
        }
        if bumps.iter().any(|b| matches!(b.kind, Hit::Traffic | Hit::Police)) {
            self.cargo_integrity = (self.cargo_integrity - 9).max(0);
            self.cargo_cd = 0.8;
        }
    }

    fn begin(&mut self, i: usize, w: &mut With) {
        let Some(m) = self.data() else { return };
        let Some(o) = m.objectives.0.get(i) else {
            self.complete(w);
            return;
        };
        self.obj_index = i;
        self.escaped = false;
        self.busted = false;
        self.setup(i, o, w);
        self.fire("objectiveStart", Some(&o.id));
    }

    fn setup(&mut self, index: usize, o: &'static Objective, w: &mut With) {
        const WANTED: &str = "通缉升级 · WANTED UP";
        let mut c = Current {
            index,
            need: o.required_count.filter(|&n| n != 0).unwrap_or(1),
            got: 0,
            hold_sec: o.hold_sec.filter(|&s| s != 0.0).unwrap_or(6.0),
            held: 0.0,
            timer: None,
            timer_max: None,
            timer_low_fired: false,
            beacons: Vec::new(),
            zones: Vec::new(),
            target: None,
            race_idx: 0,
            ghost: None,
            zone_spawn_t: 0.0,
            ghost_t: 0.0,
        };
        let color = color_for(o.target.as_deref());
        let limit = |fallback: f64| o.time_limit_sec.filter(|&s| s != 0.0).unwrap_or(fallback);
        let wanted = o.wanted_level.filter(|&n| n != 0);
        match o.kind {
            Kind::Choice | Kind::Ending => {
                self.state = State::AwaitChoice;
                w.mission.target = None;
                self.current = Some(c);
                self.modal = Some(match o.kind {
                    Kind::Ending => Modal::Endings(endings_on_offer(w.save)),
                    _ => Modal::Choice,
                });
                return;
            }
            Kind::EscapePolice => {
                w.mission.command_wanted(wanted.unwrap_or(3), Some(WANTED), w.out);
                self.hear(w.mission);
                w.mission.target = None;
            }
            Kind::SurviveTimer => {
                if let Some(level) = wanted {
                    w.mission.command_wanted(level, Some(WANTED), w.out);
                    self.hear(w.mission);
                }
                c.timer = Some(limit(60.0));
                c.timer_max = c.timer;
                w.mission.target = None;
            }
            Kind::DestroyTargets => {
                self.kills = 0;
                w.mission.command_wanted(wanted.unwrap_or(2), Some(WANTED), w.out);
                self.hear(w.mission);
                w.mission.target = None;
            }
            Kind::PickupCargo | Kind::DriveToPoint | Kind::DeliverCargo => {
                let t = place(o, w);
                c.target = Some(t);
                c.beacons = vec![Beacon { pos: t, done: false }];
                if o.kind == Kind::DeliverCargo {
                    c.timer = Some(limit(hypot(t.x - w.car.pos[0], t.z - w.car.pos[2]) / 16.0 + 24.0));
                    c.timer_max = c.timer;
                }
                aim(w.mission, t, color);
            }
            Kind::HoldSignal | Kind::CollectFragments | Kind::ScanArea => {
                for _ in 0..c.need {
                    let t = place(o, w);
                    c.beacons.push(Beacon { pos: t, done: false });
                }
                if let Some(i) = nearest(&c, w.car) {
                    aim(w.mission, c.beacons[i].pos, color);
                }
            }
            Kind::AnomalyGates => {
                let gate = gate_ahead(w);
                c.beacons = vec![gate];
                aim(w.mission, gate.pos, color);
            }
            Kind::RaceRival => {
                let mut from = At { x: w.car.pos[0], z: w.car.pos[2] };
                let least = o.distance_min.filter(|&d| d != 0.0).unwrap_or(60.0);
                let most = o.distance_max.filter(|&d| d != 0.0).unwrap_or(150.0);
                for _ in 0..c.need {
                    let t = match find_road_target(from.x, from.z, least, most, &mut *w.dice) {
                        Some(t) => t,
                        None => place(o, w),
                    };
                    c.beacons.push(Beacon { pos: t, done: false });
                    from = t;
                }
                c.timer = Some(limit(80.0));
                c.timer_max = c.timer;
                c.ghost = Some(w.car.pos);
                if let Some(first) = c.beacons.first() {
                    aim(w.mission, first.pos, color);
                }
            }
            Kind::AvoidPrediction => {
                c.timer = Some(limit(40.0));
                c.timer_max = c.timer;
                w.mission.target = None;
            }
        }
        self.current = Some(c);
    }

    /// `Some(true)` done, `Some(false)` failed.
    fn step(&mut self, dt: f64, w: &mut With) -> Option<bool> {
        let o = self.objective()?;
        if self.cargo_cd > 0.0 {
            self.cargo_cd -= dt;
        }
        let mut low = false;
        if let Some(c) = &mut self.current
            && let Some(timer) = &mut c.timer
        {
            *timer -= dt;
            if !c.timer_low_fired && *timer <= 8.0 && *timer > 0.0 {
                c.timer_low_fired = true;
                low = true;
            }
        }
        if low {
            self.fire("timerLow", Some(&o.id));
        }
        let (busted, escaped, kills) = (self.busted, self.escaped, self.kills);
        let color = color_for(o.target.as_deref());
        let c = self.current.as_mut()?;
        let out_of_time = c.timer.is_some_and(|t| t <= 0.0);
        match o.kind {
            Kind::EscapePolice => {
                if busted && o.fail_on_bust {
                    return Some(false);
                }
                escaped.then_some(true)
            }
            Kind::SurviveTimer => {
                if busted && o.fail_on_bust {
                    return Some(false);
                }
                out_of_time.then(|| {
                    w.mission.clear_pursuit();
                    true
                })
            }
            Kind::DestroyTargets => (kills >= c.need).then(|| {
                w.mission.clear_pursuit();
                true
            }),
            Kind::PickupCargo | Kind::DriveToPoint | Kind::DeliverCargo => {
                if out_of_time && o.fail_on_timeout {
                    return Some(false);
                }
                if !within(w.car, c.target, ARRIVE) {
                    return None;
                }
                if o.kind == Kind::PickupCargo {
                    self.carrying = true;
                    self.cargo_integrity = 100;
                }
                if o.kind == Kind::DeliverCargo {
                    self.carrying = false;
                }
                Some(true)
            }
            Kind::CollectFragments | Kind::HoldSignal | Kind::ScanArea => {
                let Some(i) = nearest(c, w.car) else { return Some(true) };
                let pos = c.beacons[i].pos;
                aim(w.mission, pos, color);
                let radius = match o.kind {
                    Kind::ScanArea => CAPTURE_RADIUS,
                    Kind::HoldSignal => HOLD_RADIUS,
                    _ => ARRIVE,
                };
                let near = within(w.car, Some(pos), radius);
                match o.kind {
                    Kind::CollectFragments => {
                        if near {
                            consume(c, i, color, w);
                        }
                    }
                    Kind::HoldSignal => {
                        if near {
                            c.held += dt;
                            if c.held >= c.hold_sec {
                                c.held = 0.0;
                                consume(c, i, color, w);
                                super::mission::toast(w.out, "信号稳定 · SIGNAL LOCKED", ToastKind::Good);
                            }
                        } else if c.held > 0.0 {
                            c.held = (c.held - dt * 0.5).max(0.0);
                        }
                    }
                    _ => {
                        if near {
                            c.held += dt;
                            if self.capture_pressed || c.held >= 1.6 {
                                c.held = 0.0;
                                consume(c, i, color, w);
                                let said = format!("证据帧已捕获 · EVIDENCE FRAME {}/{}", c.got, c.need);
                                super::mission::toast(w.out, said, ToastKind::Good);
                            }
                        } else {
                            c.held = 0.0;
                        }
                    }
                }
                self.capture_pressed = false;
                (c.got >= c.need).then_some(true)
            }
            Kind::AnomalyGates => {
                if c.beacons.first().is_some_and(|g| within(w.car, Some(g.pos), GATE_PASS)) {
                    c.got += 1;
                    c.beacons.clear();
                    if c.got >= c.need {
                        w.mission.target = None;
                        return Some(true);
                    }
                    let gate = gate_ahead(w);
                    c.beacons = vec![gate];
                    aim(w.mission, gate.pos, color);
                }
                None
            }
            Kind::RaceRival => {
                move_ghost(c, dt, w);
                if let Some(cp) = c.beacons.get_mut(c.race_idx) {
                    aim(w.mission, cp.pos, color);
                    if within(w.car, Some(cp.pos), ARRIVE + 2.0) {
                        cp.done = true;
                        c.race_idx += 1;
                    }
                }
                if c.race_idx as i32 >= c.need {
                    super::mission::toast(w.out, "胜出 · RACE WON", ToastKind::Good);
                    return Some(true);
                }
                if out_of_time {
                    super::mission::toast(w.out, "时间到 — 但你活下来了 · TIME UP", ToastKind::Info);
                    return Some(true);
                }
                None
            }
            Kind::AvoidPrediction => {
                zones(c, dt, w);
                out_of_time.then_some(true)
            }
            Kind::Choice | Kind::Ending => within(w.car, c.target, ARRIVE).then_some(true),
        }
    }

    pub fn label(&self) -> String {
        let (Some(c), Some(o)) = (&self.current, self.objective()) else {
            return if self.state == State::Done { "完成 · COMPLETE" } else { "..." }.to_owned();
        };
        let count = match o.kind {
            Kind::CollectFragments | Kind::ScanArea | Kind::AnomalyGates => Some(c.got),
            Kind::HoldSignal if c.need > 1 => Some(c.got),
            Kind::DestroyTargets => Some(self.kills),
            Kind::RaceRival => Some(c.race_idx as i32),
            _ => None,
        };
        match count {
            Some(got) => format!("{}  ({got}/{})", o.label, c.need),
            None => o.label.to_string(),
        }
    }

    /// A choice or an ending, picked in the panel.
    pub fn choose(&mut self, id: &str, w: &mut With) {
        match &self.modal {
            Some(Modal::Choice) if self.state == State::AwaitChoice => {
                let Some(o) = self.objective() else { return };
                self.modal = None;
                if let Some(choice) = o.choices.into_iter().find(|c| &*c.id == id) {
                    self.apply(&choice.result, w);
                }
                self.state = State::Running;
                self.clear_markers();
                w.mission.target = None;
                self.fire("objectiveComplete", Some(&o.id));
                let next = self.obj_index + 1;
                self.begin(next, w);
            }
            Some(Modal::Endings(on_offer)) => {
                let chosen = on_offer.iter().find(|e| *e == id).or(on_offer.first()).cloned();
                if let Some(ending) = chosen.and_then(|id| STORY.endings.into_iter().find(|e| *e.id == *id)) {
                    self.resolve(ending, w);
                }
            }
            _ => {}
        }
    }

    fn apply(&mut self, r: &'static tables::Outcome, w: &mut With) {
        if self.first_clear {
            if let Some(key) = r.key {
                let value = r.value.map_or(Val::Flag(false), |v| Val::of(&v));
                w.save.data.choices.insert(key.to_string(), value);
            }
            if let Some(credits) = r.credits.filter(|&n| n != 0) {
                w.mission.credits = (w.mission.credits + credits).max(0);
                w.save.add_credits(credits.max(0));
                if credits > 0 {
                    self.credits_this_run += credits;
                }
            }
            if let Some(d) = r.vela_integrity_delta {
                w.save.adjust_vela(d);
            }
            if let Some(d) = r.neurodrive_alert_delta {
                w.save.adjust_alert(d);
            }
            if let Some(reps) = &r.faction_rep_delta {
                w.save.adjust_reps(reps);
            }
            for e in r.evidence {
                w.save.add_evidence(e);
            }
            w.save.dirty = true;
        }
        if let Some(said) = r.toast {
            let kind = match r.toast_kind.as_deref() {
                Some("good") => ToastKind::Good,
                Some("bad") => ToastKind::Bad,
                _ => ToastKind::Info,
            };
            super::mission::toast(w.out, &*said, kind);
        }
    }

    fn resolve(&mut self, ending: &'static tables::Ending, w: &mut With) {
        if matches!(self.state, State::Done | State::Failed) {
            return;
        }
        if &*ending.id == "C_sell" {
            w.save.data.choices.insert("finalSell".to_owned(), Val::Flag(true));
        }
        w.save.unlock_ending(&ending.id);
        if let Some(p) = ending.palette {
            w.save.unlock_palette(&p);
        }
        if let Some(s) = ending.skin {
            w.save.unlock_skin(&s);
        }
        w.save.dirty = true;
        w.mission.clear_pursuit();
        self.state = State::Done;
        self.modal = Some(Modal::Ending(ending.id.to_string()));
    }

    fn complete(&mut self, w: &mut With) {
        if matches!(self.state, State::Done | State::Failed) {
            return;
        }
        let Some(m) = self.data() else { return };
        self.state = State::Done;
        w.mission.clear_pursuit();
        w.mission.target = None;
        let r = &m.rewards;
        // `this.data.unlocks || r.unlocks`: a list is always there.
        let next: Vec<&str> = m.unlocks.into_iter().map(|t| &**t).collect();
        if self.first_clear {
            if let Some(credits) = r.credits.filter(|&n| n != 0) {
                w.mission.credits = (w.mission.credits + credits).max(0);
                w.save.add_credits(credits);
                if credits > 0 {
                    self.credits_this_run += credits;
                }
            }
            for e in r.evidence {
                w.save.add_evidence(e);
            }
            if let Some(d) = r.vela_integrity_delta {
                w.save.adjust_vela(d);
            }
            if let Some(d) = r.neurodrive_alert_delta {
                w.save.adjust_alert(d);
            }
            if let Some(reps) = &r.faction_rep_delta {
                w.save.adjust_reps(reps);
            }
            if let Some(p) = r.palette {
                w.save.unlock_palette(&p);
            }
            if let Some(s) = r.skin {
                w.save.unlock_skin(&s);
            }
            w.save.complete_mission(&self.mission, &next);
        }
        self.fire("missionComplete", None);
        self.modal = Some(Modal::Complete(Summary {
            credits: self.credits_this_run,
            evidence: w.save.data.evidence_fragments.len(),
            vela: w.save.data.vela_integrity,
            alert: w.save.data.neurodrive_alert,
            last: next.is_empty(),
        }));
    }

    fn fail(&mut self, w: &mut With) {
        if matches!(self.state, State::Done | State::Failed) {
            return;
        }
        let Some(m) = self.data() else { return };
        self.state = State::Failed;
        w.mission.clear_pursuit();
        w.mission.target = None;
        if m.failure.penalty_credits != 0 {
            w.mission.credits = (w.mission.credits - m.failure.penalty_credits).max(0);
        }
        self.fire("playerBusted", None);
        self.fire("missionFail", None);
        self.modal = Some(Modal::Fail);
    }

    /// The button of an ending, a finished or a failed mission. `again` is Retry.
    pub fn proceed(&mut self, again: bool, w: &mut With) {
        match self.modal.take() {
            Some(Modal::Ending(_)) => {
                w.save.complete_mission(&self.mission, &[]);
                self.exit = true;
            }
            Some(Modal::Complete(_)) => self.exit = true,
            Some(Modal::Fail) if again => {
                let id = self.mission.clone();
                self.start(&id, w);
            }
            Some(Modal::Fail) => self.exit = true,
            other => self.modal = other,
        }
    }

    fn fire(&mut self, trigger: &str, objective: Option<&str>) {
        let Some(m) = self.data() else { return };
        let by_objective = matches!(trigger, "objectiveStart" | "objectiveComplete");
        for (i, line) in m.dialogue.into_iter().enumerate() {
            if self.fired.contains(&i) || &*line.trigger != trigger {
                continue;
            }
            let theirs = line.objective_id.as_deref();
            if if by_objective { theirs != objective } else { theirs.is_some_and(|t| !t.is_empty()) } {
                continue;
            }
            self.fired.push(i);
            self.queue.push((self.clock + line.delay_ms / 1000.0, i));
        }
    }

    fn drain(&mut self, out: &mut Vec<Event>) {
        let Some(m) = self.data() else { return };
        for i in (0..self.queue.len()).rev() {
            if self.queue[i].0 <= self.clock {
                let (_, line) = self.queue.remove(i);
                if let Some(line) = m.dialogue.0.get(line) {
                    out.push(Event::Dialogue(line.speaker.to_string(), line.text.to_string(), line.glitch));
                }
            }
        }
    }

    fn clear_markers(&mut self) {
        if let Some(c) = &mut self.current {
            c.ghost = None;
            c.beacons.clear();
            c.zones.clear();
        }
    }
}

/// `ENDINGS[n].available`, and the last when none is.
pub fn endings_on_offer(save: &Save) -> Vec<String> {
    let d = &save.data;
    let evidence = d.evidence_fragments.len();
    let open = |id: &str| match id {
        "A_restore" => d.vela_integrity >= 60 && evidence >= 6 && !save.flag("finalSell"),
        "D_free" => {
            d.vela_integrity >= 80 && evidence >= 9 && d.faction_rep.static_saints >= 30 && save.flag("forgaveVela")
        }
        "C_sell" => d.faction_rep.morrow_syn >= 30 || save.flag("finalSell"),
        "E_perfect" => d.vela_integrity <= 15 && d.neurodrive_alert >= 80,
        _ => true,
    };
    STORY.endings.into_iter().filter(|e| open(&e.id)).map(|e| e.id.to_string()).collect()
}

fn aim(mission: &mut Mission, at: At, color: u32) {
    mission.target = Some(at);
    mission.target_color = color;
}

fn within(car: &Vehicle, at: Option<At>, radius: f64) -> bool {
    at.is_some_and(|t| {
        let (dx, dz) = (car.pos[0] - t.x, car.pos[2] - t.z);
        dx * dx + dz * dz <= radius * radius
    })
}

fn place(o: &Objective, w: &mut With) -> At {
    let lo = o.distance_min.filter(|&d| d != 0.0).unwrap_or(80.0);
    let hi = o.distance_max.filter(|&d| d != 0.0).unwrap_or(220.0);
    let (x, z) = (w.car.pos[0], w.car.pos[2]);
    find_road_target(x, z, lo, hi, &mut *w.dice)
        .or_else(|| find_road_target(x, z, 40.0, hi + 160.0, &mut *w.dice))
        .unwrap_or(At { x: x + lo, z })
}

fn gate_ahead(w: &mut With) -> Beacon {
    let lateral = ((w.dice)() - 0.5) * 12.0;
    let dist = 50.0 + (w.dice)() * 40.0;
    Beacon { pos: ahead(w.car, dist, lateral), done: false }
}

fn ahead(car: &Vehicle, dist: f64, lateral: f64) -> At {
    let (fx, fz) = (-libm::sin(car.ry), -libm::cos(car.ry));
    let (rx, rz) = (fz, -fx);
    At { x: car.pos[0] + fx * dist + rx * lateral, z: car.pos[2] + fz * dist + rz * lateral }
}

fn nearest(c: &Current, car: &Vehicle) -> Option<usize> {
    let mut best = (f64::INFINITY, None);
    for (i, b) in c.beacons.iter().enumerate() {
        if b.done {
            continue;
        }
        let (dx, dz) = (b.pos.x - car.pos[0], b.pos.z - car.pos[2]);
        let d = dx * dx + dz * dz;
        if d < best.0 {
            best = (d, Some(i));
        }
    }
    best.1
}

fn consume(c: &mut Current, i: usize, color: u32, w: &mut With) {
    c.beacons[i].done = true;
    c.got += 1;
    match nearest(c, w.car) {
        Some(next) => aim(w.mission, c.beacons[next].pos, color),
        None => w.mission.target = None,
    }
}

fn move_ghost(c: &mut Current, dt: f64, w: &With) {
    let Some(mut ghost) = c.ghost else { return };
    c.ghost_t += dt;
    let total = c.timer_max.filter(|&t| t != 0.0).unwrap_or(80.0);
    let seg = (c.ghost_t / total).min(1.0) * f64::from(c.need);
    let idx = (c.need - 1).min(seg.floor() as i32);
    let Some(to) = usize::try_from(idx).ok().and_then(|i| c.beacons.get(i)) else { return };
    let t = seg - f64::from(idx);
    let from = if idx > 0 { c.beacons[idx as usize - 1].pos } else { At { x: w.car.pos[0], z: w.car.pos[2] } };
    ghost[0] += (from.x + (to.pos.x - from.x) * t - ghost[0]) * (3.0 * dt).min(1.0);
    ghost[2] += (from.z + (to.pos.z - from.z) * t - ghost[2]) * (3.0 * dt).min(1.0);
    ghost[1] = w.world.ground_height(ghost[0], ghost[2]) + 0.6;
    c.ghost = Some(ghost);
}

fn zones(c: &mut Current, dt: f64, w: &mut With) {
    c.zone_spawn_t -= dt;
    if c.zone_spawn_t <= 0.0 {
        c.zone_spawn_t = 2.2 + (w.dice)() * 1.6;
        let lateral = ((w.dice)() - 0.5) * 18.0;
        let pos = ahead(w.car, 20.0 + (w.dice)() * 26.0, lateral);
        let radius = 9.0 + (w.dice)() * 6.0;
        c.zones.push(Zone { pos, radius, life: 5.0, hit: false });
    }
    for i in (0..c.zones.len()).rev() {
        let z = &mut c.zones[i];
        z.life -= dt;
        let (dx, dz) = (w.car.pos[0] - z.pos.x, w.car.pos[2] - z.pos.z);
        if !z.hit && dx * dx + dz * dz < z.radius * z.radius {
            z.hit = true;
            w.save.adjust_alert(2);
            super::mission::toast(w.out, "落入预测区 — 改变路线 · PREDICTED", ToastKind::Bad);
        }
        if z.life <= 0.0 {
            c.zones.remove(i);
        }
    }
}
