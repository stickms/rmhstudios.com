import { describe, expect, it } from 'vitest';
import { TF_CLASS_HEAVYWEAPONS, TF_TEAM_BLUE } from '../core/constants';
import { emptyUserCmd } from '../core/types';
import { getObjectOfType } from '../sim/buildings';
import { TF_COND } from '../sim/conditions';
import { Tf2MatchHost } from './tf2-match-host';
import { matchOptions, roomWorld } from './match.test-support';

const host = (cls: 'engineer' | 'spy') => {
  const h = new Tf2MatchHost(matchOptions({ maxPlayers: 8 }), { world: roomWorld() });
  h.addPlayer(1, { name: 'a' });
  h.onCommand(1, { kind: 'team', team: 'red' });
  h.onCommand(1, { kind: 'class', cls });
  let sent = 0;
  const run = (ticks: number) => {
    for (let i = 0; i < ticks; i++) {
      const p = h.playerOf(1)!;
      if (!p.alive) h.tick();
      else {
        // The host does not simulate a client that sends nothing.
        p.world.queueCommand(p.id, { ...emptyUserCmd(), commandNumber: ++sent, tickCount: p.world.tickCount + 1 });
        p.world.step();
      }
    }
  };
  for (let i = 0; i < 20 && !h.playerOf(1)!.alive; i++) run(100);
  const player = h.playerOf(1)!;
  expect(player.alive).toBe(true);
  return { player, run, send: (command: string, ...args: (number | string)[]) => h.onCommand(1, { kind: 'extra', command, args }) };
};

describe('player commands', () => {
  it('starts the disguise the menu asks for and puts the kit away', () => {
    const { player, run, send } = host('spy');
    player.switchToSlot(0);
    run(2);
    player.switchToSlot(3);
    expect(player.activeSlot).toBe(3);
    send('disguise', TF_CLASS_HEAVYWEAPONS, TF_TEAM_BLUE);
    expect(player.cond.has(TF_COND.DISGUISING)).toBe(true);
    expect(player.activeSlot).toBe(0);
    run(200);
    expect(player.cond.has(TF_COND.DISGUISED)).toBe(true);
    expect([player.disguiseClass, player.disguiseTeam]).toEqual([TF_CLASS_HEAVYWEAPONS, TF_TEAM_BLUE]);
  });

  it('gives a Spy carrying the flag no disguise, and nobody else one', () => {
    const spy = host('spy');
    spy.player.carriedFlag = 7;
    spy.send('disguise', TF_CLASS_HEAVYWEAPONS, TF_TEAM_BLUE);
    expect(spy.player.cond.has(TF_COND.DISGUISING)).toBe(false);
    const engineer = host('engineer');
    engineer.send('disguise', TF_CLASS_HEAVYWEAPONS, TF_TEAM_BLUE);
    expect(engineer.player.cond.has(TF_COND.DISGUISING)).toBe(false);
  });

  it('brings out the blueprint of the building the PDA asks for, and ignores nonsense', () => {
    const { player, send } = host('engineer');
    const before = player.activeSlot;
    send('build', 9, 0);
    send('build', 'x');
    send('build');
    expect(player.activeSlot).toBe(before);
    send('build', 0, 0);
    expect(player.activeSlot).not.toBe(before);
    expect(getObjectOfType(player, 0)).toBeNull();
  });
});
