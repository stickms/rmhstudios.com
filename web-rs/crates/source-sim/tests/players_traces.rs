//! Players with stock loadouts (movement, the weapon base, damage, death, healing, respawning) against
//! the TypeScript's `GameWorld` (`traces/players.ts`), tick by tick. `DEBUG=seed,tick` prints a tick.

#[path = "support/matches.rs"]
mod matches;
mod support;

#[test]
fn every_tick_is_the_typescripts() {
    let reached = matches::replay("players");
    println!("{reached:?}");
    for kind in ["damage", "death", "spawn", "team", "sound", "effect", "pickup"] {
        assert!(reached.get(kind).is_some_and(|&n| n > 20), "{kind}: {reached:?}");
    }
}
