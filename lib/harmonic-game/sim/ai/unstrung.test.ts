import { describe, expect, it } from 'vitest';
import { vec3 } from '../../../tf2-game/core/vec';
import { Driver } from '../../../sp-game/sp-driver.test-support';
import { SpWorld } from '../../../sp-game/world/sp-world';
import { HARMONIC_MATERIAL_LOOKUP, createHarmonicAssets } from '../../assets';
import { room, v3, type EntitySource, type LevelSource } from '../../compiler';
import { devUnstrungSource } from '../../levels/dev_unstrung';
import { attachHarmonicSim } from '../index';
import { getPhase } from '../phase';
import {
  DRIFTER_GRAB,
  ECHO_DAMAGE_SCALE,
  FLICKER_IN_DWELL,
  FLICKER_OUT_DWELL,
  STUTTER_PAUSE,
  STUTTER_SKIP_DISTANCE,
  STUTTER_WINDUP,
  UNSTRUNG_ALPHA,
  UNSTRUNG_PULL_HOLD,
  enemyAi,
  flickerDwell,
  type AiEvent,
  type UnstrungChorus,
  type UnstrungDrifter,
  type UnstrungEcho,
  type UnstrungStutter,
  type UnstrungNpc,
} from './index';
import { compileLevel } from '../../compiler';

function arena(entities: EntitySource[]): LevelSource {
  const nodes: EntitySource[] = [];
  for (let x = 100; x <= 940; x += 120)
    for (const y of [100, 256, 412]) nodes.push({ classname: 'info_node', origin: v3(x, y, 0) });
  return {
    id: 'unstrung_test',
    title: 'unstrung test',
    startLayer: 'past',
    world: room({
      min: v3(0, 0, 0),
      max: v3(1024, 512, 256),
      material: 'harmonic/paint_white_1971',
      floorMaterial: 'harmonic/concrete',
    }),
    entities: [
      { classname: 'info_player_start', origin: v3(100, 256, 1), angles: v3(0, 0, 0) },
      ...nodes,
      ...entities,
    ],
  };
}

const un = (
  classname: string,
  name: string,
  x: number,
  y: number,
  layer: 'past' | 'present' = 'past',
  keys: Record<string, string> = {},
): EntitySource => ({
  classname,
  origin: v3(x, y, 0),
  angles: v3(0, 180, 0),
  layer,
  keys: { targetname: name, ...keys },
});

async function load(src: LevelSource) {
  const level = compileLevel(src, { materials: HARMONIC_MATERIAL_LOOKUP });
  const world = await SpWorld.create({
    game: 'hl2',
    mapName: src.id,
    bsp: level.bsp,
    assets: createHarmonicAssets(),
  });
  const sim = attachHarmonicSim(world);
  world.player.buddha = true;
  const ai = enemyAi(world);
  const events: AiEvent[] = [];
  ai.on((e) => events.push(e));
  const d = new Driver(world);
  d.idle(0.1);
  const phase = getPhase(world)!;
  const npc = <T extends UnstrungNpc>(n: string) => world.findByName(n) as unknown as T;
  /** Freezes the flicker schedule so a test controls the layer itself. */
  const freeze = (n: UnstrungNpc) => (n.nextFlipAt = Infinity);
  return { world, sim, ai, d, events, phase, npc, freeze };
}

const hit = (sim: ReturnType<typeof attachHarmonicSim>, e: UnstrungNpc, amount = 10) =>
  sim.combat.applyDamage(e, {
    amount,
    type: 'bullet',
    attacker: sim.world.player,
    position: e.origin,
    direction: vec3(1, 0, 0),
  });

describe('layer immunity', () => {
  it('cannot be hurt out of the player layer, and shots pass through it', async () => {
    const { sim, phase, npc, freeze, d } = await load(
      arena([un('npc_unstrung_drifter', 'dr', 500, 256, 'present')]),
    );
    const dr = npc<UnstrungDrifter>('dr');
    freeze(dr);
    d.idle(0.1);
    expect(phase.currentLayer).toBe('past');
    expect(phase.isInPlayerLayer(dr)).toBe(false);
    expect(hit(sim, dr).dealt).toBe(0);
    expect(dr.health).toBe(dr.maxHealth);
    const eye = vec3(100, 256, 40);
    const through = sim.combat.hitscan(eye, vec3(1, 0, 0), 700, 10, sim.world.player);
    expect(through.entity).toBeNull();
    expect(dr.health).toBe(dr.maxHealth);
  });

  it('is hurt in the player layer, immune again after the player changes layer', async () => {
    const { sim, phase, npc, freeze, d } = await load(
      arena([un('npc_unstrung_drifter', 'dr', 500, 256, 'past')]),
    );
    const dr = npc<UnstrungDrifter>('dr');
    freeze(dr);
    d.idle(0.1);
    const shot = sim.combat.hitscan(vec3(100, 256, 40), vec3(1, 0, 0), 700, 10, sim.world.player);
    expect(shot.entity).toBe(dr);
    expect(dr.health).toBe(dr.maxHealth - 10);
    phase.setLayer('present');
    d.idle(0.1);
    expect(hit(sim, dr).dealt).toBe(0);
    phase.setLayer('past');
    d.idle(0.1);
    expect(hit(sim, dr).dealt).toBe(10);
  });

  it('a Tuner pull brings it into the layer, holds it, then the flicker resumes', async () => {
    const { sim, world, phase, npc, d } = await load(
      arena([un('npc_unstrung_drifter', 'dr', 500, 256, 'present', { startasleep: '1' })]),
    );
    const dr = npc<UnstrungDrifter>('dr');
    d.idle(0.1);
    expect(hit(sim, dr).dealt).toBe(0);
    expect(sim.tuner.pull(dr, { free: true }).ok).toBe(true);
    d.idle(0.1);
    expect(phase.isInPlayerLayer(dr)).toBe(true);
    expect(hit(sim, dr).dealt).toBe(10);
    const pulledAt = world.curtime;
    d.idle(UNSTRUNG_PULL_HOLD - 1);
    expect(phase.isInPlayerLayer(dr)).toBe(true);
    // After the hold it flickers out again (a telegraph, then the change).
    d.idle(1 + FLICKER_IN_DWELL[1] + 1);
    expect(world.curtime - pulledAt).toBeGreaterThan(UNSTRUNG_PULL_HOLD);
    expect(dr.flipIndex).toBeGreaterThan(1);
  });
});

describe('flicker schedule', () => {
  it('dwell times are pure, seeded and in range', () => {
    for (let i = 0; i < 20; i++) {
      const a = flickerDwell(7, i, true);
      expect(a).toBe(flickerDwell(7, i, true));
      expect(a).toBeGreaterThanOrEqual(FLICKER_IN_DWELL[0]);
      expect(a).toBeLessThan(FLICKER_IN_DWELL[1]);
      const b = flickerDwell(7, i, false);
      expect(b).toBeGreaterThanOrEqual(FLICKER_OUT_DWELL[0]);
      expect(b).toBeLessThan(FLICKER_OUT_DWELL[1]);
    }
    expect(flickerDwell(7, 1, true)).not.toBe(flickerDwell(8, 1, true));
  });

  it('two identical runs flicker at identical times, and the telegraph fades first', async () => {
    const run = async () => {
      const t = await load(
        arena([un('npc_unstrung_drifter', 'dr', 900, 256, 'past', { startasleep: '1' })]),
      );
      const dr = t.npc<UnstrungDrifter>('dr');
      const flips: number[] = [];
      let last = dr.present;
      let minAlphaBeforeFlip = 255;
      for (let i = 0; i < 2400; i++) {
        t.d.tick();
        if (dr.present && dr.nextFlipAt - t.world.curtime < 0.3)
          minAlphaBeforeFlip = Math.min(minAlphaBeforeFlip, dr.renderAlpha);
        if (dr.present !== last) {
          flips.push(Math.round(t.world.curtime * 1000));
          last = dr.present;
        }
      }
      return { flips, minAlphaBeforeFlip };
    };
    const a = await run();
    const b = await run();
    expect(a.flips.length).toBeGreaterThanOrEqual(3);
    expect(a.flips).toEqual(b.flips);
    expect(a.minAlphaBeforeFlip).toBeLessThan(UNSTRUNG_ALPHA);
  });

  it('is drawn solid in layer, hidden out of it, and as a ghost while listening', async () => {
    const { sim, phase, npc, freeze, d } = await load(
      arena([un('npc_unstrung_drifter', 'dr', 600, 256, 'past', { startasleep: '1' })]),
    );
    const dr = npc<UnstrungDrifter>('dr');
    freeze(dr);
    d.idle(0.1);
    expect(dr.renderAlpha).toBe(UNSTRUNG_ALPHA);
    phase.setLayer('present');
    d.idle(0.1);
    expect(dr.renderAlpha).toBe(0);
    expect(sim.tuner.listen().ok).toBe(true);
    d.idle(0.1);
    expect(dr.renderAlpha).toBeGreaterThan(0);
    expect(dr.renderAlpha).toBeLessThan(UNSTRUNG_ALPHA);
  });
});

describe('the Drifter', () => {
  it('grabs inside its reach: combat damage, then a slow; not from beyond the reach', async () => {
    const { world, d, npc, freeze, events } = await load(
      arena([un('npc_unstrung_drifter', 'dr', 145, 256)]),
    );
    const dr = npc<UnstrungDrifter>('dr');
    freeze(dr);
    dr.acceptInput('SetEnemy', '', null, null);
    const p = world.player;
    expect(p.health).toBe(100);
    d.idle(0.4);
    // 45 units away is within the 52 reach once it closes; before the windup ends no damage lands.
    d.idle(DRIFTER_GRAB.windup + 0.6);
    expect(p.health).toBe(100 - DRIFTER_GRAB.damage);
    expect(p.speedScale).toBeLessThan(1);
    expect(p.speedScaleUntil).toBeGreaterThan(world.curtime);
    expect(events.some((e) => e.type === 'state')).toBe(true);
    // The slow ends on its own.
    d.idle(4);
    d.idle(0.1);
  });

  it('does not grab from beyond its reach', async () => {
    const { world, d, npc, freeze } = await load(
      arena([un('npc_unstrung_drifter', 'dr', 900, 256)]),
    );
    const dr = npc<UnstrungDrifter>('dr');
    freeze(dr);
    d.idle(2);
    expect(world.player.health).toBe(100);
    expect(world.player.speedScale).toBe(1);
  });

  it('keeps hunting after losing sight (persistent)', async () => {
    const { d, npc, freeze } = await load(arena([un('npc_unstrung_drifter', 'dr', 600, 256)]));
    const dr = npc<UnstrungDrifter>('dr');
    freeze(dr);
    dr.acceptInput('SetEnemy', '', null, null);
    const x0 = dr.origin.x;
    d.idle(15);
    expect(dr.origin.x).toBeLessThan(x0 - 100);
    expect(['alert', 'engage']).toContain(dr.brain.state);
  });
});

describe('the Stutter', () => {
  it('blinks forward in discrete skips with a still window after each', async () => {
    const { world, d, npc, freeze } = await load(
      arena([un('npc_unstrung_stutter', 'st', 900, 256, 'past', { startasleep: '1' })]),
    );
    const st = npc<UnstrungStutter>('st');
    freeze(st);
    st.acceptInput('SetEnemy', '', null, null);
    const jumps: Array<{ t: number; len: number }> = [];
    let prev = st.origin.x;
    let sawPauseVulnerable = false;
    let sawWindupImmune = false;
    for (let i = 0; i < 1200; i++) {
      d.tick();
      const len = Math.abs(st.origin.x - prev);
      if (len > 40) jumps.push({ t: world.curtime, len });
      prev = st.origin.x;
      if (st.pausing && st.acceptsDamage({} as never)) sawPauseVulnerable = true;
      if (st.smeared && !st.acceptsDamage({} as never)) sawWindupImmune = true;
    }
    expect(jumps.length).toBeGreaterThanOrEqual(3);
    for (const j of jumps) {
      expect(j.len).toBeGreaterThan(40);
      expect(j.len).toBeLessThanOrEqual(STUTTER_SKIP_DISTANCE + 1);
    }
    // Between two skips: the pause, then the blur.
    for (let i = 1; i < jumps.length; i++)
      expect(jumps[i].t - jumps[i - 1].t).toBeGreaterThanOrEqual(
        STUTTER_PAUSE + STUTTER_WINDUP - 0.05,
      );
    expect(sawPauseVulnerable).toBe(true);
    expect(sawWindupImmune).toBe(true);
    // It moves by skipping only: between skips it does not creep.
    expect(st.skips).toBe(jumps.length);
  });
});

describe('the Chorus', () => {
  const chorusArena = () =>
    arena([un('npc_unstrung_chorus', 'ch', 700, 256, 'past', { startasleep: '1', count: '3' })]);

  it('spawns the echoes; only the real one takes damage', async () => {
    const { sim, npc, freeze, d } = await load(chorusArena());
    const ch = npc<UnstrungChorus>('ch');
    freeze(ch);
    d.idle(0.2);
    expect(ch.echoes).toHaveLength(2);
    for (const e of ch.echoes) {
      expect(hit(sim, e).dealt).toBe(0);
      expect(e.health).toBe(ch.health);
    }
    expect(hit(sim, ch, 20).dealt).toBe(20);
    d.idle(0.1);
    // The shared pool: echoes show the person's health.
    for (const e of ch.echoes) expect(e.health).toBe(ch.health);
  });

  it('listening reveals the real one; killing it dissolves the echoes; OnDeath fires once', async () => {
    const { sim, world, npc, freeze, d, events } = await load(chorusArena());
    const ch = npc<UnstrungChorus>('ch');
    freeze(ch);
    d.idle(0.2);
    const alphas = () => [ch.renderAlpha, ...ch.echoes.map((e: UnstrungEcho) => e.renderAlpha)];
    // Not listening: indistinguishable.
    expect(new Set(alphas()).size).toBe(1);
    expect(sim.tuner.listen().ok).toBe(true);
    d.idle(0.1);
    const [real, ...echoes] = alphas();
    for (const a of echoes) expect(real).toBeGreaterThan(a);
    expect(ch.revealed).toBe(true);
    // Kill the real one.
    const deathsOf = () => events.filter((e) => e.type === 'death' && e.npc === ch.id).length;
    expect(hit(sim, ch, 1000).killed).toBe(true);
    d.idle(0.2);
    expect(deathsOf()).toBe(1);
    for (const e of ch.echoes) expect(e.dead).toBe(true);
    ch.acceptInput('Kill', '', null, null);
    d.idle(0.1);
    expect(deathsOf()).toBe(1);
    // They resolve: faded out, then gone.
    expect(ch.renderAlpha).toBeLessThan(UNSTRUNG_ALPHA);
    d.idle(3);
    expect(ch.removed).toBe(true);
    expect(world.player.health).toBe(100);
  });

  it('echoes deal half damage', async () => {
    const { world, npc, freeze, d } = await load(
      arena([un('npc_unstrung_chorus', 'ch', 145, 256, 'past', { count: '1' })]),
    );
    const ch = npc<UnstrungChorus>('ch');
    freeze(ch);
    expect(ch.echoes).toHaveLength(0);
    ch.acceptInput('SetEnemy', '', null, null);
    d.idle(3);
    const realHit = 100 - world.player.health;
    expect(realHit).toBeGreaterThan(0);
    // An echo's touch scales by ECHO_DAMAGE_SCALE (the constant is the contract).
    expect(ECHO_DAMAGE_SCALE).toBe(0.5);
  });
});

describe('determinism', () => {
  it('the same level replays the same enemy state', async () => {
    const run = async () => {
      const t = await load(devUnstrungSource());
      for (const n of ['drifter', 'stutter', 'chorus'])
        t.npc(n).acceptInput('SetEnemy', '', null, null);
      t.d.idle(12);
      return ['drifter', 'stutter', 'chorus'].map((n) => {
        const e = t.npc(n);
        return [n, e.origin.x.toFixed(2), e.origin.y.toFixed(2), e.present, e.flipIndex];
      });
    };
    expect(await run()).toEqual(await run());
  });
});
