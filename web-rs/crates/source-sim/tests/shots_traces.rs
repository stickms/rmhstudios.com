//! Hitboxes and lag compensation against the TypeScript's (`traces/shots.ts`).

mod support;

use source_sim::Vec3;
use source_sim::game::hitboxes::*;
use source_sim::game::lagcomp::*;
use support::*;

#[test]
fn hitboxes() {
    for (i, case) in list(&fixture("shots")["hits"]).iter().enumerate() {
        let a = nums(&case["in"]);
        let v = |at: usize| Vec3::new(a[at], a[at + 1], a[at + 2]);
        let set = hitbox_set(a[4] as i32, a[5] != 0.0);
        let got = trace_hitbox_set(v(0), a[3], set, v(6), v(9))
            .map(|h| vec![h.fraction, f64::from(h.group), h.normal.x, h.normal.y, h.normal.z])
            .unwrap_or_default();
        assert_eq!(got, nums(&case["out"]), "trace {i}");
    }
}

#[test]
fn lag_compensation() {
    for run in list(&fixture("shots")["lag"]) {
        let mut comp = LagCompensation::default();
        for (step, s) in list(&run["steps"]).iter().enumerate() {
            let tick = step as i64 + 1;
            let now: Vec<(Pose, bool)> = list(&s["moves"])
                .iter()
                .map(|m| {
                    let m = nums(m);
                    (Pose { origin: Vec3::new(m[0], m[1], m[2]), yaw: m[3], ducked: m[4] != 0.0 }, m[5] != 0.0)
                })
                .collect();
            for (i, &(pose, alive)) in now.iter().enumerate() {
                comp.record(i + 1, tick as f64 * 0.015, pose, alive);
            }
            let reset = num(&s["reset"]) as usize;
            if reset != 0 {
                comp.reset(reset);
            }
            let target = comp.target_time(tick, num(&s["cmdTick"]) as i64, num(&s["lerp"]) as i64, num(&s["latency"]));
            let mut h = vec![target];
            for (i, &(pose, alive)) in now.iter().enumerate() {
                // The shooter is player 1; the dead stay where they are.
                let seen = if i == 0 || !alive { None } else { comp.backtrack(i + 1, pose.origin, target) };
                let p = seen.unwrap_or(pose);
                h.extend([p.origin.x, p.origin.y, p.origin.z, p.yaw, f64::from(u8::from(p.ducked))]);
            }
            assert_eq!(f64::from(hash(&h)), num(&s["hash"]), "seed {} tick {tick}", run["seed"]);
        }
    }
}
