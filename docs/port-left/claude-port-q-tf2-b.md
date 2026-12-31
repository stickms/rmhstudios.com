# Left to do: claude/port-q-tf2-b (the TF2 simulation and server)

- Unlock weapons with a class of their own, and their projectile kinds: still the stub weapon.
- Item effects beyond attribute hooks (stuns, the phase's ending stun, bleeds, rage, on-hit and on-kill, item meters) and item damage rules.
- Non-stock loadouts: `tf2:loadout` stays refused until the `tf2-hud` batch exists.
- The Wrangler, Short Circuit and Rescue Ranger bolts (unlocks); the sentry keeps their state but nothing sets it.
- Client prediction (`client/net/prediction.ts`): belongs with the Rust client (`tf2-c`); the server does not need it.
- Map effects and props (sounds, sprites, particles, fog, prop_dynamic, prop_physics): the `hl2` batch has taken them; none were started here.
- The TypeScript tests of `vitest.tf2.config.ts` were not brought over; the recordings stand in.
- Recorded comparisons are thin for teleporting, upgrading and carrying a building, and no recorded payload run reaches a checkpoint.
- The capture overtime check reads the rules' overtime as mirrored once a tick where the rules are not at hand.
- No TypeScript or Rust client speaks to the dedicated server yet, and nothing issues tickets.
- TypeScript fault: `setWinningTeam` ignores `switchTeams`, so `switch_teams` does nothing; ported as it is.
- TypeScript fault: a building's `netSchema` writer of `solid` asks whether the record already has the field; the recorders fill the record first.
