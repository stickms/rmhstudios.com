//! The engine is the TypeScript one: `pnpm games:traces dream-rift 1000` plays that many runs in both. The state is too
//! large to write out after every act, so each side hashes it, every number by its bits (`trace.ts`).

use std::io::{BufRead, BufReader};
use std::path::Path;

use dream_rift::engine::assist::{self, Settings};
use dream_rift::engine::data::{CharId, Difficulty};
use dream_rift::engine::director::{Options, Out, Roster, Run, Target};
use dream_rift::engine::keys::Poll;
use dream_rift::engine::lobby::Heard;
use dream_rift::engine::world::Input;
use serde_json::{Value, json};

struct Digest(u32);

impl Digest {
    fn new() -> Self {
        Self(0x811c_9dc5)
    }
    fn byte(&mut self, b: u8) {
        self.0 = (self.0 ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    fn n(&mut self, v: f64) {
        if v.is_nan() {
            return self.byte(0xfe);
        }
        for b in (if v == 0.0 { 0.0 } else { v }).to_le_bytes() {
            self.byte(b);
        }
    }
    fn all(&mut self, values: &[f64]) {
        for &v in values {
            self.n(v);
        }
    }
    fn s(&mut self, word: &str) {
        for b in word.bytes() {
            self.byte(b);
        }
        self.byte(0xff);
    }
    fn none(&mut self) {
        self.byte(0xfd);
    }
    fn value(&mut self, v: &Value) {
        match v {
            Value::Null => self.none(),
            Value::Bool(b) => self.n(f64::from(u8::from(*b))),
            Value::Number(n) => self.n(n.as_f64().unwrap_or(f64::NAN)),
            Value::String(s) => self.s(s),
            _ => panic!("no token"),
        }
    }
}

fn b(v: bool) -> f64 {
    f64::from(u8::from(v))
}

fn said(run: &mut Run) -> u32 {
    let mut d = Digest::new();
    for out in run.out.drain(..) {
        match out {
            Out::Sfx(name) => {
                d.s("sfx");
                d.s(name);
            }
            Out::Music(track) => {
                d.s("music");
                d.s(track);
            }
            Out::Send(relay) => {
                let msg = serde_json::to_value(&relay).unwrap();
                d.s("send");
                d.s(relay.k);
                d.n(relay.slot.map_or(-1.0, |s| s as f64));
                for (key, value) in msg["d"].as_object().into_iter().flatten() {
                    d.s(key);
                    d.value(value);
                }
            }
            Out::Comment { text, color } => {
                d.s("comment");
                d.s(&text);
                d.s(&color);
            }
            Out::Flash(color, amount) => {
                d.s("flash");
                d.s(color);
                d.n(amount);
            }
            Out::Stage { index, theme } => {
                d.s("stage");
                d.all(&[index as f64, theme as f64]);
            }
            Out::BossSheet(key) => {
                d.s("sheet");
                d.s(key);
            }
            // Not said to anything the TypeScript trace hears.
            Out::Reached(_) => {}
            Out::Banner(banner) => {
                d.s("banner");
                match banner {
                    Some((title, subtitle)) => {
                        d.s(title);
                        d.s(subtitle);
                    }
                    None => {
                        d.none();
                        d.none();
                    }
                }
            }
            Out::Dialogue(line) => {
                d.s("dialogue");
                match line {
                    Some(v) => {
                        d.s(if v.left { "left" } else { "right" });
                        d.s(v.speaker);
                        match v.char_id {
                            Some(c) => d.s(c.word()),
                            None => d.none(),
                        }
                        d.s(v.boss_sprite);
                        d.s(v.text);
                        d.all(&[v.index as f64, v.total as f64]);
                    }
                    None => d.none(),
                }
            }
            Out::Practiced(o) => {
                d.s("practiced");
                d.n(o.target.stage as f64);
                d.s(if o.target.boss { "boss" } else { "mid" });
                d.all(&[o.target.card as f64, b(o.captured)]);
                d.s(match o.reason {
                    dream_rift::engine::director::Reason::Captured => "captured",
                    dream_rift::engine::director::Reason::Timeout => "timeout",
                    dream_rift::engine::director::Reason::Died => "died",
                });
            }
            Out::Finished(v) => {
                d.s("result");
                d.all(&[b(v.cleared), v.stage_reached as f64, v.score, v.graze.into(), v.spells_captured.into()]);
                d.n(v.deaths.into());
                d.s(v.character.word());
                d.s(v.difficulty.word());
                for p in &v.players {
                    d.n(p.slot as f64);
                    d.s(&p.name);
                    d.n(p.score);
                    d.s(p.char_id.word());
                }
                d.all(&[v.combined_score, v.time_survived, v.players.len() as f64, b(v.is_host)]);
            }
        }
    }
    d.0
}

fn digest(run: &mut Run, paused: bool) -> Value {
    let mut d = Digest::new();
    let w = &run.world;
    for p in &w.players {
        d.all(&[p.slot as f64, p.x, p.y, p.lives, p.bombs, p.power, p.graze.into(), p.score, p.point_items.into()]);
        d.all(&[p.hitbox_r, p.invuln.into(), p.deathbomb_window.into(), p.bomb_active.into(), b(p.dead)]);
        d.all(&[p.respawn_timer.into(), b(p.focus), b(p.firing), p.shot_cd, p.render_x, p.render_y]);
        d.all(&[p.prev_render_x, p.prev_render_y, p.move_dir, p.deaths.into(), p.spells_captured.into()]);
        d.n(p.anim_time.into());
    }
    for o in w.bullets.iter() {
        d.all(&[o.x, o.y, o.prev_x, o.prev_y, o.vx, o.vy, o.speed, o.angle, o.accel, o.angular_vel]);
        d.all(&[o.min_speed, o.max_speed, o.radius, o.draw_radius]);
        d.s(o.shape.word());
        d.s(o.color.word());
        d.all(&[o.age.into(), o.ttl.into(), o.grazed_mask.into(), o.spin, o.dying.into()]);
    }
    for o in w.shots.iter() {
        d.all(&[o.x, o.y, o.prev_x, o.prev_y, o.vx, o.vy, o.damage, o.radius, o.owner_slot as f64]);
        d.s(o.kind.word());
        d.s(o.color.word());
        d.all(&[b(o.homing), o.target_id.into(), o.age.into(), o.pierce.into()]);
    }
    for o in w.items.iter() {
        d.all(&[o.x, o.y, o.prev_x, o.prev_y, o.vx, o.vy]);
        d.s(o.kind.word());
        d.all(&[o.age.into(), b(o.attracted), o.value]);
    }
    for e in w.enemies.iter() {
        d.all(&[e.id.into(), e.x, e.y, e.prev_x, e.prev_y, e.hp, e.max_hp, e.radius]);
        d.s(e.variant.word());
        d.s(e.color.word());
        d.all(&[e.age.into(), e.lifetime, e.enter_x, e.enter_y, e.hold_frames, e.exit_dir, e.speed]);
        d.s(e.pattern);
        d.all(&[b(e.dead), e.hit_flash.into()]);
    }
    for e in w.effects.iter() {
        d.all(&[e.x, e.y, e.prev_x, e.prev_y, e.vx, e.vy, e.age.into(), e.ttl]);
        d.s(e.kind.word());
        d.s(&e.color);
        d.n(e.size);
    }
    match &w.boss {
        Some(o) => {
            d.all(&[o.x, o.y, o.prev_x, o.prev_y, o.target_x, o.target_y, o.hp, o.phase_max_hp]);
            d.all(&[o.phase_index as f64, o.phase_start_frame as f64, o.time_left_frames, o.theme_index as f64]);
            d.all(&[b(o.defeated), o.intro_frames.into(), o.move_timer.into(), o.hit_flash.into()]);
            d.s(o.name);
        }
        None => d.none(),
    }
    let n = [w.bullets.len(), w.shots.len(), w.items.len(), w.enemies.len(), w.effects.len()];
    let frame = w.frame;
    d.all(&[w.rng.0.into(), b(w.boss_vulnerable), run.stage_index as f64]);
    d.s(run.phase.word());
    d.all(&[run.phase_frame.into(), run.run_frames as f64, run.net_tick as f64, run.pending_peer_damage]);
    d.all(&[run.dialogue_index as f64, run.enemy_id.into(), run.next_graze.into(), run.next_score]);
    d.all(&[run.comment_salt.into(), run.ambient_timer.into(), run.hi_score, b(paused)]);
    d.all(&[run.ending.map_or(-1.0, |e| e.1.into()), b(run.ending.is_some_and(|e| e.0))]);
    let phase = run.phase.word();
    json!({ "f": frame, "h": d.0, "n": n, "p": phase, "s": said(run) })
}

fn word<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

fn start(config: &Value) -> Run {
    let number = |key: &str| config[key].as_f64().unwrap();
    let roster = config["roster"].as_array().unwrap().iter().map(|r| Roster {
        slot: word(&r["slot"]),
        user_id: word(&r["userId"]),
        name: word(&r["name"]),
        char_id: word::<CharId>(&r["charId"]),
        is_local: word(&r["isLocal"]),
    });
    let practice = config["practice"].as_object().map(|p| Target {
        stage: word(&p["stage"]),
        boss: p["boss"] == "boss",
        card: word(&p["card"]),
    });
    let flags = match &config["settings"] {
        Value::Null => assist::NONE,
        settings => assist::solo(&word::<Settings>(settings)),
    };
    let options = Options {
        difficulty: word::<Difficulty>(&config["difficulty"]),
        seed: word(&config["seed"]),
        roster: roster.collect(),
        is_host: word(&config["isHost"]),
        local_slot: word(&config["localSlot"]),
        hi_score: number("hiScore"),
        run_id: None,
        practice,
        solo: word(&config["solo"]),
        dice: word(&config["dice"]),
    };
    let mut run = Run::new(options, flags);
    if number("stage") > 0.0 {
        run.enter_stage(number("stage") as usize);
    }
    for p in &mut run.world.players {
        if config["invulnerable"] == true {
            p.invuln = 1_000_000;
        }
        p.lives = number("lives");
        p.power = number("power");
        p.bombs = number("bombs");
    }
    run.out.clear();
    run
}

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    let named = std::env::var("TRACES").unwrap_or_else(|_| file.display().to_string());
    let (mut games, mut acts, mut frames) = (0, 0, 0i64);
    let (mut finished, mut cards) = (0, std::collections::BTreeSet::new());
    for file in named.split(':') {
        let open = std::fs::File::open(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        for line in BufReader::new(open).lines() {
            let game: Value = serde_json::from_str(&line.unwrap()).unwrap();
            let mut run = start(&game["start"]);
            let mut paused = false;
            let all = game["acts"].as_array().unwrap();
            for (i, entry) in all.iter().enumerate() {
                let (act, expected) = (&entry[0], entry[1].as_u64().unwrap());
                if let Some(msg) = act.get("hear") {
                    let msg: Heard = kit::json::read(&msg.to_string()).expect("a message");
                    run.hear(&msg);
                } else {
                    let act = &act["run"];
                    let k = act["keys"].as_u64().unwrap();
                    let on = |bit: u64| k & bit != 0;
                    let frame = Input {
                        up: on(1),
                        down: on(2),
                        left: on(4),
                        right: on(8),
                        shot: on(16),
                        bomb: on(32),
                        focus: on(64),
                    };
                    for f in 0..act["n"].as_u64().unwrap() {
                        let poll = Poll {
                            frame,
                            pause_pressed: f == 0 && act["pause"] == true,
                            advance_pressed: act["advance"] == true,
                        };
                        run.tick(&poll, &mut paused);
                    }
                    if paused && act["unpause"] == true {
                        paused = false;
                    }
                }
                for out in &run.out {
                    match out {
                        Out::Finished(_) | Out::Practiced(_) => finished += 1,
                        Out::Reached(t) => drop(cards.insert(t.id())),
                        _ => {}
                    }
                }
                let got = digest(&mut run, paused);
                let text = got.to_string();
                let hash = text.bytes().fold(0x811c_9dc5u32, |h, c| (h ^ u32::from(c)).wrapping_mul(0x0100_0193));
                if u64::from(hash) != expected {
                    let end = if i + 1 == all.len() { game["end"].to_string() } else { "not kept".into() };
                    panic!(
                        "seed {}, act {i} of {}: {act}\n  Rust {text}\n  TypeScript {end}\n  start {}",
                        game["seed"],
                        all.len(),
                        game["start"]
                    );
                }
                acts += 1;
            }
            frames += run.world.frame;
            games += 1;
        }
    }
    println!(
        "{games} games, {acts} acts, {frames} frames, {finished} ended, {} cards met: every state is the TypeScript \
         engine's",
        cards.len()
    );
    assert!(games > 0);
}
