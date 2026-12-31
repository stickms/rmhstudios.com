//! Whole worlds against `traces/world.ts`: the state after every tick, equal to the bit.

mod support;

use serde_json::Value;
use source_formats::math::vec3;
use source_sim::types::UserCmd;
use source_sp::constants::SpGame;
use source_sp::player::{Portalgun, SpUserCmd};
use source_sp::world::{SpWorld, SpWorldInit};
use std::rc::Rc;
use std::sync::Arc;
use support::game::FakeAssets;
use support::state::{hash_text, state_text};
use support::*;

/// What the first tick that differs says on both sides, line by line, when the recording has the text.
fn difference(ours: &str, theirs: Option<&Value>) -> String {
    let Some(theirs) = theirs else { return "record it with DETAIL to see what".into() };
    let mut out = String::new();
    let (a, b): (Vec<_>, Vec<_>) = (ours.lines().collect(), text(theirs).lines().collect());
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).unwrap_or(&""), b.get(i).unwrap_or(&""));
        if x != y {
            out += &format!("\n  rust {x}\n  ts   {y}");
            if out.len() > 2500 {
                break;
            }
        }
    }
    out
}

fn run(files: &Value, r: &Value, detail: &[Value]) -> Result<usize, (usize, String)> {
    let game = SpGame::from_id(text(&r["game"])).unwrap();
    let assets = Rc::new(FakeAssets::new(game, files));
    let mut w = SpWorld::new(SpWorldInit {
        seed: num(&r["seed"]) as i32,
        transition: (!r["transition"].is_null()).then(|| serde_json::from_value(r["transition"].clone()).unwrap()),
        ..SpWorldInit::new(game, "made", Arc::new(build_bsp(&r["map"])), assets)
    });
    if r["armed"].as_bool().unwrap() {
        w.p_mut().has_suit = true;
        if game == SpGame::Portal {
            w.p_mut().portalgun = Some(Portalgun { can_fire1: true, can_fire2: true, next_fire: 0.0 });
        }
    }
    let hashes = nums(&r["hashes"]);
    // `PAST=1` goes on where the recording ends early.
    let past = std::env::var("PAST").is_ok();
    let mut n = 0;
    let check = |w: &mut SpWorld, n: usize| {
        let events = w.drain_events();
        let s = state_text(w, &events);
        if f64::from(hash_text(&s)) == hashes[n] { Ok(()) } else { Err((n, difference(&s, detail.get(n)))) }
    };
    check(&mut w, n)?;
    let mut inputs = list(&r["inputs"]).iter().peekable();
    let mut yaw = w.p().eye_angles.y;
    for c in list(&r["cmds"]) {
        let c = nums(c);
        for i in 0..c[0] as usize {
            n += 1;
            // The TypeScript gave up here (its stack, or Rapier) or took too long.
            if n >= hashes.len() && !past {
                return Ok(hashes.len());
            }
            while let Some(i) = inputs.next_if(|i| num(&i[0]) as usize <= n) {
                let by = (num(&i[5]) != 0.0).then_some(w.player);
                w.fire_input(text(&i[1]), text(&i[2]), text(&i[3]), num(&i[4]), by);
            }
            yaw += c[6];
            let first = i == 0;
            let cmd = UserCmd {
                command_number: n as i32,
                tick_count: n as i32,
                view_angles: vec3(c[7], yaw, 0.0),
                forward_move: c[1],
                side_move: c[2],
                up_move: c[3],
                buttons: c[4] as u32 | if first { c[5] as u32 } else { 0 },
                ..UserCmd::default()
            };
            let impulse = if first { c[8] as i32 } else { 0 };
            w.step((first || c[9] == 0.0).then_some(SpUserCmd { cmd, impulse }));
            if n < hashes.len() {
                check(&mut w, n)?;
            }
        }
    }
    Ok(hashes.len())
}

#[test]
fn worlds_run_as_the_typescript_runs_them() {
    let f = fixture("world");
    let (mut equal, mut total, mut wrong) = (0, 0, Vec::new());
    for r in list(&f["runs"]) {
        total += list(&r["hashes"]).len();
        let detail = r["detail"].as_array().map_or(&[][..], Vec::as_slice);
        let name = format!("run {} ({})", num(&r["run"]), text(&r["part"]));
        let result = std::panic::catch_unwind(|| run(&f["game"], r, detail));
        match result {
            Ok(Ok(n)) => equal += n,
            Ok(Err((n, what))) => {
                equal += n;
                wrong.push(format!("{name}: tick {n} differs: {what}"));
            }
            Err(_) => wrong.push(format!("{name}: panicked")),
        }
    }
    println!("{equal} of {total} ticks equal");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
