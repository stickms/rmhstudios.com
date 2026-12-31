//! A fresh run can pull all three levers of the Slot Vault: walked from the door, on its own feet. The first once stood
//! where Vesper and the plaque took every E press, and without it there is no second Vault Key.

use house_always_wins::engine::Input;
use house_always_wins::engine::ng::Meta;
use house_always_wins::engine::save::Run;
use house_always_wins::engine::sim::Sim;

fn step(sim: &mut Sim, held: &[&str], pressed: &[&str]) {
    let keys = |of: &[&str]| of.iter().map(|k| (*k).to_owned()).collect();
    sim.frame(&Input { held: keys(held), pressed: keys(pressed) }, 1.0 / 60.0);
}

#[test]
fn every_lever_is_pulled_on_the_way_from_the_door() {
    let save = Run {
        intro_seen: true,
        checkpoint_room: "slotVault".to_owned(),
        checkpoint_id: "fromLobby".to_owned(),
        ..Run::default()
    };
    let mut sim = Sim::new(save, Meta::default());
    sim.start();

    let mut pulled: Vec<&str> = Vec::new();
    let (mut read, mut met, mut last) = (false, false, f64::MAX);
    for _ in 0..1200 {
        let prompt = sim.world.prompt.clone().unwrap_or_default();
        read |= prompt == "Press E — read";
        met |= prompt == "Press E — talk to Vesper";
        // To the next lever from the door's side, then on to the far wall.
        let next = ["lv3", "lv2", "lv1"].into_iter().find(|id| !pulled.contains(id));
        let to = next.map_or(16.0, |id| sim.world.ents.iter().find(|e| e.id == id).expect(id).x + 8.0);
        let (x, grounded) = (sim.world.player.x, sim.world.player.grounded);
        let off = to - (x + 5.0);
        if let Some(id) = next
            && grounded
            && off.abs() < 8.0
            && prompt == "Press E — pull lever"
        {
            for _ in 0..2 {
                step(&mut sim, &["KeyE"], &["KeyE"]);
                step(&mut sim, &[], &[]);
            }
            let reel = id.replace("lv", "reel");
            assert_eq!(sim.world.ents.iter().find(|e| e.id == reel).map(|e| e.sym), Some(2.0), "{id}");
            pulled.push(id);
            continue;
        }
        // Towards it, with a jump where a step is in the way.
        let way = if off < 0.0 { "KeyA" } else { "KeyD" };
        let stuck = grounded && off.abs() >= 8.0 && x == last;
        last = x;
        if stuck {
            step(&mut sim, &[way, "Space"], &["Space"]);
            for _ in 0..12 {
                step(&mut sim, &[way, "Space"], &[]);
            }
        } else if off.abs() >= 8.0 {
            step(&mut sim, &[way], &[]);
        } else {
            step(&mut sim, &[], &[]);
        }
    }
    assert_eq!(pulled, ["lv3", "lv2", "lv1"]);
    assert!(read && met, "the plaque and Vesper are still met");
    assert!(sim.save.flag("puzzle:slotPuzzle"));
}
