import { describe, expect, it } from 'vitest';
import { IN_ATTACK } from '../../../tf2-game/core/constants';
import { vec3, type Vec3 } from '../../../tf2-game/core/vec';
import { Driver } from '../../../sp-game/sp-driver.test-support';
import { SpWorld } from '../../../sp-game/world/sp-world';
import { HARMONIC_MATERIAL_LOOKUP, createHarmonicAssets } from '../../assets';
import { box, compileLevel, room, v3, type EntitySource, type LevelSource } from '../../compiler';
import { devEnemiesSource } from '../../levels/dev_enemies';
import { attachHarmonicSim } from '../index';
import {
  AIM_TOLERANCE,
  COVER_HURT_THRESHOLD,
  EnemyAi,
  HarmonicNpc,
  MeridianShield,
  NavGraph,
  REACTION_DELAY,
  SNIPER,
  SNIPER_TELEGRAPH_TIME,
  SQUAD_MAX_SHOOTERS,
  TROOPER_WEAPON,
  enemyAi,
  mapBlocks,
  type AiEvent,
} from './index';

const STEEL = 'harmonic/steel_plate';

function arena(opts: {
  walls?: Array<[number, number, number, number]>;
  entities: EntitySource[];
  nodes?: Array<[number, number]>;
  player?: [number, number];
}): LevelSource {
  return {
    id: 'ai_test',
    title: 'ai test',
    world: [
      ...room({
        min: v3(0, 0, 0),
        max: v3(1024, 512, 256),
        material: 'harmonic/paint_white_1971',
        floorMaterial: 'harmonic/concrete',
      }),
      ...(opts.walls ?? []).map(([x0, y0, x1, y1]) => box(v3(x0, y0, 0), v3(x1, y1, 128), STEEL)),
    ],
    entities: [
      {
        classname: 'info_player_start',
        origin: v3(opts.player?.[0] ?? 100, opts.player?.[1] ?? 256, 1),
        angles: v3(0, 0, 0),
      },
      ...(opts.nodes ?? []).map(([x, y]) => ({ classname: 'info_node', origin: v3(x, y, 0) })),
      ...opts.entities,
    ],
  };
}

const trooper = (name: string, x: number, y: number, yaw = 180, squad = 'a'): EntitySource => ({
  classname: 'npc_meridian_trooper',
  origin: v3(x, y, 0),
  angles: v3(0, yaw, 0),
  keys: { targetname: name, squad },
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
  const npc = (n: string) => world.findByName(n) as unknown as HarmonicNpc;
  const teleport = (p: Vec3) => world.teleportEntity(world.player, p, null, null);
  return { world, sim, ai, d, events, npc, teleport };
}

describe('NavGraph (A*)', () => {
  // A wall between (0,0) and (200,0) except around the top: 0-1 blocked, route via node 2 and 3.
  const pts = [vec3(0, 0, 0), vec3(200, 0, 0), vec3(0, 200, 0), vec3(200, 200, 0)];
  const blocked = new Set(['0-1', '1-0', '2-1', '1-2']);
  const walk = (a: Vec3, b: Vec3): boolean => {
    const i = pts.findIndex((p) => p.x === a.x && p.y === a.y);
    const j = pts.findIndex((p) => p.x === b.x && p.y === b.y);
    return !blocked.has(`${i}-${j}`);
  };

  it('routes around an obstacle', () => {
    const g = new NavGraph(pts, walk, 250);
    expect(g.nodes[0].links).not.toContain(1);
    expect(g.nodePath(0, 1)).toEqual([0, 2, 3, 1]);
    expect(g.nodePath(0, 0)).toEqual([0]);
  });

  it('fails gracefully: disconnected, empty and out of range', () => {
    const g = new NavGraph(pts, () => false, 300);
    expect(g.nodePath(0, 1)).toBeNull();
    expect(g.findPath(vec3(0, 0, 0), vec3(900, 900, 0))).toBeNull();
    const empty = new NavGraph([], () => false);
    expect(empty.findPath(vec3(0, 0, 0), vec3(10, 10, 0))).toBeNull();
    expect(empty.nearby(vec3())).toEqual([]);
  });

  it('is deterministic', () => {
    const a = new NavGraph(pts, walk, 250).nodePath(0, 1);
    const b = new NavGraph(pts, walk, 250).nodePath(0, 1);
    expect(a).toEqual(b);
  });
});

describe('world navigation (dev_enemies)', () => {
  it('links the info_nodes and finds a path across the arena that avoids the cover walls', async () => {
    const { ai } = await load(devEnemiesSource());
    const nav = ai.nav();
    expect(nav.nodes.length).toBeGreaterThan(30);
    expect(nav.nodes.filter((n) => n.links.length > 0).length).toBe(nav.nodes.length);
    const path = nav.findPath(vec3(200, 80, 0), vec3(1300, 688, 0));
    expect(path).not.toBeNull();
    expect(path![path!.length - 1]).toEqual(vec3(1300, 688, 0));
    // No waypoint sits inside a wall.
    for (const p of path!) {
      const inWall1 =
        p.x > 556 && p.x < 596 && ((p.y > 156 && p.y < 356) || (p.y > 412 && p.y < 612));
      expect(inWall1).toBe(false);
    }
  });

  it('returns null for a destination sealed off from every node', async () => {
    const src = arena({
      walls: [
        [700, 100, 716, 200],
        [800, 100, 816, 200],
        [700, 100, 816, 116],
        [700, 184, 816, 200],
      ],
      nodes: [
        [100, 256],
        [300, 256],
        [500, 256],
      ],
      entities: [],
    });
    const { ai } = await load(src);
    expect(ai.nav().findPath(vec3(100, 256, 0), vec3(758, 150, 0))).toBeNull();
    expect(ai.nav().findPath(vec3(100, 256, 0), vec3(500, 256, 0))).not.toBeNull();
  });
});

describe('perception and squads', () => {
  it('spots the player in its cone with a clear line, and alerts', async () => {
    const { npc, d, events } = await load(arena({ entities: [trooper('t', 700, 256)] }));
    d.idle(0.3);
    const t = npc('t');
    expect(t.senses.sees).toBe(true);
    expect(['alert', 'engage']).toContain(t.brain.state);
    expect(events.some((e) => e.type === 'state' && e.from === 'idle' && e.to === 'alert')).toBe(
      true,
    );
  });

  it('does not see (or shoot) through a wall', async () => {
    const { npc, d, events, world } = await load(
      arena({ walls: [[500, 0, 516, 512]], entities: [trooper('t', 700, 256)] }),
    );
    d.idle(3);
    const t = npc('t');
    expect(t.senses.sees).toBe(false);
    expect(t.brain.state).toBe('idle');
    expect(events.filter((e) => e.type === 'shot')).toHaveLength(0);
    expect(world.player.health).toBe(100);
  });

  it('does not notice a player behind it, beyond arm’s reach', async () => {
    const { npc, d } = await load(
      arena({ player: [900, 256], entities: [trooper('t', 500, 256)] }),
    );
    d.idle(1);
    expect(npc('t').senses.sees).toBe(false);
    expect(npc('t').brain.state).toBe('idle');
  });

  it('shares a sighting with the squad', async () => {
    const { npc, d, events } = await load(
      arena({
        entities: [
          trooper('a', 700, 256),
          trooper('b', 700, 120, 0),
          trooper('c', 700, 400, 0, 'other'),
        ],
      }),
    );
    d.idle(0.4);
    expect(npc('b').brain.state).not.toBe('idle');
    // Another squad is not told.
    expect(npc('c').brain.state).toBe('idle');
    expect(
      events.some((e) => e.type === 'state' && e.npc === npc('b').id && e.from === 'idle'),
    ).toBe(true);
  });

  it('hears a gunshot through a wall and goes to look', async () => {
    const { npc, d, sim, teleport } = await load(
      arena({ walls: [[500, 0, 516, 512]], entities: [trooper('t', 700, 256)] }),
    );
    teleport(vec3(300, 256, 1));
    sim.weapons.give('coil', 60);
    sim.weapons.select(3);
    d.idle(0.7);
    d.cmd.buttons |= IN_ATTACK;
    d.run(0.2);
    d.cmd.buttons &= ~IN_ATTACK;
    expect(npc('t').brain.state).not.toBe('idle');
    expect(npc('t').brain.lastKnown).not.toBeNull();
  });
});

describe('Meridian trooper', () => {
  it('waits its reaction time, then fires bursts with an accuracy ramp', async () => {
    const { npc, d, events } = await load(arena({ entities: [trooper('t', 650, 256)] }));
    d.idle(8);
    const t = npc('t');
    const shots = events.filter((e): e is Extract<AiEvent, { type: 'shot' }> => e.type === 'shot');
    expect(shots.length).toBeGreaterThan(6);
    const firstSight = events.find((e) => e.type === 'state' && e.to === 'alert')!;
    expect(shots[0].time - firstSight.time).toBeGreaterThanOrEqual(REACTION_DELAY - 0.05);
    expect(shots[0].spread).toBeGreaterThan(shots[shots.length - 1].spread);
    expect(shots[shots.length - 1].spread).toBeCloseTo(
      TROOPER_WEAPON.baseSpread + (TROOPER_WEAPON.spreadPer1000 * 600) / 1000,
      0,
    );
    // Bursts: rounds come in groups, with a cooldown between them.
    const gaps = shots.slice(1).map((s, i) => s.time - shots[i].time);
    expect(Math.max(...gaps)).toBeGreaterThanOrEqual(TROOPER_WEAPON.burstCooldown - 0.05);
    expect(t.clip).toBeLessThanOrEqual(TROOPER_WEAPON.clip);
    // Moving makes it worse.
    const still = t.currentSpread(500);
    (t as unknown as { lastMovedAt: number }).lastMovedAt = t.now;
    expect(t.currentSpread(500)).toBeCloseTo(still * TROOPER_WEAPON.moveSpread, 5);
  });

  it('is more accurate close than far', async () => {
    const rate = async (x: number) => {
      const { d, events } = await load(arena({ entities: [trooper('t', x, 256)] }));
      d.idle(12);
      const s = events.filter((e): e is Extract<AiEvent, { type: 'shot' }> => e.type === 'shot');
      return s.filter((e) => e.hitPlayer).length / Math.max(1, s.length);
    };
    const close = await rate(250);
    const far = await rate(700);
    expect(close).toBeGreaterThan(0.7);
    expect(far).toBeLessThan(close - 0.2);
  });

  it('only fires when facing the player (aim tolerance)', async () => {
    const { npc, d } = await load(arena({ entities: [trooper('t', 650, 256)] }));
    d.idle(1);
    const t = npc('t');
    expect(t.aimError()).toBeLessThanOrEqual(AIM_TOLERANCE + 1);
  });

  it('moves to cover through the nodes when hurt, then comes back out', async () => {
    const { npc, d, sim, world } = await load(
      arena({
        walls: [[500, 300, 540, 400]],
        nodes: [
          [700, 256],
          [760, 350],
          [700, 100],
          [400, 100],
        ],
        entities: [trooper('t', 700, 256)],
      }),
    );
    d.idle(1.2);
    const t = npc('t');
    expect(t.brain.state).toBe('engage');
    sim.combat.hurt(t, COVER_HURT_THRESHOLD + 1, 'bullet');
    d.idle(0.05);
    expect(t.brain.state).toBe('cover');
    d.idle(2.5);
    expect(Math.hypot(t.origin.x - 760, t.origin.y - 350)).toBeLessThan(30);
    const eye = vec3(t.origin.x, t.origin.y, t.origin.z + 66);
    expect(mapBlocks(world, eye, world.player.eyePosition(vec3()))).toBe(true);
    expect(t.senses.sees).toBe(false);
    expect(d.idle(4, () => t.brain.state === 'engage')).toBe(true);
  });

  it('dies to damage: OnDeath fires once and the body goes non-solid', async () => {
    const { npc, d, sim, world, events } = await load(
      arena({ entities: [trooper('t', 500, 256)] }),
    );
    d.idle(0.2);
    const t = npc('t');
    const outputs: string[] = [];
    const orig = t.fireOutput.bind(t);
    t.fireOutput = ((name: string, a: never) => {
      outputs.push(name);
      return orig(name, a);
    }) as typeof t.fireOutput;
    const blocked = sim.combat.hitscan(vec3(200, 256, 40), vec3(1, 0, 0), 800, 1, world.player);
    expect(blocked.entity).toBe(t);
    const r = sim.combat.applyDamage(t, {
      amount: 100,
      type: 'bullet',
      attacker: world.player,
      position: t.origin,
      direction: vec3(1, 0, 0),
    });
    expect(r.killed).toBe(true);
    expect(outputs.filter((o) => o === 'OnDeath')).toHaveLength(1);
    expect(t.dead).toBe(true);
    expect(t.isSolid()).toBe(false);
    expect(t.anim?.sequence).toBe('die');
    expect(events.some((e) => e.type === 'death')).toBe(true);
    const through = sim.combat.hitscan(vec3(200, 256, 40), vec3(1, 0, 0), 800, 1, world.player);
    expect(through.entity).toBeNull();
    d.idle(1);
    expect(t.dead).toBe(true);
  });

  it('keeps at most two squad members firing at once', async () => {
    const { npc, d } = await load(
      arena({
        entities: [trooper('a', 700, 120), trooper('b', 700, 256), trooper('c', 700, 400)],
      }),
    );
    let peak = 0;
    d.run(10, () => {
      const firing = ['a', 'b', 'c'].filter(
        (n) => (npc(n) as unknown as { burstLeft: number }).burstLeft > 0,
      ).length;
      peak = Math.max(peak, firing);
      return false;
    });
    expect(peak).toBeGreaterThan(0);
    expect(peak).toBeLessThanOrEqual(SQUAD_MAX_SHOOTERS);
  });

  it('is deterministic: the same inputs give the same fight', async () => {
    const run = async () => {
      const { d, events, world } = await load(
        arena({ entities: [trooper('a', 700, 200), trooper('b', 700, 320)] }),
      );
      d.idle(6);
      return JSON.stringify([events, world.player.origin]);
    };
    expect(await run()).toBe(await run());
  });
});

describe('Meridian shield-bearer', () => {
  const hit = (
    world: SpWorld,
    sim: ReturnType<typeof attachHarmonicSim>,
    s: HarmonicNpc,
    dir: Vec3,
    type: 'bullet' | 'melee',
  ) => {
    const before = s.health;
    sim.combat.applyDamage(s, {
      amount: 10,
      type,
      attacker: world.player,
      position: s.origin,
      direction: dir,
    });
    return before - s.health;
  };

  it('takes reduced damage from the front, full from behind and from melee', async () => {
    const src = arena({
      entities: [
        {
          classname: 'npc_meridian_shield',
          origin: v3(700, 256, 0),
          angles: v3(0, 180, 0),
          keys: { targetname: 's', startasleep: '1' },
        },
      ],
    });
    const { npc, world, sim } = await load(src);
    const s = npc('s') as MeridianShield;
    expect(hit(world, sim, s, vec3(1, 0, 0), 'bullet')).toBeCloseTo(1.5, 5);
    expect(hit(world, sim, s, vec3(-1, 0, 0), 'bullet')).toBeCloseTo(10, 5);
    expect(hit(world, sim, s, vec3(1, 0, 0), 'melee')).toBeCloseTo(10, 5);
    expect(hit(world, sim, s, vec3(0, 1, 0), 'bullet')).toBeCloseTo(10, 5);
  });

  it('advances on the player', async () => {
    const src = arena({
      nodes: [
        [300, 256],
        [500, 256],
        [700, 256],
      ],
      entities: [
        {
          classname: 'npc_meridian_shield',
          origin: v3(700, 256, 0),
          angles: v3(0, 180, 0),
          keys: { targetname: 's' },
        },
      ],
    });
    const { npc, d } = await load(src);
    d.idle(4);
    expect(npc('s').origin.x).toBeLessThan(640);
  });
});

describe('Meridian sniper', () => {
  it('telegraphs with a laser for the constant before it fires', async () => {
    const src = arena({
      entities: [
        {
          classname: 'npc_meridian_sniper',
          origin: v3(950, 256, 0),
          angles: v3(0, 180, 0),
          keys: { targetname: 'sn' },
        },
      ],
    });
    const { d, events, world } = await load(src);
    let beams = 0;
    let beamsAfter = -1;
    d.run(8, () => {
      const t = events.find((e) => e.type === 'telegraph');
      const s = events.find((e) => e.type === 'sniper');
      if (t && !s) {
        let n = 0;
        world.forEachEntity((e) => {
          if (e.classname === 'harmonic_beam') n++;
        });
        beams = Math.max(beams, n);
      }
      if (s && beamsAfter < 0) {
        beamsAfter = 0;
        world.forEachEntity((e) => {
          if (e.classname === 'harmonic_beam') beamsAfter++;
        });
      }
      return !!s;
    });
    const tele = events.find((e) => e.type === 'telegraph')!;
    const shot = events.find((e) => e.type === 'sniper')! as Extract<AiEvent, { type: 'sniper' }>;
    expect(tele).toBeDefined();
    expect(shot).toBeDefined();
    expect(shot.time - tele.time).toBeGreaterThanOrEqual(SNIPER_TELEGRAPH_TIME - 0.02);
    expect(shot.time - tele.time).toBeLessThanOrEqual(SNIPER_TELEGRAPH_TIME + 0.05);
    expect(beams).toBeGreaterThan(3);
    expect(beamsAfter).toBe(0);
    expect(shot.hitPlayer).toBe(true);
    expect(SNIPER.weapon.damage).toBe(45);
  });

  it('dodging the locked laser makes it miss', async () => {
    const src = arena({
      entities: [
        {
          classname: 'npc_meridian_sniper',
          origin: v3(950, 256, 0),
          angles: v3(0, 180, 0),
          keys: { targetname: 'sn' },
        },
      ],
    });
    const { d, events, teleport } = await load(src);
    d.run(8, () => {
      const t = events.find((e) => e.type === 'telegraph');
      if (t && t.time + 1.0 <= d.w.curtime) {
        teleport(vec3(100, 420, 1));
        return true;
      }
      return false;
    });
    d.run(1.5);
    const shot = events.find((e) => e.type === 'sniper') as Extract<AiEvent, { type: 'sniper' }>;
    expect(shot).toBeDefined();
    expect(shot.hitPlayer).toBe(false);
  });
});

describe('dev_enemies level', () => {
  it('loads with a squad, a shield-bearer and a sniper, and the squad engages', async () => {
    const { ai, d, world } = await load(devEnemiesSource());
    expect(ai.squads.get('alpha')!.members.size).toBe(4);
    expect(ai.squads.get('perch')!.members.size).toBe(1);
    d.idle(2);
    const t = world.findByName('trooper_b') as unknown as HarmonicNpc;
    expect(t.brain.state).not.toBe('idle');
    expect(ai).toBeInstanceOf(EnemyAi);
  });
});
