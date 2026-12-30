//! The pure functions against what the TypeScript answered (`trace.ts`), and rolls that must come out as bowling does.

use kit::Hands;
use serde_json::Value;

use super::geometry::{LANE_LENGTH, hook_force, pin_spots, pin_standing, release};
use super::swing::{Sample, Swing};
use super::{Event, Lane, Msg, Phase};

fn f(value: &Value) -> f64 {
    value.as_f64().unwrap_or_else(|| panic!("not a number: {value}"))
}

fn three(value: &Value) -> [f64; 3] {
    [f(&value[0]), f(&value[1]), f(&value[2])]
}

#[track_caller]
fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-11 * b.abs().max(1.0), "Rust {a}, TypeScript {b}");
}

#[test]
fn the_same_answers_as_script() {
    let cases: Value = serde_json::from_str(include_str!("cases.json")).unwrap();
    let list = |name: &str| cases[name].as_array().unwrap().clone();
    for (spot, script) in pin_spots().iter().zip(list("spots")) {
        close(spot[0], f(&script[0]));
        close(spot[1], f(&script[1]));
    }
    for case in list("releases") {
        let i = &case["input"];
        let shot = release(f(&i[0]), f(&i[1]), f(&i[2]), f(&i[3]));
        let ours = [shot.position, shot.velocity, shot.angular];
        for (ours, name) in ours.into_iter().zip(["position", "velocity", "angular"]) {
            for (a, b) in ours.into_iter().zip(three(&case["out"][name])) {
                close(a, b);
            }
        }
        close(shot.radius, f(&case["out"]["radius"]));
    }
    for case in list("hooks") {
        close(hook_force(f(&case["spin"]), case["onLane"].as_bool().unwrap()), f(&case["out"]));
    }
    let mut up = 0;
    for case in list("pins") {
        let q = &case["turn"];
        let standing = pin_standing([f(&q[0]), f(&q[1]), f(&q[2]), f(&q[3])], three(&case["at"]));
        assert_eq!(standing, case["out"].as_bool().unwrap(), "{case}");
        up += usize::from(standing);
    }
    assert!(up > 20 && up < 180, "{up} of 200 standing says little");
    let mut throws = 0;
    for run in list("swings") {
        let mut swing = Swing::default();
        for step in run.as_array().unwrap() {
            let s = &step["sample"];
            if step["reset"].as_bool().unwrap() {
                swing.reset();
            }
            let out = swing.feed(&Sample {
                x: f(&s["x"]),
                y: f(&s["y"]),
                z: f(&s["z"]),
                gravity_free: s["gravityFree"].as_bool().unwrap(),
                twist: f(&s["twist"]),
                t: f(&s["t"]),
            });
            assert_eq!(out.is_some(), !step["out"].is_null(), "{step}");
            if let Some(out) = out {
                throws += 1;
                close(out.power, f(&step["out"]["power"]));
                close(out.spin, f(&step["out"]["spin"]));
                close(out.peak, f(&step["out"]["peak"]));
            }
            close(swing.peak, f(&step["peak"]));
            close(swing.gy, f(&step["gy"]));
            assert_eq!(swing.swinging, step["swinging"].as_bool().unwrap());
        }
    }
    assert!(throws > 30, "only {throws} throws");
}

/// Rolls a ball with these settings and returns the pins it took.
fn roll(lane: &mut Lane, aim: f64, power: f64, spin: f64) -> u32 {
    let had = lane.down();
    (lane.aim, lane.power, lane.spin) = (aim, power, spin);
    assert!(!lane.roll().is_empty());
    for _ in 0..1200 {
        lane.step(1.0 / 60.0);
        if lane.phase != Phase::Rolling {
            return lane.down() - had;
        }
    }
    panic!("a roll that never ends");
}

#[test]
fn a_rack_left_alone_stands_and_sleeps() {
    let mut lane = Lane::new(0.105, false, false);
    for _ in 0..600 {
        lane.step(1.0 / 60.0);
    }
    assert!(!lane.moving(), "it never comes to rest");
    for (i, [x, z]) in pin_spots().iter().enumerate() {
        let pin = lane.world.bodies[i + 1].as_ref().unwrap();
        assert!(pin_standing(pin.turn.array(), pin.at.array()));
        assert!((pin.at.0 - x).abs() < 0.01 && (pin.at.2 - LANE_LENGTH - z).abs() < 0.01, "pin {i} at {:?}", pin.at);
        assert!((pin.at.1 - 0.1905).abs() < 0.004, "pin {i} at height {}", pin.at.1);
    }
}

/// Prints what a spread of rolls does: `cargo test -p temple-of-joy spread -- --nocapture`.
#[test]
fn a_spread_of_rolls_counts_like_bowling() {
    let mut counts = [0_u32; 11];
    let mut sum = 0;
    let mut n = 0;
    for globes in [0, 8] {
        let radius = 0.105 + f64::from(u32::clamp(globes, 1, 8) - 1) * 0.007;
        for aim in [-0.6, -0.3, -0.12, 0.0, 0.12, 0.3, 0.6] {
            for spin in [-0.5, 0.0, 0.5] {
                for power in [0.35, 0.62, 1.0] {
                    let mut lane = Lane::new(radius, false, false);
                    let down = roll(&mut lane, aim, power, spin);
                    counts[down as usize] += 1;
                    sum += down;
                    n += 1;
                }
            }
        }
    }
    println!("pins down over {n} first balls: {counts:?}, mean {:.2}", f64::from(sum) / f64::from(n));
    let mean = f64::from(sum) / f64::from(n);
    assert!((3.0..9.0).contains(&mean), "mean {mean}");
    assert!(counts[10] > 0, "no strike at all");
    assert!(counts[10] < n / 2, "a strike is too easy");
}

#[test]
fn a_straight_ball_runs_down_the_lane_and_a_hook_curves() {
    let end = |spin: f64| {
        let mut lane = Lane::new(0.105, false, false);
        (lane.power, lane.spin) = (0.62, spin);
        lane.roll();
        for _ in 0..3600 {
            lane.step(1.0 / 60.0);
            let ball = lane.world.bodies[0].as_ref().unwrap();
            if ball.at.2 > LANE_LENGTH - 1.0 {
                return (ball.at.0, lane.phase);
            }
        }
        panic!("the ball did not arrive");
    };
    assert!(end(0.0).0.abs() < 0.02, "{}", end(0.0).0);
    let (right, left) = (end(1.0).0, end(-1.0).0);
    println!("full hook ends at {right:.3} and {left:.3} m from the middle");
    assert!(right > 0.05 && left < -0.05);
}

#[test]
fn a_frame_from_first_ball_to_bank() {
    let mut lane = Lane::new(0.105, true, false);
    let first = roll(&mut lane, 0.9, 1.0, 0.0);
    assert!(first < 10);
    assert_eq!((lane.phase, lane.ball, lane.first_ball), (Phase::Between, 2, first));
    assert_eq!(lane.world.bodies.iter().flatten().count(), 11 - first as usize, "a pin that is down leaves");
    let second = roll(&mut lane, 0.0, 0.62, 0.0);
    assert_eq!(lane.phase, Phase::Done);
    assert_eq!(lane.update(Msg::Bank)[1], Event::Bank { down: first + second, first_ball: first });
    assert!(lane.update(Msg::Roll).is_empty());
}

#[test]
fn a_swipe_rolls_and_a_tap_keeps_the_settings() {
    let mut lane = Lane::new(0.105, false, false);
    lane.view = (400.0, 300.0);
    let hands = |x: f64, y: f64, down: bool| Hands { at: Some((x, y)), down, ..Hands::default() };
    lane.update(Msg::Down);
    lane.frame(0.0, &hands(200.0, 250.0, true), &[]);
    lane.frame(16.0, &hands(200.0, 248.0, false), &[]);
    assert_eq!((lane.phase, lane.power, lane.aim), (Phase::Aim, 0.62, 0.0));
    lane.update(Msg::Down);
    lane.frame(100.0, &hands(200.0, 250.0, true), &[]);
    lane.frame(150.0, &hands(234.0, 160.0, true), &[]);
    assert!((lane.aim - 0.25).abs() < 1e-9 && (lane.power - 0.6).abs() < 1e-9);
    let events = lane.frame(166.0, &hands(234.0, 160.0, false), &[]);
    assert_eq!(events.first(), Some(&Event::Sound("strike")));
    assert_eq!(lane.phase, Phase::Rolling);
    assert!((lane.spin - 34.0 / 50.0 * 1000.0 / 900.0).abs() < 1e-9, "{}", lane.spin);
}

#[test]
fn a_swing_rolls() {
    let mut lane = Lane::new(0.105, true, false);
    lane.update(Msg::Arm);
    let sample = |x: f64, t: f64| Sample { x, gravity_free: true, twist: 130.0, t, ..Sample::default() };
    let events = lane.frame(0.0, &Hands::default(), &[sample(8.0, 1.0), sample(20.0, 20.0), sample(3.0, 40.0)]);
    assert_eq!(events[0], Event::Buzz(&[12, 24, 40]));
    assert_eq!(lane.phase, Phase::Rolling);
    assert!((lane.spin - 0.5).abs() < 1e-9);
}

#[test]
fn the_picture_and_the_markup() {
    let mut lane = Lane::new(0.12, true, false);
    let still = lane.picture(720.0, 340.0);
    assert!(still.len() > 150, "{}", still.len());
    lane.roll();
    for _ in 0..180 {
        lane.step(1.0 / 60.0);
    }
    assert!(lane.picture(360.0, 176.0).len() > 100);
    let html = lane.overlay(|msg| msg, "1h", 60).into_string();
    kit::diff::check(&html).unwrap();
    assert!(html.contains("toj-bowl-view") && html.contains("data-canvas"));
}

/// How far our solver is from the React lane's (`rapier.ts`), over the same 378 first balls: no two solvers count
/// every rack alike, so the spread is what is held.
#[test]
fn about_what_rapier_counts() {
    let rolls: Value = serde_json::from_str(include_str!("rolls.json")).unwrap();
    let rolls = rolls.as_array().unwrap();
    let (mut ours, mut theirs, mut apart, mut aside, mut strikes) = (0.0, 0.0, 0.0, 0.0_f64, (0, 0));
    for case in rolls {
        let mut lane = Lane::new(f(&case["radius"]), false, false);
        (lane.aim, lane.power, lane.spin) = (f(&case["aim"]), f(&case["power"]), f(&case["spin"]));
        lane.roll();
        let mut arrived = None;
        for _ in 0..600 {
            if lane.phase != Phase::Rolling {
                break;
            }
            lane.step(1.0 / 60.0);
            let ball = lane.world.bodies[0].as_ref().unwrap();
            if arrived.is_none() && ball.at.2 > LANE_LENGTH - 1.0 {
                arrived = Some(ball.at.0);
            }
        }
        let (a, b) = (f64::from(lane.down()), f(&case["down"]));
        (ours, theirs, apart) = (ours + a, theirs + b, apart + (a - b).abs());
        strikes = (strikes.0 + u32::from(a == 10.0), strikes.1 + u32::from(b == 10.0));
        if let (Some(a), Some(b)) = (arrived, case["arrived"].as_f64()) {
            aside = aside.max((a - b).abs());
        }
    }
    let n = rolls.len() as f64;
    let (ours, theirs, apart) = (ours / n, theirs / n, apart / n);
    println!("mean pins: ours {ours:.2}, Rapier {theirs:.2}; a roll apart by {apart:.2}; strikes {strikes:?}");
    println!("the ball arrives at most {aside:.3} m aside of Rapier's");
    assert!((ours - theirs).abs() < 0.6, "ours {ours}, Rapier {theirs}");
    assert!(apart < 1.3, "{apart}");
    assert!(aside < 0.05, "{aside}");
}
