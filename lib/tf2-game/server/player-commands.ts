/**
 * The game's own client commands (`CTFPlayer::ClientCommand` and its console verbs), as handlers for
 * net/extra-commands.ts: the Engineer's `build` / `destroy`, the Spy's `disguise` / `lastdisguise` and
 * `dropitem` (the carried flag). The argument checks are here; the rules are the sim's.
 */

import { TF_CLASS_SPY } from '../core/constants';
import { NO_ENTITY } from '../core/types';
import { registerExtraCommand, type ExtraCommandArgs, type ExtraCommandContext } from '../net/extra-commands';
import { handleBuildCommand, parseBuildCommand, switchOwnersWeaponToLast } from '../sim/buildings';
import { dropPlayerFlag } from '../sim/entities/flag';
import { hookPlayer } from '../sim/items/attributes';
import type { Player } from '../sim/player';
import { DisguiseKit, requestDisguise } from '../sim/weapons';

const buildCommand = (action: 'build' | 'destroy') => ({ player }: ExtraCommandContext, [objectType, objectMode = 0]: ExtraCommandArgs) => {
  const cmd = parseBuildCommand({ action, objectType, objectMode });
  if (cmd && player.alive) handleBuildCommand(player, cmd);
};

/** CTFPlayer::CanDisguise: a living Spy without the flag, whose items allow it. */
const canDisguise = (p: Player) => p.alive && p.playerClass === TF_CLASS_SPY && p.carriedFlag === NO_ENTITY && !hookPlayer(p, 'set_cannot_disguise', 0);

/** CTFPlayerShared::ProcessDisguiseImpulse: the kit goes away once a class is picked. */
function putKitAway(p: Player): void {
  if (p.activeWeapon() instanceof DisguiseKit) switchOwnersWeaponToLast(p);
}

/** Registered when the match host loads, before any match runs. */
export function registerPlayerCommands(): void {
  registerExtraCommand('build', buildCommand('build'));
  registerExtraCommand('destroy', buildCommand('destroy'));
  registerExtraCommand('disguise', ({ player }, [cls, team]) => {
    if (typeof cls !== 'number' || typeof team !== 'number' || !canDisguise(player)) return;
    requestDisguise(player, Math.trunc(cls), Math.trunc(team));
    putKitAway(player);
  });
  registerExtraCommand('lastdisguise', ({ player }) => {
    if (!canDisguise(player)) return;
    for (const w of player.weapons) if (w instanceof DisguiseKit) w.lastDisguise();
    putKitAway(player);
  });
  registerExtraCommand('dropitem', ({ world, player }) => {
    if (player.alive) dropPlayerFlag(world, player, true);
  });
}
