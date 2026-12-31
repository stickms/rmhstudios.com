# Left to do: claude/port-q-tf2-b (the TF2 simulation and server)

- The unlock recording (`traces/unlocks.ts`) uses the items of the TypeScript's two test catalogs, not the whole schema,
  and its players are on a box arena: no map brushes, no water deep enough to stop a flare or a fireball, no payload or
  flag.
- Thin in the recordings: the Rescue Ranger's repair claw and long-range pickup, the Wrangler's rockets (a level 3
  sentry is rare), a double donk, the Manmelter's banked crits, airblasting a jar, a flare, an arrow or an energy ball,
  and the orb destroying projectiles.
- A weapon spec's stats are made when it is given, so a new loadout is the only thing that changes them; a host's
  `Player::set_class_loadout` waits for a respawn or a resupply, as the TypeScript's does.
- Public items carry only defindex and worn: no style, paint, effect, kit or killstreak (a host sets `Player::loadouts`
  with defindexes only).
- Non-stock loadouts: a host sets `Player::loadouts` and `World::catalog` (not in checkpoints); `tf2:loadout` from a
  client stays refused (checkGameLoadout needs the builder's validation), and no bot loadouts.
- TypeScript fault: the Sydney Sleeper's jarate on hit and its mini-crit ask the rifle for `jarateTime`, which no rifle
  has, so neither happens; ported as it is.
- TypeScript fault: the crossbow's heal asks the Medi Gun for `addCharge`, which none has, so a bolt gives no
  ÜberCharge; ported as it is.
- TypeScript fault: a Short Circuit orb is not destroyable, so two orbs never destroy one another; ported as it is.
- TypeScript fault: nothing implements `onPlayerKill`, `meltInFire` or `backstabBlocked`, so those item reactions never
  run.
- Client prediction (`client/net/prediction.ts`): belongs with the Rust client (`tf2-c`); the server does not need it.
- Map effects and props (sounds, sprites, particles, fog, prop_dynamic, prop_physics): the `hl2` batch has taken them;
  none were started here.
- The TypeScript tests of `vitest.tf2.config.ts` were not brought over; the recordings stand in.
- Recorded comparisons are thin for teleporting, upgrading and carrying a building, and no recorded payload run reaches
  a checkpoint.
- The capture overtime check reads the rules' overtime as mirrored once a tick where the rules are not at hand.
- No TypeScript or Rust client speaks to the dedicated server yet, and nothing issues tickets.
- TypeScript fault: `setWinningTeam` ignores `switchTeams`, so `switch_teams` does nothing; ported as it is.
- TypeScript fault: a building's `netSchema` writer of `solid` asks whether the record already has the field; the
  recorders fill the record first.
