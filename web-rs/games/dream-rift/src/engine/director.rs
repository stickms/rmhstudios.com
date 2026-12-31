//! A run (`engine/net/session.ts`, without the browser): walks the stages, holds to who decides what in co-op (the host
//! the boss and the story, each player their own ship) and says what is to be heard, shown and sent. A solo run is the
//! host with nobody to send to.

use super::assist::{self, Flags};
use super::data::{self, BossDef, CharId, Difficulty, EnemySpawn, Speaker, StageDef, WaveDef};
use super::keys::Poll;
use super::lobby::{Heard, Payload, Relay, Ship, Snapshot};
use super::math::{self, cos, round, sin};
use super::world::{Boss, EffectKind, Enemy, EventKind, Player, World};
use super::{FPS, PLAYFIELD_H, PLAYFIELD_W};
use kit::js::mulberry32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Intro,
    Waves,
    Midboss,
    Bridge,
    PreDialogue,
    Boss,
    PostDialogue,
    StageClear,
    Done,
}

impl Phase {
    pub fn word(self) -> &'static str {
        match self {
            Self::Intro => "intro",
            Self::Waves => "waves",
            Self::Midboss => "midboss",
            Self::Bridge => "bridge",
            Self::PreDialogue => "preDialogue",
            Self::Boss => "boss",
            Self::PostDialogue => "postDialogue",
            Self::StageClear => "stageClear",
            Self::Done => "done",
        }
    }

    pub fn of(word: &str) -> Option<Self> {
        let all = [
            Self::Intro,
            Self::Waves,
            Self::Midboss,
            Self::Bridge,
            Self::PreDialogue,
            Self::Boss,
            Self::PostDialogue,
            Self::StageClear,
            Self::Done,
        ];
        all.into_iter().find(|p| p.word() == word)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub stage: usize,
    /// The stage's boss, and not its mid-boss.
    pub boss: bool,
    pub card: usize,
}

impl Target {
    pub fn id(self) -> String {
        [&self.stage.to_string() as &str, ".", if self.boss { "boss" } else { "mid" }, ".", &self.card.to_string()]
            .concat()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Captured,
    Timeout,
    Died,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub target: Target,
    pub captured: bool,
    pub reason: Reason,
}

#[derive(Clone, Debug)]
pub struct Scored {
    pub slot: usize,
    pub name: String,
    pub score: f64,
    pub char_id: CharId,
}

#[derive(Clone, Debug)]
pub struct RunResult {
    pub cleared: bool,
    pub stage_reached: usize,
    pub score: f64,
    pub graze: u32,
    pub spells_captured: u32,
    pub deaths: u32,
    pub character: CharId,
    pub difficulty: Difficulty,
    pub players: Vec<Scored>,
    pub combined_score: f64,
    pub time_survived: f64,
    pub is_host: bool,
    pub run_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Dialogue {
    /// The player's side, and not the boss's.
    pub left: bool,
    pub speaker: &'static str,
    pub char_id: Option<CharId>,
    pub boss_sprite: &'static str,
    pub text: &'static str,
    pub index: usize,
    pub total: usize,
}

#[derive(Clone, Debug)]
pub enum Out {
    Sfx(&'static str),
    Music(&'static str),
    Send(Relay),
    Comment {
        text: String,
        color: String,
    },
    Flash(&'static str, f64),
    /// The background and the boss's drawing are those of this stage and theme.
    Stage {
        index: usize,
        theme: usize,
    },
    BossSheet(&'static str),
    Reached(Target),
    Banner(Option<(&'static str, &'static str)>),
    Dialogue(Option<Dialogue>),
    Practiced(Outcome),
    Finished(Box<RunResult>),
}

#[derive(Clone, Debug)]
pub struct Roster {
    pub slot: usize,
    pub user_id: String,
    pub name: String,
    pub char_id: CharId,
    pub is_local: bool,
}

pub struct Options {
    pub difficulty: Difficulty,
    pub seed: u32,
    pub roster: Vec<Roster>,
    pub is_host: bool,
    pub local_slot: usize,
    pub hi_score: f64,
    pub run_id: Option<String>,
    pub practice: Option<Target>,
    /// Played alone, so it can be paused.
    pub solo: bool,
    /// Seeds what the TypeScript draws from `Math.random`: looks and chance sounds only.
    pub dice: i32,
}

pub struct Run {
    pub world: World,
    pub difficulty: Difficulty,
    pub hi_score: f64,
    pub is_host: bool,
    pub run_id: Option<String>,
    pub local_slot: usize,
    pub coop: bool,
    pub solo: bool,
    pub stage_index: usize,
    pub phase: Phase,
    pub phase_frame: u32,
    waves_spawned: u32,
    pub pending_peer_damage: f64,
    dialogue_post: bool,
    pub dialogue_index: usize,
    pub dialogue: Option<Dialogue>,
    pub banner: Option<(&'static str, &'static str)>,
    advance_latch: bool,
    pub assist: Flags,
    hold: assist::Hold,
    pub net_tick: u64,
    pub run_frames: u64,
    pub practice: Option<Target>,
    outcome: Option<Outcome>,
    /// The end of a run: whether it was won, and the frames of its animation left.
    pub ending: Option<(bool, i32)>,
    pub enemy_id: i32,
    pub next_graze: u32,
    pub next_score: f64,
    pub comment_salt: u32,
    pub ambient_timer: u32,
    /// The results are out: nothing moves any more.
    pub over: bool,
    dice: i32,
    pub out: Vec<Out>,
}

const SLOT_OFFSETS: [f64; 4] = [-48.0, -16.0, 16.0, 48.0];

fn make_player(r: &Roster, local_slot: usize) -> Player {
    let st = data::stats(r.char_id);
    let x = PLAYFIELD_W / 2.0 + SLOT_OFFSETS.get(r.slot).copied().unwrap_or(0.0);
    let y = PLAYFIELD_H - 56.0;
    Player {
        slot: r.slot,
        user_id: r.user_id.clone(),
        name: r.name.clone(),
        char_id: r.char_id,
        joined: true,
        x,
        y,
        lives: 3.0,
        bombs: 2.0,
        power: 0.0,
        graze: 0,
        score: 0.0,
        point_items: 0,
        hitbox_r: st.hitbox_r,
        invuln: 180,
        deathbomb_window: 0,
        bomb_active: 0,
        dead: false,
        respawn_timer: 0,
        focus: false,
        firing: false,
        shot_cd: 0.0,
        is_local: r.slot == local_slot,
        render_x: x,
        render_y: y,
        prev_render_x: x,
        prev_render_y: y,
        move_dir: 0.0,
        deaths: 0,
        spells_captured: 0,
        anim_time: 0,
    }
}

impl Run {
    /// A run at its start, with what starting it says in `out`.
    pub fn new(o: Options, flags: Flags) -> Self {
        let mut world = World::new(*data::difficulty(o.difficulty), o.seed);
        world.local_slot = o.local_slot;
        world.is_host_boss = o.is_host;
        world.players = o.roster.iter().map(|r| make_player(r, o.local_slot)).collect();
        let mut run = Self {
            world,
            difficulty: o.difficulty,
            hi_score: o.hi_score,
            is_host: o.is_host,
            run_id: o.run_id,
            local_slot: o.local_slot,
            coop: o.roster.len() > 1,
            solo: o.solo,
            stage_index: 0,
            phase: Phase::Intro,
            phase_frame: 0,
            waves_spawned: 0,
            pending_peer_damage: 0.0,
            dialogue_post: false,
            dialogue_index: 0,
            dialogue: None,
            banner: None,
            advance_latch: false,
            assist: assist::NONE,
            hold: assist::Hold::default(),
            net_tick: 0,
            run_frames: 0,
            practice: o.practice,
            outcome: None,
            ending: None,
            enemy_id: 1,
            next_graze: 500,
            next_score: 1_000_000.0,
            comment_salt: 1,
            ambient_timer: 0,
            over: false,
            dice: o.dice,
            out: Vec::new(),
        };
        run.set_assist(flags);
        match run.practice {
            Some(p) => {
                run.stage_index = p.stage.min(data::GAME.stages.len() - 1);
                run.world.theme_colors = data::theme(run.stage_index).bullet_colors.0;
                let theme = data::stage(run.stage_index).boss.theme_index;
                run.out.push(Out::Stage { index: run.stage_index, theme });
                run.apply_phase(if p.boss { Phase::Boss } else { Phase::Midboss });
            }
            None => run.enter_stage(0),
        }
        run
    }

    /// Co-op passes only what this screen draws, so the shared simulation keeps its pace.
    pub fn set_assist(&mut self, flags: Flags) {
        self.assist = flags;
        self.world.assist_graze_radius = if flags.untimed { assist::untimed_graze_radius() } else { 0.0 };
        self.world.assist_deathbomb_frames = if flags.untimed { assist::UNTIMED_DEATHBOMB_FRAMES } else { 0 };
    }

    fn set_banner(&mut self, banner: Option<(&'static str, &'static str)>) {
        self.banner = banner;
        self.out.push(Out::Banner(banner));
    }

    fn set_dialogue(&mut self, line: Option<Dialogue>) {
        self.dialogue = line.clone();
        self.out.push(Out::Dialogue(line));
    }

    fn sfx(&mut self, name: &'static str) {
        self.out.push(Out::Sfx(name));
    }

    fn send(&mut self, relay: Relay) {
        self.out.push(Out::Send(relay));
    }

    fn command(&mut self, payload: Payload) {
        self.send(Relay::new("cmd", payload));
    }

    fn local(&self) -> Option<&Player> {
        self.world.players.get(self.local_slot)
    }

    /// One frame of 1/60 s.
    pub fn tick(&mut self, poll: &Poll, paused: &mut bool) {
        if self.over {
            return;
        }
        if let Some((cleared, frames)) = self.ending {
            self.world.cosmetic_tick();
            if frames > 36 && frames % 5 == 0 {
                self.death_sparks(cleared);
            }
            if frames - 1 <= 0 {
                self.ending = None;
                self.finish(cleared);
            } else {
                self.ending = Some((cleared, frames - 1));
            }
            return;
        }
        // A paused co-op host would stop the run for every guest.
        if poll.pause_pressed && self.phase != Phase::Done && self.solo {
            *paused = !*paused;
            self.sfx("pause");
        }
        if *paused {
            return;
        }
        if matches!(self.phase, Phase::PreDialogue | Phase::PostDialogue) {
            if poll.advance_pressed && !self.advance_latch {
                self.advance_latch = true;
                self.request_advance();
            }
            if !poll.advance_pressed {
                self.advance_latch = false;
            }
            return;
        }

        let input = assist::hold_toggle(poll.frame, &mut self.hold, self.assist);
        self.world.set_local_input(self.local_slot, input);
        let result = self.world.step();
        self.phase_frame += 1;
        self.run_frames += 1;

        for event in &result.events {
            if event.slot != self.local_slot {
                continue;
            }
            match event.kind {
                EventKind::Graze => self.sfx("graze"),
                EventKind::Bomb => {
                    self.sfx("bomb");
                    self.out.push(Out::Flash("#ffffff", 0.4));
                }
                EventKind::PlayerDeath => {
                    self.sfx("death");
                    self.maybe_comment("death", None);
                    if self.practice.is_some() {
                        self.end_practice(false, Reason::Died);
                    }
                }
                EventKind::Extend => {
                    self.sfx("extend");
                    self.maybe_comment("extend", None);
                }
                EventKind::EnemyKilled => {
                    if self.random() < 0.08 {
                        self.sfx("enemyDown");
                    }
                }
                EventKind::ItemCollect | EventKind::BossHit => {}
            }
        }
        if self.local().is_some_and(|p| p.firing) && self.world.frame % 6 == 0 {
            self.sfx("shot");
        }

        if let Some((graze, score)) = self.local().map(|p| (p.graze, p.score)) {
            if graze >= self.next_graze {
                self.next_graze += 500;
                self.local_comment("grazeStreak");
            }
            if score >= self.next_score {
                self.next_score = if self.next_score < 1_000_000.0 { 1_000_000.0 } else { self.next_score * 2.0 };
                self.local_comment("milestone");
            }
        }

        if result.local_boss_damage > 0.0 {
            if self.is_host {
                self.pending_peer_damage += result.local_boss_damage;
            } else {
                self.send(Relay::new("dmg", Payload::Damage { v: result.local_boss_damage }));
            }
        }
        if result.local_died {
            self.send(Relay { k: "death", slot: Some(self.local_slot), d: None });
        }
        if result.local_bombed {
            self.send(Relay { k: "bomb", slot: Some(self.local_slot), d: None });
        }

        self.ambient();
        self.direct();
        self.net_tick += 1;
        self.sync();
        if self.practice.is_none()
            && let Some(score) = self.local().map(|p| p.score)
            && score > self.hi_score
        {
            self.hi_score = score;
        }
    }

    // ── networking ──

    fn sync(&mut self) {
        if let Some(p) = self.world.players.get(self.local_slot)
            && self.net_tick.is_multiple_of(3)
            && self.coop
        {
            let ship = Ship {
                x: round(p.x),
                y: round(p.y),
                f: u8::from(p.firing),
                fo: u8::from(p.focus),
                l: p.lives,
                b: p.bombs,
                d: u8::from(p.dead),
                s: p.score.floor(),
                p: p.power,
                m: p.move_dir,
            };
            self.send(Relay { k: "p", slot: Some(self.local_slot), d: Some(Payload::Ship(ship)) });
        }
        if self.is_host
            && self.coop
            && self.net_tick.is_multiple_of(6)
            && let Some(b) = &self.world.boss
        {
            let snapshot = Snapshot {
                hp: round(b.hp).max(0.0),
                mx: round(b.phase_max_hp),
                idx: b.phase_index,
                bx: round(b.x),
                by: round(b.y),
                tl: b.time_left_frames,
            };
            self.send(Relay::new("world", Payload::World(snapshot)));
        }
    }

    /// A message relayed from another player.
    pub fn hear(&mut self, msg: &Heard) {
        match msg.k.as_str() {
            "p" => {
                let slot = msg.slot.map_or(usize::MAX, |s| s as usize);
                self.world.set_remote_state(
                    slot,
                    msg.num("x"),
                    msg.num("y"),
                    msg.is_one("f"),
                    msg.is_one("fo"),
                    msg.num("l"),
                    msg.num("b"),
                    msg.is_one("d"),
                );
                if let Some(p) = self.world.players.get_mut(slot).filter(|p| !p.is_local) {
                    p.score = msg.num_or("s", p.score);
                    p.power = msg.num_or("p", p.power);
                    p.move_dir = msg.num_or("m", 0.0);
                }
            }
            "death" | "bomb" => {
                let slot = msg.slot.map_or(usize::MAX, |s| s as usize);
                let Some(p) = self.world.players.get(slot).filter(|p| !p.is_local) else { return };
                let (x, y) = (p.render_x, p.render_y);
                let (kind, color, size, ttl) = if msg.k == "death" {
                    (EffectKind::Death, "#ff5577", 36.0, 30.0)
                } else {
                    (EffectKind::Spell, "#ffffff", 50.0, 36.0)
                };
                self.world.spawn_effect(kind, x, y, color, size, ttl, 0.0, 0.0);
            }
            "dmg" => {
                if self.is_host {
                    self.pending_peer_damage += msg.num_or("v", 0.0);
                }
            }
            "advance" => {
                if self.is_host && matches!(self.phase, Phase::PreDialogue | Phase::PostDialogue) {
                    self.advance_dialogue();
                }
            }
            "world" => {
                if !self.is_host
                    && let Some(b) = &mut self.world.boss
                {
                    b.hp = msg.num("hp");
                    b.phase_max_hp = msg.num_or("mx", b.phase_max_hp);
                    b.target_x = msg.num("bx");
                    b.target_y = msg.num("by");
                    b.time_left_frames = msg.num_or("tl", b.time_left_frames);
                }
            }
            "comment" => {
                let text = msg.word("text").unwrap_or_default();
                let color = msg.word("color").unwrap_or_else(|| "#ffffff".to_owned());
                self.out.push(Out::Comment { text, color });
                self.sfx("comment");
            }
            "cmd" => self.obey(msg),
            _ => {}
        }
    }

    fn obey(&mut self, msg: &Heard) {
        // The host has done it already, and nothing restarts a run that is over.
        if self.is_host || self.phase == Phase::Done {
            return;
        }
        match msg.word("t").as_deref() {
            Some("phase") => {
                if let Some(phase) = msg.word("phase").as_deref().and_then(Phase::of) {
                    self.apply_phase(phase);
                }
            }
            Some("stage") => {
                let stage = msg.num("stage");
                if stage >= 0.0 && (stage as usize) < data::GAME.stages.len() {
                    self.enter_stage(stage as usize);
                }
            }
            Some("card") => {
                let stage = data::stage(self.stage_index);
                let def = if self.phase == Phase::Boss { &stage.boss } else { &stage.midboss };
                let index = msg.num("index");
                if index >= 0.0 {
                    self.apply_card(def, index as usize, msg.is_one("captured"));
                }
            }
            Some("dlgAdvance") => {
                self.dialogue_index = msg.num_or("index", 0.0).max(0.0) as usize;
                if self.dialogue_index >= self.lines() {
                    self.end_dialogue();
                } else {
                    self.show_line();
                }
            }
            Some("victory") => self.end(true),
            Some("gameover") => self.end(false),
            _ => {}
        }
    }

    // ── comments ──

    fn salted(&mut self, event: &str) -> Option<&'static str> {
        let product = f64::from(self.comment_salt) * 1_103_515_245.0 + 12_345.0;
        // `& 0x7fffffff` of a number past 2^53: the low bits of what the product was rounded to.
        self.comment_salt = (product as u64 as u32) & 0x7fff_ffff;
        let pool = data::comments(event);
        pool.0.get(self.comment_salt as usize % pool.len().max(1)).map(|t| t.0)
    }

    /// Only this player sees it: their own streaks and milestones.
    fn local_comment(&mut self, event: &str) {
        if let Some(text) = self.salted(event) {
            let color = data::theme(self.stage_index).glow.0;
            self.out.push(Out::Comment { text: text.to_owned(), color: color.to_owned() });
            self.sfx("comment");
        }
    }

    /// The host decides, and sends it on so that all see the same. `quiet` has a colour and no sound.
    fn maybe_comment(&mut self, event: &str, quiet: Option<&str>) {
        if !self.is_host {
            return;
        }
        let Some(text) = self.salted(event) else { return };
        let color = quiet.unwrap_or(data::theme(self.stage_index).star.0).to_owned();
        self.out.push(Out::Comment { text: text.to_owned(), color: color.clone() });
        if quiet.is_none() {
            self.sfx("comment");
        }
        self.send(Relay::new("comment", Payload::Comment { text: text.to_owned(), color }));
    }

    /// The crowd's chatter, more of it the harder the run.
    fn ambient(&mut self) {
        if !self.is_host {
            return;
        }
        self.ambient_timer += 1;
        let (interval, burst) = match self.difficulty {
            Difficulty::Easy => (60.0 * 6.0, 1),
            Difficulty::Hard => (60.0 * 2.2, 2),
            Difficulty::Lunatic => (60.0 * 1.3, 3),
            Difficulty::Normal => (60.0 * 3.8, 1),
        };
        if f64::from(self.ambient_timer) < interval {
            return;
        }
        self.ambient_timer = 0;
        for _ in 0..burst {
            self.maybe_comment("ambient", Some("rgba(255,255,255,0.82)"));
        }
    }

    fn finish(&mut self, cleared: bool) {
        self.over = true;
        if self.practice.is_some() {
            if let Some(outcome) = self.outcome {
                self.out.push(Out::Practiced(outcome));
            }
            return;
        }
        let lp = self.local().or_else(|| self.world.players.first());
        let players: Vec<Scored> = self
            .world
            .players
            .iter()
            .filter(|p| p.joined)
            .map(|p| Scored { slot: p.slot, name: p.name.clone(), score: p.score.floor(), char_id: p.char_id })
            .collect();
        let result = RunResult {
            cleared,
            stage_reached: self.stage_index + 1,
            score: lp.map_or(0.0, |p| p.score.floor()),
            graze: lp.map_or(0, |p| p.graze),
            spells_captured: lp.map_or(0, |p| p.spells_captured),
            deaths: lp.map_or(0, |p| p.deaths),
            character: lp.map_or(CharId::Bllm, |p| p.char_id),
            difficulty: self.difficulty,
            combined_score: players.iter().map(|p| p.score).sum(),
            time_survived: round(self.run_frames as f64 / FPS),
            players,
            is_host: self.is_host,
            run_id: self.run_id.clone(),
        };
        self.out.push(Out::Finished(Box::new(result)));
    }

    // ── the stage director ──

    fn direct(&mut self) {
        let stage = data::stage(self.stage_index);
        match self.phase {
            Phase::Intro => {
                self.intro(stage);
                if self.is_host && self.phase_frame >= stage.intro_frames {
                    self.go(Phase::Waves);
                }
            }
            Phase::Waves => {
                self.spawn_waves(stage.waves.0);
                if self.is_host && self.phase_frame >= stage.waves_duration && self.world.enemies.is_empty() {
                    self.go(Phase::Midboss);
                }
            }
            Phase::Midboss => self.tick_boss(&stage.midboss, false),
            Phase::Bridge => {
                self.spawn_waves(stage.bridge.0);
                if self.is_host && self.phase_frame >= stage.bridge_duration && self.world.enemies.is_empty() {
                    self.go(Phase::PreDialogue);
                }
            }
            Phase::Boss => self.tick_boss(&stage.boss, true),
            Phase::StageClear => {
                if self.is_host && self.phase_frame > 90 {
                    let next = self.stage_index + 1;
                    if next < data::GAME.stages.len() {
                        self.command(Payload::Stage { t: "stage", stage: next });
                        self.enter_stage(next);
                    } else {
                        self.command(Payload::Command { t: "victory" });
                        self.end(true);
                    }
                }
            }
            Phase::PreDialogue | Phase::PostDialogue | Phase::Done => {}
        }
        let out = self.world.players.iter().filter(|p| p.joined).all(|p| p.lives <= 0.0 && p.dead);
        if self.is_host && self.phase != Phase::Done && out {
            self.command(Payload::Command { t: "gameover" });
            self.end(false);
        }
    }

    fn intro(&mut self, stage: &'static StageDef) {
        if self.phase_frame == 1 {
            self.set_banner(Some((stage.name.0, stage.subtitle.0)));
            self.out.push(Out::Music(stage.music.stage.0));
            self.maybe_comment("stageStart", None);
        }
        if self.phase_frame == 150 {
            self.set_banner(None);
        }
    }

    fn spawn_waves(&mut self, waves: &'static [WaveDef]) {
        for (i, wave) in waves.iter().enumerate() {
            if self.waves_spawned & (1 << i) == 0 && self.phase_frame >= wave.at_frame {
                self.waves_spawned |= 1 << i;
                for enemy in wave.enemies {
                    self.spawn_line(enemy);
                }
            }
        }
    }

    fn spawn_line(&mut self, def: &'static EnemySpawn) {
        for i in 0..def.count.unwrap_or(1) {
            let delay = def.delay_step.unwrap_or(0.0) * f64::from(i);
            let x = def.x + def.x_step.unwrap_or(0.0) * f64::from(i);
            let x = x.clamp(16.0, PLAYFIELD_W - 16.0);
            let id = self.enemy_id;
            self.enemy_id += 1;
            let hp = round(def.hp * self.world.diff.enemy_hp);
            self.world.spawn_enemy(Enemy {
                id,
                variant: def.variant,
                color: def.color,
                hp,
                x,
                y: -20.0 - delay * 0.6,
                enter_x: x,
                enter_y: def.y,
                hold_frames: def.hold_frames,
                exit_dir: def.exit_dir,
                speed: def.speed,
                pattern: def.pattern_id.0,
                drops: def.drops,
                lifetime: def.hold_frames + 240.0,
                ..Enemy::default()
            });
        }
    }

    // ── the boss ──

    fn tick_boss(&mut self, def: &'static BossDef, main: bool) {
        let Some(boss) = &self.world.boss else {
            self.spawn_boss(def);
            if let Some(p) = self.practice.filter(|p| p.card > 0) {
                self.apply_card(def, p.card, false);
            }
            return;
        };
        if boss.intro_frames > 0 {
            self.world.boss_vulnerable = false;
            return;
        }
        self.world.boss_vulnerable = true;
        if !self.is_host {
            return;
        }
        let card = boss.card();
        let (index, cards, left) = (boss.phase_index, boss.cards.len(), boss.time_left_frames);
        let damage = std::mem::take(&mut self.pending_peer_damage);
        let Some(boss) = &mut self.world.boss else { return };
        boss.hp -= damage;
        let hp = boss.hp;
        let timeout = left <= 0.0 && card.is_some_and(|c| c.time_limit > 0.0);
        if hp <= 0.0 || timeout {
            let captured = hp <= 0.0 && card.is_some_and(|c| c.is_spell);
            if self.practice.is_some() {
                let reason = if hp <= 0.0 { Reason::Captured } else { Reason::Timeout };
                self.end_practice(hp <= 0.0, reason);
                return;
            }
            if index + 1 < cards {
                self.command(Payload::Card { t: "card", index: index + 1, captured: u8::from(captured) });
                self.apply_card(def, index + 1, captured);
            } else {
                self.defeat_boss(main, captured);
            }
        }
    }

    fn spawn_boss(&mut self, def: &'static BossDef) {
        let Some(card) = def.cards.first() else { return };
        let hp = def.base_hp * card.hp * self.world.diff.boss_hp;
        self.world.boss = Some(Boss {
            x: PLAYFIELD_W / 2.0,
            y: -40.0,
            prev_x: PLAYFIELD_W / 2.0,
            prev_y: -40.0,
            target_x: PLAYFIELD_W / 2.0,
            target_y: 110.0,
            hp,
            phase_max_hp: hp,
            phase_index: 0,
            phase_start_frame: self.world.frame,
            time_left_frames: round(card.time_limit * FPS),
            theme_index: def.theme_index,
            cards: def.cards.0,
            defeated: false,
            intro_frames: 90,
            move_timer: 120,
            hit_flash: 0,
            name: def.name.0,
        });
        self.note_reached(def, 0);
        self.world.theme_colors = data::theme(self.stage_index).bullet_colors.0;
        self.out.push(Out::Stage { index: self.stage_index, theme: def.theme_index });
        self.out.push(Out::BossSheet(def.boss_sprite.0));
        self.out.push(Out::Music(data::stage(self.stage_index).music.boss.0));
        if self.phase_frame < 4 {
            self.maybe_comment("bossStart", None);
        }
    }

    fn apply_card(&mut self, def: &'static BossDef, index: usize, captured: bool) {
        let Some(card) = def.cards.get(index) else { return };
        if self.world.boss.is_none() {
            return;
        }
        self.note_reached(def, index);
        let hp = def.base_hp * card.hp * self.world.diff.boss_hp;
        let frame = self.world.frame;
        if let Some(boss) = &mut self.world.boss {
            boss.phase_index = index;
            boss.hp = hp;
            boss.phase_max_hp = hp;
            boss.phase_start_frame = frame;
            boss.time_left_frames = round(card.time_limit * FPS);
        }
        self.world.clear_all_bullets(true);
        self.out.push(Out::Flash(data::theme(self.stage_index).glow.0, 0.5));
        if captured {
            self.sfx("spell");
            if let Some(p) = self.world.players.get_mut(self.local_slot) {
                p.spells_captured += 1;
            }
            self.maybe_comment("spellCapture", None);
        }
    }

    /// A real run has met this card, so spell practice may offer it.
    fn note_reached(&mut self, def: &BossDef, card: usize) {
        if self.practice.is_some() {
            return;
        }
        let boss = std::ptr::eq(def, &data::stage(self.stage_index).boss);
        self.out.push(Out::Reached(Target { stage: self.stage_index, boss, card }));
    }

    fn end_practice(&mut self, captured: bool, reason: Reason) {
        let Some(target) = self.practice else { return };
        if self.outcome.is_some() {
            return;
        }
        self.outcome = Some(Outcome { target, captured, reason });
        self.phase = Phase::Done;
        self.begin_ending(captured);
    }

    fn defeat_boss(&mut self, main: bool, captured: bool) {
        if let Some(boss) = &mut self.world.boss {
            boss.defeated = true;
        }
        self.sfx("bossDown");
        self.out.push(Out::Flash("#ffffff", 0.8));
        self.world.clear_all_bullets(true);
        if captured && let Some(p) = self.world.players.get_mut(self.local_slot) {
            p.spells_captured += 1;
        }
        self.maybe_comment("bossDefeat", None);
        self.world.boss = None;
        self.go(if main { Phase::PostDialogue } else { Phase::Bridge });
    }

    // ── phases and dialogue ──

    fn go(&mut self, phase: Phase) {
        if self.is_host {
            self.command(Payload::Phase { t: "phase", phase: phase.word() });
        }
        self.apply_phase(phase);
    }

    fn apply_phase(&mut self, phase: Phase) {
        self.phase = phase;
        self.phase_frame = 0;
        self.waves_spawned = 0;
        match phase {
            Phase::PreDialogue => self.start_dialogue(false),
            Phase::PostDialogue => self.start_dialogue(true),
            Phase::Midboss | Phase::Boss => self.world.boss = None,
            Phase::StageClear => {
                self.set_banner(Some(("Stage Clear", data::stage(self.stage_index).name.0)));
                self.sfx("menuSelect");
            }
            _ => {}
        }
    }

    fn start_dialogue(&mut self, post: bool) {
        self.dialogue_post = post;
        self.dialogue_index = 0;
        self.show_line();
    }

    fn beat(&self) -> Option<&'static data::StoryBeat> {
        let story = data::GAME.story.get(self.stage_index)?;
        Some(if self.dialogue_post { &story.post } else { &story.pre })
    }

    fn lines(&self) -> usize {
        self.beat().map_or(0, |beat| beat.lines.len())
    }

    fn show_line(&mut self) {
        let Some((beat, line)) = self.beat().and_then(|b| Some((b, b.lines.get(self.dialogue_index)?))) else {
            self.set_dialogue(None);
            return;
        };
        let lead = self.local().map_or(CharId::Bllm, |p| p.char_id);
        let player = line.speaker == Speaker::Player;
        self.set_dialogue(Some(Dialogue {
            left: player,
            speaker: if player { data::character(lead).name.0 } else { line.name.unwrap_or(beat.boss_name).0 },
            char_id: player.then_some(lead),
            boss_sprite: data::stage(self.stage_index).boss.boss_sprite.0,
            text: line.text.0,
            index: self.dialogue_index,
            total: beat.lines.len(),
        }));
    }

    fn request_advance(&mut self) {
        if self.is_host {
            self.advance_dialogue();
        } else {
            self.send(Relay { k: "advance", slot: None, d: None });
        }
    }

    fn advance_dialogue(&mut self) {
        self.dialogue_index += 1;
        self.command(Payload::Dialogue { t: "dlgAdvance", index: self.dialogue_index });
        if self.dialogue_index >= self.lines() {
            self.end_dialogue();
        } else {
            self.show_line();
        }
    }

    fn end_dialogue(&mut self) {
        self.set_dialogue(None);
        self.sfx("menuSelect");
        self.apply_phase(if self.dialogue_post { Phase::StageClear } else { Phase::Boss });
    }

    // ── stages and the end ──

    /// Also for the traces, which begin some runs further on.
    pub fn enter_stage(&mut self, index: usize) {
        self.stage_index = index;
        self.world.theme_colors = data::theme(index).bullet_colors.0;
        self.out.push(Out::Stage { index, theme: data::stage(index).boss.theme_index });
        self.apply_phase(Phase::Intro);
    }

    fn end(&mut self, won: bool) {
        self.phase = Phase::Done;
        self.out.push(Out::Music(if won { "victory" } else { "gameover" }));
        self.maybe_comment(if won { "victory" } else { "gameOver" }, None);
        self.begin_ending(won);
    }

    fn burst_at(&self) -> (f64, f64) {
        let p = self.local().or_else(|| self.world.players.iter().find(|p| p.is_local));
        p.map_or((PLAYFIELD_W / 2.0, PLAYFIELD_H - 56.0), |p| (p.render_x, p.render_y))
    }

    fn random(&mut self) -> f64 {
        mulberry32(&mut self.dice)
    }

    /// Puffs that keep the burst going.
    fn death_sparks(&mut self, cleared: bool) {
        let (x, y) = self.burst_at();
        let main = if cleared { "#ffe9a0" } else { "#ff6b8a" };
        for i in 0..6 {
            let a = self.random() * math::PI * 2.0;
            let speed = 1.0 + self.random() * 2.4;
            let at_x = x + (self.random() * 2.0 - 1.0) * 14.0;
            let at_y = y + (self.random() * 2.0 - 1.0) * 14.0;
            let color = if i % 2 == 1 { "#ffffff" } else { main };
            let size = 2.0 + self.random() * 2.5;
            let ttl = 22.0 + self.random() * 16.0;
            let (vx, vy) = (cos(a) * speed, sin(a) * speed);
            self.world.spawn_effect(EffectKind::Spark, at_x, at_y, color, size, ttl, vx, vy);
        }
    }

    /// The local ship bursts over a still field before the results. Looks only.
    fn begin_ending(&mut self, cleared: bool) {
        if self.ending.is_some() {
            return;
        }
        let (x, y) = self.burst_at();
        self.world.clear_all_bullets(false);
        let main = if cleared { "#ffe9a0" } else { "#ff6b8a" };
        self.world.spawn_effect(EffectKind::Death, x, y, main, 64.0, 48.0, 0.0, 0.0);
        self.world.spawn_effect(EffectKind::Spell, x, y, "#ffffff", 78.0, 42.0, 0.0, 0.0);
        self.world.spawn_effect(EffectKind::Pop, x, y, main, 30.0, 26.0, 0.0, 0.0);
        for i in 0..52 {
            let a = (math::PI * 2.0 * f64::from(i)) / 52.0 + self.random() * 0.25;
            let speed = 1.4 + self.random() * 3.6;
            let color = if i % 3 == 0 { "#ffffff" } else { main };
            let size = 2.5 + self.random() * 3.0;
            let ttl = 28.0 + self.random() * 26.0;
            let (vx, vy) = (cos(a) * speed, sin(a) * speed);
            self.world.spawn_effect(EffectKind::Spark, x, y, color, size, ttl, vx, vy);
        }
        self.out.push(Out::Flash(if cleared { "#ffffff" } else { "#ff5577" }, if cleared { 0.8 } else { 0.95 }));
        self.sfx(if cleared { "bossDown" } else { "death" });
        self.ending = Some((cleared, if cleared { 78 } else { 96 }));
    }
}
