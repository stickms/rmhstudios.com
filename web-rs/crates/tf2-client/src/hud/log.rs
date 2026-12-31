//! What the HUD shows of what has happened: deaths, hits, words, notices. Each stays for as long as the game shows it.

use std::collections::{BTreeMap, HashSet, VecDeque};

use source_formats::math::{Vec3, js};
use source_sim::constants::TF_TEAM_BLUE;
use source_sim::events::{CaptureEvent, DamageEvent, DeathEvent, FlagEvent, HudEvent, ObjectEvent, SimEvent};
use source_sim::game::damage_info::TF_DMG_CUSTOM_SUICIDE;
use source_sim::game::data::STOCK_WEAPONS;
use source_sim::game::player::{
    TF_DEATH_ASSISTER_DOMINATION, TF_DEATH_ASSISTER_REVENGE, TF_DEATH_DOMINATION, TF_DEATH_REVENGE,
};

use super::kills::{self, Credit, FEED};
use super::project::{CALL_SECONDS, number_origin};
use super::state::*;
use super::{Source, adapt};

/// `MaxDeathNotices` of `hudlayout.res`.
const MOST_KILLS: usize = 4;
const KILL_SECONDS: f64 = 6.0;
/// The rows with the player in them stay twice as long (`DeathNoticeItem::GetExpiryTime`).
const OWN_KILL_SECONDS: f64 = 12.0;
const MOST_CHAT: usize = 100;
/// `tf_hud_notification_duration`.
const NOTICE_SECONDS: f64 = 3.0;
const NUMBER_SECONDS: f64 = 1.5;
const MOST_NUMBERS: usize = 24;
/// First one sees oneself die (`TF_DEATH_ANIMATION_TIME`), and then who did it (`spec_freeze_time`).
const FREEZE_AFTER: f64 = 2.0;
const FREEZE_SECONDS: f64 = 6.4;
const MOST_MESSAGES: usize = 3;
const MOST_CAPTIONS: usize = 5;
/// An event may say that anybody captured something, and as often as it likes.
const MOST_CAPPERS: usize = 64;

/// What is known of a player.
#[derive(Clone, Debug, Default)]
pub struct Someone {
    pub name: String,
    pub team: i32,
    pub class: i32,
    pub health: f64,
    pub max_health: f64,
}

/// What the log asks about the world when something happens.
pub struct Around<'a> {
    /// On the page's clock.
    pub now: f64,
    pub local: i32,
    pub who: &'a dyn Fn(i32) -> Option<Someone>,
    /// Where a player stands.
    pub place: &'a dyn Fn(i32) -> Option<Vec3>,
    pub eye: Option<Vec3>,
    /// Whether the player sees a point.
    pub sees: &'a dyn Fn(Vec3) -> bool,
    /// Chance, from 0 to 1.
    pub chance: &'a dyn Fn() -> f64,
}

impl Around<'_> {
    fn party(&self, id: i32) -> Option<Party> {
        if id <= 0 {
            return None;
        }
        let who = (self.who)(id).unwrap_or_default();
        Some(Party { id, name: who.name, team: who.team })
    }
    fn team(&self) -> i32 {
        self.party(self.local).map_or(0, |party| party.team)
    }
}

/// A call for a Medic.
#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub player: i32,
    pub at: f64,
}

#[derive(Default)]
pub struct Log {
    kills: Vec<Kill>,
    chat: VecDeque<ChatLine>,
    notification: Option<Notification>,
    /// The flags of a map are spoken of when they are what it is about.
    flags_count: bool,
    numbers: VecDeque<DamageNumber>,
    hurts: VecDeque<Hurt>,
    /// The newest of each player.
    pub calls: Vec<Call>,
    metal: Vec<MetalDelta>,
    last_metal: Option<f64>,
    center: VecDeque<Message>,
    captions: VecDeque<Caption>,
    /// Whom the player dominates, and who dominates him.
    pub dominated: HashSet<i32>,
    pub nemeses: HashSet<i32>,
    /// The last death, from its moment on.
    freezecam: Option<Freezecam>,
    /// The panel as it came up. What it says of the killer is read then, and stays.
    frozen: Option<(Freezecam, f64)>,
    loadout: Option<LoadoutAnswer>,
    cues: Cues,
    last_id: i32,
    /// Everyone's score when the round began, or when he came.
    pub round_start: BTreeMap<i32, f64>,
    last_cappers: Vec<String>,
    stalemate_reason: i32,
}

fn push<T>(all: &mut VecDeque<T>, one: T, most: usize) {
    all.push_back(one);
    while all.len() > most {
        all.pop_front();
    }
}

impl Log {
    /// The player's own number for what comes next.
    fn id(&mut self) -> i32 {
        self.last_id = self.last_id.wrapping_add(1);
        self.last_id
    }

    /// The scores of those who come while a round runs count from when they came.
    pub(super) fn track_scores(&mut self, source: &Source) {
        for (id, score) in source.scores {
            self.round_start.entry(*id).or_insert(score.score);
        }
        self.round_start.retain(|id, _| source.scores.contains_key(id));
    }

    pub fn on(&mut self, event: &SimEvent, around: &Around) {
        match event {
            SimEvent::Death(event) => self.death(event, around),
            SimEvent::Object(event) => self.object(event, around),
            SimEvent::Capture(event) => self.capture(event, around),
            SimEvent::Flag(event) => self.flag(event, around),
            SimEvent::Damage(event) => self.damage(event, around),
            SimEvent::Chat(event) => {
                let who = (around.who)(event.from);
                let line = ChatLine {
                    dead: who.as_ref().is_some_and(|who| who.health <= 0.0),
                    team: who.as_ref().map_or(0, |who| who.team),
                    name: who.map(|who| who.name).unwrap_or_default(),
                    text: event.text.clone(),
                    team_only: event.recipients.team.is_some(),
                    system: event.from <= 0,
                    ..ChatLine::default()
                };
                self.say(line, around.now);
            }
            SimEvent::Hud(event) => self.hud(event, around),
            SimEvent::Voice { player, line } => self.voice(*player, line, around),
            SimEvent::Loadout(event) if event.player == around.local => {
                self.loadout = Some(LoadoutAnswer {
                    cls: event.class,
                    status: match event.status {
                        "applied" => LoadoutStatus::Applied,
                        "pending" => LoadoutStatus::Pending,
                        _ => LoadoutStatus::Refused,
                    },
                    reason: event.reason.clone(),
                    at: around.now,
                });
            }
            SimEvent::Spawn { player, .. } if *player == around.local => self.freezecam = None,
            SimEvent::Round(event) if event.kind == "start" => {
                self.freezecam = None;
                // A part of a map keeps the points of its round.
                if event.full_round != Some(false) {
                    self.round_start.clear();
                }
                self.last_cappers.clear();
            }
            SimEvent::Round(event) if event.kind == "stalemate" => {
                self.stalemate_reason = event.reason.unwrap_or(0);
            }
            _ => {}
        }
    }

    fn death(&mut self, event: &DeathEvent, around: &Around) {
        let local = around.local;
        let has = |bits: u32| event.death_flags & bits != 0;
        let victim = around.party(event.victim).unwrap_or(Party { id: event.victim, ..Party::default() });
        let attacker = if event.attacker == event.victim { None } else { around.party(event.attacker) };
        let assister = around.party(event.assister);
        let credit = Credit {
            weapon: &event.weapon,
            defindex: event.weapon_def_index,
            custom: event.custom_kill,
            damage: event.damage_type,
            own: attacker.is_none(),
        };
        let stock = STOCK_WEAPONS.get(&event.weapon_def_index);
        let kill = Kill {
            id: self.id(),
            at: around.now,
            victim: victim.clone(),
            icon: event.weapon.clone(),
            weapon_name: stock.map(|item| item.display_name.clone()).unwrap_or_default(),
            crit: event.crit,
            custom_kill: event.custom_kill,
            domination: has(TF_DEATH_DOMINATION | TF_DEATH_ASSISTER_DOMINATION),
            revenge: has(TF_DEATH_REVENGE | TF_DEATH_ASSISTER_REVENGE),
            involves_local: [event.victim, event.attacker, event.assister].contains(&local),
            death_icon: Some(kills::icon(&credit)),
            info: kills::words(&credit, assister.is_some()).map(str::to_owned),
            self_inflicted: attacker.is_none(),
            attacker: attacker.clone(),
            assister: assister.clone(),
            ..Kill::default()
        };
        self.feed(kill);
        // Each domination and each revenge has a row of its own (`CTFHudDeathNotice::AddAdditionalMsg`).
        for (bit, by, info) in [
            (TF_DEATH_DOMINATION, &attacker, "#Msg_Dominating"),
            (TF_DEATH_ASSISTER_DOMINATION, &assister, "#Msg_Dominating"),
            (TF_DEATH_REVENGE, &attacker, "#Msg_Revenge"),
            (TF_DEATH_ASSISTER_REVENGE, &assister, "#Msg_Revenge"),
        ] {
            let Some(by) = by.as_ref().filter(|_| has(bit)) else { continue };
            let involves_local = by.id == local || event.victim == local;
            let more = Kill { victim: victim.clone(), involves_local, ..Kill::default() };
            self.row(by.clone(), info, "leaderboard_dominated".to_owned(), around, more);
        }
        if event.attacker == local && event.victim != local {
            if has(TF_DEATH_DOMINATION) {
                self.dominated.insert(event.victim);
            }
            if has(TF_DEATH_REVENGE) {
                self.nemeses.remove(&event.victim);
            }
            self.cues.kill_seq = self.cues.kill_seq.wrapping_add(1);
        } else if event.assister == local {
            if has(TF_DEATH_ASSISTER_DOMINATION) {
                self.dominated.insert(event.victim);
            }
            if has(TF_DEATH_ASSISTER_REVENGE) {
                self.nemeses.remove(&event.victim);
            }
        }
        if event.victim == local {
            self.own_death(event, around);
        }
    }

    fn own_death(&mut self, event: &DeathEvent, around: &Around) {
        let has = |bits: u32| event.death_flags & bits != 0;
        let by = event.attacker;
        if by > 0 && has(TF_DEATH_DOMINATION) {
            self.nemeses.insert(by);
        }
        if by > 0 && has(TF_DEATH_REVENGE) {
            self.dominated.remove(&by);
        }
        let killer = if by > 0 && by != around.local { (around.who)(by) } else { None }.unwrap_or_default();
        self.freezecam = Some(Freezecam {
            killer_name: killer.name,
            killer_team: killer.team,
            killer_cls: killer.class,
            killer_health: killer.health,
            killer_max_health: killer.max_health,
            kind: if by == around.local || by <= 0 && event.custom_kill == TF_DMG_CUSTOM_SUICIDE {
                KillerKind::Suicide
            } else if by <= 0 {
                KillerKind::World
            } else if event.weapon.starts_with("obj_") {
                KillerKind::Object
            } else {
                KillerKind::Player
            },
            dominated: has(TF_DEATH_DOMINATION),
            revenge: has(TF_DEATH_REVENGE),
            at: around.now,
            killer_id: (by > 0).then_some(by),
            ..Freezecam::default()
        });
        self.frozen = None;
    }

    fn object(&mut self, event: &ObjectEvent, around: &Around) {
        let Some(by) = event.attacker.filter(|by| *by != 0 && event.kind == "destroyed") else { return };
        let own = by == event.owner;
        let weapon = event.weapon.as_deref().unwrap_or_default();
        // `szLocalizedObjectNames`, by the kind of building.
        let subject = match event.object_type {
            0 => "#TF_Object_Dispenser",
            1 => "#TF_Object_Tele",
            2 => "#TF_Object_Sentry",
            3 => "#TF_object_Sapper",
            _ => "",
        };
        let local = around.local;
        let kill = Kill {
            id: self.id(),
            at: around.now,
            attacker: around.party(by),
            assister: event.assister.and_then(|id| around.party(id)),
            victim: around.party(event.owner).unwrap_or(Party { id: event.owner, ..Party::default() }),
            icon: weapon.to_owned(),
            involves_local: event.owner == local
                || by == local
                || event.assister.is_some_and(|assister| assister != 0 && assister == local),
            object: true,
            death_icon: Some(kills::icon(&Credit { weapon, defindex: -1, custom: 0, damage: 0, own })),
            self_inflicted: own,
            subject: Some(subject.to_owned()),
            ..Kill::default()
        };
        self.feed(kill);
    }

    /// `teamplay_point_captured` names all who took it, `teamplay_capture_blocked` the one who stopped that.
    fn capture(&mut self, event: &CaptureEvent, around: &Around) {
        let taken = event.kind == "captured";
        if !taken && event.kind != "blocked" {
            return;
        }
        let most = if taken { MOST_CAPPERS } else { 1 };
        let who: Vec<Party> = event.cappers.iter().take(most).filter_map(|id| around.party(*id)).collect();
        let Some(first) = who.first() else { return };
        let names: Vec<String> = who.iter().map(|party| party.name.clone()).collect();
        let info = match (taken, who.len()) {
            (false, _) => "#Msg_Defended",
            (true, 1) => "#Msg_Captured",
            (true, _) => "#Msg_Captured_Multiple",
        };
        if taken {
            self.last_cappers.clone_from(&names);
        }
        let more = Kill {
            involves_local: who.iter().any(|party| party.id == around.local),
            cappers: Some(names),
            subject: Some(event.point_name.clone()),
            ..Kill::default()
        };
        let by = Party { team: event.team, ..first.clone() };
        self.row(by, info, flag_icon(event.team, !taken), around, more);
    }

    fn flag(&mut self, event: &FlagEvent, around: &Around) {
        self.flag_notice(event, around);
        let info = match event.kind {
            "pickup" => "#Msg_PickedUpFlag",
            "captured" => "#Msg_CapturedFlag",
            "defended" => "#Msg_DefendedFlag",
            _ => return,
        };
        let Some(by) = around.party(event.player) else { return };
        if event.kind == "captured" {
            self.last_cappers = vec![by.name.clone()];
        }
        let icon = flag_icon(by.team, event.kind == "defended");
        let more = Kill { involves_local: event.player == around.local, ..Kill::default() };
        self.row(by, info, icon, around, more);
    }

    /// "Your team TOOK the ENEMY INTELLIGENCE!" and the like (`CCaptureFlag`). The one who took it knows.
    fn flag_notice(&mut self, event: &FlagEvent, around: &Around) {
        let what = match event.kind {
            "pickup" if event.player == around.local => return,
            "pickup" => "taken",
            "dropped" => "dropped",
            "returned" => "returned",
            "captured" => "captured",
            _ => return,
        };
        let team = around.team();
        if !self.flags_count || team < 2 || event.team < 2 {
            return;
        }
        let whose = if event.team == team { "your" } else { "enemy" };
        let file = Some(["notify_", whose, "_flag_", what].concat());
        self.notify(Notification { file, team: Some(team), ..Notification::default() }, around.now);
    }

    fn damage(&mut self, event: &DamageEvent, around: &Around) {
        if event.amount <= 0.0 || event.amount.is_nan() {
            return;
        }
        if event.victim == around.local {
            self.hurt(event, around);
        } else if event.attacker == around.local {
            self.cues.hit_seq = self.cues.hit_seq.wrapping_add(1);
            self.cues.last_hit_crit = event.crit == 2;
            // No number for one behind a wall: it would show where he is.
            let victim = (around.place)(event.victim);
            if victim.is_some_and(|at| !(around.sees)(Vec3 { z: at.z + 41.0, ..at })) {
                return;
            }
            let world = match victim {
                Some(at) => number_origin(at, (around.place)(around.local).unwrap_or(at)),
                None => Place { x: event.pos.x, y: event.pos.y, z: event.pos.z },
            };
            let number = DamageNumber {
                id: self.id(),
                at: around.now,
                amount: js::round(event.amount),
                crit: event.crit,
                screen: None,
                world: Some(world),
            };
            push(&mut self.numbers, number, MOST_NUMBERS);
        }
    }

    /// `CHudDamageIndicator::MsgFunc_Damage`: where it came from, and a little beside it.
    fn hurt(&mut self, event: &DamageEvent, around: &Around) {
        let Some(eye) = around.eye.or_else(|| (around.place)(around.local)) else { return };
        let other = event.attacker > 0 && event.attacker != around.local;
        let from = if other { (around.place)(event.attacker) } else { None }.unwrap_or(event.pos);
        let to = Vec3 { x: from.x - eye.x, y: from.y - eye.y, z: from.z - eye.z };
        let long = Some(js::hypot(&[to.x, to.y, to.z])).filter(|long| *long > 0.0).unwrap_or(1.0);
        let id = self.id();
        let beside = |n: f64| n / long + ((around.chance)() - 0.5) * 0.2;
        let dir = Spot { x: beside(to.x), y: beside(to.y) };
        let amount = js::round(event.amount).min(100.0);
        push(&mut self.hurts, Hurt { id, at: around.now, amount, dir, angle: 0.0 }, MOST_NUMBERS);
    }

    /// The words of a voice command, for the speaker's own team (`CMultiplayRules::ShouldShowVoiceSubtitleToEnemy`).
    fn voice(&mut self, player: i32, line: &str, around: &Around) {
        if line == "Medic!" && player != around.local {
            self.calls.retain(|call| call.player != player);
            self.calls.push(Call { player, at: around.now });
        }
        let team = around.team();
        let hears = |by: &Party| by.id == around.local || by.team == team || team < 2;
        let Some(by) = around.party(player).filter(hears) else { return };
        let voice = FEED.voices.get(line).map_or(line, |token| token.0).to_owned();
        let line = ChatLine {
            name: by.name,
            team: by.team,
            text: line.to_owned(),
            team_only: true,
            voice: Some(voice),
            ..ChatLine::default()
        };
        self.say(line, around.now);
    }

    fn hud(&mut self, event: &HudEvent, around: &Around) {
        let team = around.team();
        let warning = match event.key.as_str() {
            "#TF_CTF_Wrong_Goal" => {
                Some(("notify_touching_enemy_ctf_cap", "Take the ENEMY INTELLIGENCE back to YOUR BASE."))
            }
            "#TF_NoTeleWithFlag" => Some(("notify_no_tele_with_flag", "You cannot TELEPORT with the INTELLIGENCE!")),
            _ => None,
        };
        let kind = match event.kind {
            "announce" => MessageKind::Announce,
            "alert" => MessageKind::Alert,
            "training" => MessageKind::Training,
            "text" => MessageKind::Text,
            _ => MessageKind::Center,
        };
        if let Some((file, words)) = warning {
            let notice = Notification {
                file: Some(file.to_owned()),
                fallback: Some(words.to_owned()),
                team: Some(team),
                ..Notification::default()
            };
            self.notify(notice, around.now);
        } else if kind == MessageKind::Announce {
            let notice = Notification {
                text: Some(event.key.clone()),
                icon: event.params.first().cloned(),
                team: Some(event.recipients.team.unwrap_or(team)),
                ..Notification::default()
            };
            self.notify(notice, around.now);
        } else {
            let usual = if kind == MessageKind::Center { 2.0 } else { 5.0 };
            self.message(event.key.clone(), kind, event.hold_time.unwrap_or(usual), around.now);
        }
    }

    /// A new row. When there are too many, those without the player go first, but never the new one: a feed full of his
    /// own would show nobody else's. Then the oldest go (`RetireExpiredDeathNotices`).
    fn feed(&mut self, kill: Kill) {
        self.kills.push(kill);
        let mut at = 0;
        while at + 1 < self.kills.len() && self.kills.len() > MOST_KILLS {
            if self.kills[at].involves_local {
                at += 1;
            } else {
                self.kills.remove(at);
            }
        }
        while self.kills.len() > MOST_KILLS {
            self.kills.remove(0);
        }
    }

    /// A row that is no death. `more` has what is special about it.
    fn row(&mut self, by: Party, info: &str, icon: String, around: &Around, more: Kill) {
        let id = self.id();
        self.feed(Kill {
            id,
            at: around.now,
            attacker: Some(by),
            death_icon: Some(icon),
            info: Some(info.to_owned()),
            ..more
        });
    }

    pub fn notify(&mut self, notice: Notification, now: f64) {
        self.notification = Some(Notification { id: self.id(), at: now, ..notice });
    }

    pub fn say(&mut self, line: ChatLine, now: f64) {
        let line = ChatLine { id: self.id(), at: now, ..line };
        push(&mut self.chat, line, MOST_CHAT);
    }

    /// Words in the middle of the screen, for so many seconds.
    pub fn message(&mut self, text: String, kind: MessageKind, duration: f64, now: f64) {
        let message = Message { id: self.id(), at: now, duration, text, kind };
        push(&mut self.center, message, MOST_MESSAGES);
    }

    pub fn caption(&mut self, caption: Caption, now: f64) {
        let caption = Caption { id: self.id(), at: now, ..caption };
        push(&mut self.captions, caption, MOST_CAPTIONS);
    }

    /// Each change of an Engineer's metal floats up (`CHudAccountPanel`).
    fn track_metal(&mut self, metal: Option<f64>, now: f64) {
        match (metal, self.last_metal) {
            (Some(metal), Some(last)) if metal != last => {
                let id = self.id();
                self.metal.push(MetalDelta { id, at: now, amount: metal - last });
            }
            (None, _) => self.metal.clear(),
            _ => {}
        }
        self.last_metal = metal;
    }

    fn prune(&mut self, now: f64) {
        self.hurts.retain(|hurt| now - hurt.at < 1.0 + hurt.amount / 100.0);
        self.calls.retain(|call| now - call.at <= CALL_SECONDS);
        let old = self.metal.iter().take_while(|one| now - one.at > NUMBER_SECONDS).count();
        self.metal.drain(..old);
        // Also from under one of the player's own, which stays longer.
        self.kills.retain(|kill| now - kill.at <= if kill.involves_local { OWN_KILL_SECONDS } else { KILL_SECONDS });
        while self.numbers.front().is_some_and(|one| now - one.at > NUMBER_SECONDS) {
            self.numbers.pop_front();
        }
        self.notification.take_if(|notice| now - notice.at > NOTICE_SECONDS);
        self.center.retain(|one| now - one.at <= one.duration);
        self.captions.retain(|one| now - one.at <= one.duration);
        self.freezecam.take_if(|one| now - one.at > FREEZE_SECONDS);
    }

    /// Puts what is still to be seen into the state of a frame.
    pub fn apply(&mut self, state: &mut State, now: f64) {
        let alive = state.local.as_ref().filter(|local| local.alive);
        self.track_metal(alive.and_then(|local| local.engineer.as_ref()).map(|engineer| engineer.metal), now);
        self.prune(now);
        if state.local.is_some() && alive.is_none() {
            self.hurts.clear();
        }
        self.flags_count = state.round.mode == Mode::Ctf;
        state.hurts = self.hurts.iter().cloned().collect();
        state.metal_deltas.clone_from(&self.metal);
        state.loadout.clone_from(&self.loadout);
        state.killfeed.clone_from(&self.kills);
        state.chat = self.chat.iter().cloned().collect();
        state.damage_numbers = self.numbers.iter().cloned().collect();
        state.notification.clone_from(&self.notification);
        state.center = self.center.iter().cloned().collect();
        state.captions = self.captions.iter().cloned().collect();
        state.freezecam = self.frozen.as_ref().map(|(shown, _)| shown.clone());
        if let Some(win) = &mut state.round.win {
            win.cappers.clone_from(&self.last_cappers);
        }
        state.round.stalemate_reason = self.stalemate_reason;
        state.cues = self.cues;
    }

    /// `show_freezepanel`: once one has seen oneself die, and only for someone who did it (`CalcFreezeCamView`). It makes
    /// way for the panel of a win.
    pub(super) fn freeze(&mut self, source: &Source, state: &mut State) {
        let won = state.round.win.as_ref().map(|win| state.now - win.since.unwrap_or(0.0));
        let is_someone = |one: &&Freezecam| matches!(one.kind, KillerKind::Player | KillerKind::Object);
        let died = self.freezecam.as_ref().filter(is_someone).filter(|one| state.now - one.at >= FREEZE_AFTER);
        match (died, &self.frozen) {
            (None, _) => self.frozen = None,
            (Some(_), Some((_, at))) => {
                if won.is_some_and(|won| won > *at) {
                    (self.frozen, self.freezecam) = (None, None);
                }
            }
            (Some(died), None) => {
                let id = died.killer_id.unwrap_or(-1);
                let by = adapt::someone(source, id);
                let (health, most) = if died.kind == KillerKind::Object {
                    adapt::sentry_of(source, id)
                } else {
                    by.as_ref().map_or((0.0, 0.0), |by| (by.health, by.max_health))
                };
                let shown = Freezecam {
                    killer_health: health,
                    killer_max_health: if most == 0.0 { died.killer_max_health } else { most },
                    killer_dead: by.is_none_or(|by| by.health <= 0.0),
                    nemesis: self.nemeses.contains(&id),
                    raised: state.round.round_state == RoundState::TeamWin,
                    ..died.clone()
                };
                self.frozen = Some((shown, state.now));
            }
        }
        state.freezecam = self.frozen.as_ref().map(|(shown, _)| shown.clone());
    }

    /// For another match, or another player.
    pub fn reset(&mut self) {
        let (loadout, cues, last_id) = (self.loadout.take(), self.cues, self.last_id);
        let (frozen, flags_count) = (self.frozen.take(), self.flags_count);
        *self = Self { loadout, cues, last_id, frozen, flags_count, ..Self::default() };
    }
}

fn flag_icon(team: i32, defended: bool) -> String {
    [if team == TF_TEAM_BLUE { "blue" } else { "red" }, if defended { "defend" } else { "capture" }].concat()
}
