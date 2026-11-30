import { describe, expect, it } from 'vitest';
import { vec3 } from '../../../tf2-game/core/vec';
import { Driver } from '../../../sp-game/sp-driver.test-support';
import { SpWorld } from '../../../sp-game/world/sp-world';
import { HARMONIC_MATERIAL_LOOKUP, createHarmonicAssets } from '../../assets';
import { box, compileLevel, room, v3, type EntitySource, type LevelSource } from '../../compiler';
import { attachHarmonicSim, harmonicSim } from '../index';
import { getPhase } from '../phase';
import {
  LAMP_FIRST_DELAY,
  LAMP_PERIOD,
  LAMP_TELEGRAPH,
  UNSTRUNG_PULL_HOLD,
  VOSS_SURRENDER_FRACTION,
  enemyAi,
  type AiEvent,
  type MeridianTuned,
  type MeridianVoss,
  type UnstrungNpc,
} from './index';

function arena(entities: EntitySource[]): LevelSource {
  const nodes: EntitySource[] = [];
  for (let x = 100; x <= 940; x += 120)
    for (const y of [100, 256, 412]) nodes.push({ classname: 'info_node', origin: v3(x, y, 0) });
  return {
    id: 'tuned_test',
    title: 'tuned test',
    startLayer: 'present',
    world: room({
      min: v3(0, 0, 0),
      max: v3(1024, 512, 256),
      material: 'harmonic/paint_white_2030',
      floorMaterial: 'harmonic/concrete',
    }),
    entities: [
      { classname: 'info_player_start', origin: v3(100, 256, 1), angles: v3(0, 0, 0) },
      ...nodes,
      ...entities,
    ],
  };
}

const tuned = (name: string, x: number, y: number, asleep = false): EntitySource => ({
  classname: 'npc_meridian_tuned',
  origin: v3(x, y, 0),
  angles: v3(0, 180, 0),
  keys: { targetname: name, squad: 'lamp', ...(asleep ? { startasleep: '1' } : {}) },
});

const drifter = (name: string, x: number, y: number, steady = true): EntitySource => ({
  classname: 'npc_unstrung_drifter',
  origin: v3(x, y, 0),
  angles: v3(0, 180, 0),
  layer: 'past',
  keys: { targetname: name, ...(steady ? { steady: '1' } : {}) },
});

const voss = (name = 'voss'): EntitySource => ({
  classname: 'npc_meridian_voss',
  origin: v3(700, 256, 0),
  angles: v3(0, 180, 0),
  keys: { targetname: name, squad: 'command' },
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
  const events: AiEvent[] = [];
  enemyAi(world).on((e) => events.push(e));
  const d = new Driver(world);
  d.idle(0.1);
  const phase = getPhase(world)!;
  const get = <T>(n: string) => world.findByName(n) as unknown as T;
  return { world, sim, d, events, phase, get };
}

describe('npc_meridian_tuned', () => {
  it('stays dark while idle, then pulls an out-of-layer drifter into the present on its schedule', async () => {
    const { world, d, phase, get, events } = await load(
      arena([tuned('lamp', 800, 256, true), drifter('dr', 600, 300)]),
    );
    const t = get<MeridianTuned>('lamp');
    const dr = get<UnstrungNpc>('dr');
    expect(phase.currentLayer).toBe('present');
    d.idle(5);
    // Nobody is alerted yet: no pull, and the drifter is out of layer.
    expect(t.pulled).toBe(0);
    expect(phase.isInPlayerLayer(dr)).toBe(false);
    t.acceptInput('Wake', '', world.player, null);
    t.acceptInput('SetEnemy', '', world.player, null);
    const start = world.curtime;
    let beamSeen = false;
    d.idle(LAMP_FIRST_DELAY + LAMP_TELEGRAPH + 1, () => {
      if (t.telegraphing) beamSeen = true;
      return t.pulled > 0;
    });
    expect(beamSeen).toBe(true);
    expect(t.pulled).toBe(1);
    expect(phase.isInPlayerLayer(dr)).toBe(true);
    const first = world.curtime - start;
    expect(first).toBeGreaterThanOrEqual(LAMP_FIRST_DELAY + LAMP_TELEGRAPH - 0.3);
    expect(events.filter((e) => e.type === 'lamp')).toHaveLength(1);
    // The drifter is a real, hurtable body now.
    const hurt = simHit(world, dr);
    expect(hurt).toBeGreaterThan(0);
  });

  it('drags the drifter back after it flickers out, one period later', async () => {
    const { world, d, phase, get } = await load(
      arena([tuned('lamp', 800, 256), drifter('dr', 600, 300)]),
    );
    const t = get<MeridianTuned>('lamp');
    const dr = get<UnstrungNpc>('dr');
    t.acceptInput('SetEnemy', '', world.player, null);
    d.idle(LAMP_FIRST_DELAY + LAMP_TELEGRAPH + 1, () => t.pulled > 0);
    expect(t.pulled).toBe(1);
    // Put it back out of layer by hand; the lamp finds it again after the period.
    phase.setEntityLayer(dr, 'past');
    const at = world.curtime;
    d.idle(LAMP_PERIOD + LAMP_TELEGRAPH + 2, () => t.pulled > 1);
    expect(t.pulled).toBe(2);
    expect(world.curtime - at).toBeGreaterThanOrEqual(LAMP_PERIOD - 1.5);
    expect(phase.isInPlayerLayer(dr)).toBe(true);
    expect(UNSTRUNG_PULL_HOLD).toBeGreaterThan(0);
  });

  it('fires OnPull and stops for good after LampOff (which also wipes a painted beam)', async () => {
    const { world, d, phase, get } = await load(
      arena([tuned('lamp', 800, 256), drifter('dr', 600, 300)]),
    );
    const t = get<MeridianTuned>('lamp');
    const dr = get<UnstrungNpc>('dr');
    t.acceptInput('SetEnemy', '', world.player, null);
    d.idle(LAMP_FIRST_DELAY + LAMP_TELEGRAPH + 1, () => t.pulled > 0);
    expect(t.pulled).toBe(1);
    phase.setEntityLayer(dr, 'past');
    // Wait until the next beam is painted, then switch the lamp off mid-telegraph.
    d.idle(LAMP_PERIOD + 2, () => t.telegraphing);
    expect(t.telegraphing).toBe(true);
    t.acceptInput('LampOff', '', null, null);
    expect(t.telegraphing).toBe(false);
    expect(t.lit).toBe(false);
    d.idle(LAMP_PERIOD * 3);
    expect(t.pulled).toBe(1);
    expect(phase.isInPlayerLayer(dr)).toBe(false);
    // And it still shoots: it is a trooper.
    expect(t.dead).toBe(false);
  });

  it('does not pull a drifter it cannot see', async () => {
    const src = arena([tuned('lamp', 800, 256), drifter('far', 600, 300)]);
    src.world.push(box(v3(690, 0, 0), v3(706, 512, 256), 'harmonic/steel_plate'));
    const { world, d, phase, get } = await load(src);
    const t = get<MeridianTuned>('lamp');
    t.acceptInput('SetEnemy', '', world.player, null);
    d.idle(LAMP_FIRST_DELAY + LAMP_PERIOD);
    expect(t.pulled).toBe(0);
    expect(phase.isInPlayerLayer(get<UnstrungNpc>('far'))).toBe(false);
  });
});

function simHit(world: SpWorld, e: UnstrungNpc): number {
  return harmonicSim(world)!.combat.applyDamage(e, {
    amount: 10,
    type: 'bullet',
    attacker: world.player,
    position: e.origin,
    direction: vec3(1, 0, 0),
  }).dealt;
}

describe('npc_meridian_voss', () => {
  const hitVoss = (world: SpWorld, v: MeridianVoss, amount: number) =>
    harmonicSim(world)!.combat.applyDamage(v, {
      amount,
      type: 'bullet',
      attacker: world.player,
      position: v.origin,
      direction: vec3(1, 0, 0),
    });

  it('cannot be killed before he surrenders, however hard he is hit', async () => {
    const { world, d, get, events } = await load(arena([voss()]));
    const v = get<MeridianVoss>('voss');
    v.acceptInput('SetEnemy', '', world.player, null);
    hitVoss(world, v, 10_000);
    d.idle(0.2);
    expect(v.dead).toBe(false);
    expect(v.surrendered).toBe(true);
    expect(v.health).toBeGreaterThan(0);
    expect(v.health).toBeLessThanOrEqual(v.maxHealth * VOSS_SURRENDER_FRACTION + 1e-6);
    expect(events.filter((e) => e.type === 'surrender')).toHaveLength(1);
  });

  it('is immune to being killed by a Kill input before surrender: he surrenders instead', async () => {
    const { world, d, get } = await load(arena([voss()]));
    const v = get<MeridianVoss>('voss');
    v.acceptInput('Kill', '', world.player, null);
    d.idle(0.2);
    expect(v.surrendered).toBe(true);
    expect(v.dead).toBe(false);
  });

  it('surrenders at the threshold, not before', async () => {
    const { world, d, get } = await load(arena([voss()]));
    const v = get<MeridianVoss>('voss');
    v.acceptInput('SetEnemy', '', world.player, null);
    const max = v.maxHealth;
    // Armour takes 20% off; take him to just above the threshold.
    hitVoss(world, v, (max * (1 - VOSS_SURRENDER_FRACTION) * 0.5) / 0.8);
    d.idle(0.2);
    expect(v.surrendered).toBe(false);
    hitVoss(world, v, max);
    d.idle(0.2);
    expect(v.surrendered).toBe(true);
  });

  it('stops fighting once surrendered, and dies to the player (the choice)', async () => {
    const { world, d, get, events } = await load(arena([voss()]));
    const v = get<MeridianVoss>('voss');
    v.acceptInput('SetEnemy', '', world.player, null);
    d.idle(0.2);
    hitVoss(world, v, 10_000);
    d.idle(0.2);
    expect(v.surrendered).toBe(true);
    const shots = events.filter((e) => e.type === 'shot').length;
    d.idle(6);
    expect(events.filter((e) => e.type === 'shot').length).toBe(shots);
    expect(v.dead).toBe(false);
    // Another soldier's stray fire does not kill him.
    const trooper = world.spawnEntity('npc_meridian_trooper');
    expect(
      harmonicSim(world)!.combat.applyDamage(v, {
        amount: 500,
        type: 'bullet',
        attacker: trooper,
        position: v.origin,
        direction: vec3(1, 0, 0),
      }).dealt,
    ).toBe(0);
    expect(v.dead).toBe(false);
    // The player's shot, however light, finishes it.
    hitVoss(world, v, 1);
    expect(v.dead).toBe(true);
  });
});
