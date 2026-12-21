/** The HUD editor's test match: two bots, one on each side, in front of the player. */
import { describe, expect, it } from 'vitest';
import { TF_CLASS_HEAVYWEAPONS, TF_CLASS_MEDIC, TF_TEAM_BLUE, TF_TEAM_RED, TEAM_SPECTATOR } from '../core/constants';
import type { Player } from '../sim/player';
import type { MatchCommand, HudTestKind } from './match-host';
import { matchOptions, roomWorld } from './match.test-support';
import { Tf2MatchHost } from './tf2-match-host';

function start(kind: HudTestKind) {
  const host = new Tf2MatchHost(matchOptions({ hudTest: kind, instantRespawn: true, botCount: 9 }), {
    world: roomWorld(),
  });
  host.addPlayer(1, { name: 'me' });
  const me = host.playerOf(1)!;
  const send = (cmd: MatchCommand) => host.onCommand(1, cmd);
  const run = (seconds: number) => {
    for (let i = 0; i < seconds * 67; i++) {
      host.tick();
      host.drainOutgoing();
    }
  };
  const bots = () => {
    const out: Player[] = [];
    host.world.forEachPlayer((p) => p.isBot && out.push(p));
    return { all: out, friend: out.find((b) => b.team === me.team), enemy: out.find((b) => b.team !== me.team) };
  };
  return { host, me, send, run, bots };
}

/** How far off the player's view a bot stands (degrees), and how far away. */
function seen(me: Player, bot: Player) {
  const dx = bot.origin.x - me.origin.x;
  const dy = bot.origin.y - me.origin.y;
  const off = ((((Math.atan2(dy, dx) * 180) / Math.PI - me.eyeAngles.y) % 360) + 540) % 360;
  return { off: Math.abs(off - 180), dist: Math.hypot(dx, dy) };
}

describe('hud test match', () => {
  it('seats one friend and one enemy whatever team is picked, in view', () => {
    for (const team of ['red', 'blue'] as const) {
      const { me, send, run, bots } = start('casual');
      send({ kind: 'team', team });
      send({ kind: 'class', cls: 'soldier' });
      run(6);
      expect(me.team).toBe(team === 'red' ? TF_TEAM_RED : TF_TEAM_BLUE);
      const { all, friend, enemy } = bots();
      expect(all).toHaveLength(2);
      expect(friend!.playerClass).toBe(TF_CLASS_MEDIC);
      expect(enemy!.playerClass).toBe(TF_CLASS_HEAVYWEAPONS);
      for (const b of [friend!, enemy!]) {
        expect(b.alive).toBe(true);
        expect(seen(me, b).off).toBeLessThan(45);
        expect(seen(me, b).dist).toBeLessThan(300);
      }
    }
  });

  it('puts the enemy back in front of the player after it dies', () => {
    const { me, send, run, bots } = start('casual');
    send({ kind: 'team', team: 'red' });
    send({ kind: 'class', cls: 'soldier' });
    run(4);
    const enemy = bots().enemy!;
    enemy.commitSuicide();
    expect(enemy.alive).toBe(false);
    run(4);
    expect(enemy.alive).toBe(true);
    expect(seen(me, enemy).dist).toBeLessThan(300);
  });

  it('keeps the player on RED in a Mann vs. Machine test, and still lets them spectate', () => {
    const { me, send, run, bots } = start('mvm');
    send({ kind: 'team', team: 'blue' });
    send({ kind: 'class', cls: 'medic' });
    run(4);
    expect(me.team).toBe(TF_TEAM_RED);
    expect(bots().enemy!.team).toBe(TF_TEAM_BLUE);
    send({ kind: 'team', team: 'spectator' });
    expect(me.team).toBe(TEAM_SPECTATOR);
  });
});
