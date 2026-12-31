//! Players with loadouts beyond stock against the TypeScript's `GameWorld` (`traces/unlocks.ts`), tick by tick.
//! `DEBUG=run,tick` prints a tick.

#[path = "support/matches.rs"]
mod matches;
mod support;

#[test]
fn every_tick_is_the_typescripts() {
    let reached = matches::replay("unlocks");
    println!("{reached:?}");
    for kind in ["damage", "death", "spawn", "sound", "effect"] {
        assert!(reached.get(kind).is_some_and(|&n| n > 20), "{kind}: {reached:?}");
    }
}
