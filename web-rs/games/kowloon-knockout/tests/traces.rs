//! The engine, what goes over the hub and the training room are the TypeScript ones:
//! `pnpm games:traces kowloon-knockout 4000` plays that many matches in both.

use std::path::Path;

use kit::json;
use kowloon_knockout::engine::fighter::Input;
use kowloon_knockout::engine::training::{Training, View};
use kowloon_knockout::engine::world::{Outside, World};
use kowloon_knockout::net::protocol::{Decoded, Snapshot, WireInput, decode_snapshot, encode_input, encode_snapshot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
struct Tick {
    inputs: Vec<(u8, Input)>,
    now: f64,
    dice: i32,
    press: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Played {
    world: World,
    /// Every ninth tick, as the host says it and as a guest reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wire: Option<Snapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decoded: Option<Decoded>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sent: Option<Vec<WireInput>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    room: Option<View>,
    /// The match is in the training room.
    training: bool,
    #[serde(skip)]
    controller: Option<Training>,
    #[serde(skip)]
    step: u32,
}

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |had: &Played, tick: &Tick| {
        let mut now = had.clone();
        if now.training && now.controller.is_none() {
            now.controller = Some(Training::new(0, 1));
        }
        let mut inputs = tick.inputs.clone();
        if let Some(room) = &mut now.controller {
            match tick.press.as_deref() {
                Some("record") => room.record(),
                Some("play") => room.play(),
                Some("stop") => room.stop(),
                Some("clear") => room.clear(),
                Some("requestReset") => room.request_reset(),
                Some("toggleHitbox") => room.show_hitbox = !room.show_hitbox,
                _ => {}
            }
            room.before_step(&mut now.world, &mut inputs);
        }
        let mut state = tick.dice;
        let mut rand = || kit::js::mulberry32(&mut state);
        now.world.step(&inputs, &mut Outside { now: tick.now, rand: &mut rand });
        if let Some(room) = &mut now.controller {
            room.after_step(&mut now.world);
        }
        now.wire = now.step.is_multiple_of(9).then(|| encode_snapshot(&now.world, &now.world.events));
        // As it would come: written, and read by the kit.
        now.decoded = now.wire.as_ref().map(|wire| {
            let text = json::write(wire).expect("a snapshot is JSON");
            decode_snapshot(&json::read::<Snapshot>(&text).expect("and is read"))
        });
        now.sent = Some(tick.inputs.iter().map(|(_, cmd)| encode_input(cmd)).collect());
        now.room = now.controller.as_ref().map(Training::view);
        now.step += 1;
        Some(now)
    });
}
