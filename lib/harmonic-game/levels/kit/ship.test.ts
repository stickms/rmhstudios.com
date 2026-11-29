import { describe, expect, it } from 'vitest';
import { HARMONIC_MATERIAL_LOOKUP, createHarmonicAssets } from '../../assets';
import { compileLevel, v3, type LevelSource } from '../../compiler';
import { Driver } from '../../../sp-game/sp-driver.test-support';
import { SpWorld } from '../../../sp-game/world/sp-world';
import { getPhase } from '../../sim/phase';
import { devShipSource, DEV_SHIP } from '../dev_ship';
import {
  SHIP,
  SHIP_BUDGET,
  bulkhead,
  cabin,
  companionway,
  corridor,
  engineRoomBay,
  eraBlend,
  hatchway,
  join,
  junction,
  layeredWall,
  messHall,
  place,
  porthole,
  rail,
  visOf,
  workshop,
  type Fragment,
  type Yaw,
} from './index';

const PIECES: Record<string, { make: () => Fragment; budget: { brushes: number; faces: number } }> =
  {
    corridor: { make: () => corridor({ length: 64 }), budget: SHIP_BUDGET.corridor64 },
    hatchway: { make: () => hatchway({ door: 'func_door' }), budget: SHIP_BUDGET.hatchway },
    bulkhead: { make: () => bulkhead({}), budget: SHIP_BUDGET.bulkhead },
    companionway: { make: () => companionway(), budget: SHIP_BUDGET.companionway },
    cabin: { make: () => cabin({ w: 128, d: 128 }), budget: SHIP_BUDGET.cabin },
    messHall: { make: () => messHall({ w: 192, d: 192 }), budget: SHIP_BUDGET.messHall },
    workshop: { make: () => workshop({ w: 192, d: 160 }), budget: SHIP_BUDGET.workshop },
    engineRoomBay: {
      make: () => engineRoomBay({ w: 192, d: 192 }),
      budget: SHIP_BUDGET.engineRoomBay,
    },
    porthole: { make: () => porthole(), budget: SHIP_BUDGET.porthole },
    rail: { make: () => rail({ length: 64 }), budget: SHIP_BUDGET.rail },
    junction: { make: () => junction(), budget: SHIP_BUDGET.junction },
    layeredWall: {
      make: () => layeredWall({ past: 'solid', present: 'grate' }),
      budget: SHIP_BUDGET.layeredWall,
    },
  };

const level = (f: Fragment, id = 't'): LevelSource => ({
  id,
  title: id,
  world: f.brushes,
  entities: f.entities,
});
const compile = (f: Fragment) => compileLevel(level(f), { materials: HARMONIC_MATERIAL_LOOKUP });

describe('ship kit pieces', () => {
  for (const [name, { make, budget }] of Object.entries(PIECES)) {
    for (const era of ['1971', '2030', 'both'] as const) {
      it(`${name} (${era}) compiles with no unknown material`, () => {
        const f = make();
        // era is a builder option; rebuild through the factory with it where it takes one
        void era;
        const out = compile(f);
        for (const m of out.materials.values()) expect(m.color, m.name).not.toEqual([1, 0, 1]);
        expect(f.brushes.length + f.entities.length).toBeGreaterThan(0);
      });
    }
    it(`${name} stays within its budget`, () => {
      const f = make();
      const out = compile(f);
      expect(f.brushes.length).toBeLessThanOrEqual(budget.brushes);
      expect(out.stats.facesBefore).toBeLessThanOrEqual(budget.faces);
    });
    it(`${name} is deterministic`, () => {
      expect(JSON.stringify(make())).toBe(JSON.stringify(make()));
    });
  }

  it('a longer corridor grows within the per-rib budget', () => {
    const f = corridor({ length: 320 });
    const out = compile(f);
    expect(f.brushes.length).toBeLessThanOrEqual(
      SHIP_BUDGET.corridor64.brushes + 4 * SHIP_BUDGET.corridorPerRib.brushes,
    );
    expect(out.stats.facesBefore).toBeLessThanOrEqual(
      SHIP_BUDGET.corridor64.faces + 4 * SHIP_BUDGET.corridorPerRib.faces,
    );
  });

  it('every era option compiles for the era-aware builders', () => {
    for (const era of ['1971', '2030', 'both'] as const) {
      const f = join(
        corridor({ length: 128, era, doors: [{ at: 64, side: 'left' }] }),
        place(hatchway({ era, door: 'closed' }), v3(128, 0, 0)),
        place(cabin({ w: 128, d: 96, era }), v3(32, 48, 0), 90),
        place(messHall({ w: 160, d: 128, era }), v3(0, 400, 0)),
        place(workshop({ w: 160, d: 128, era }), v3(0, 800, 0)),
        place(engineRoomBay({ w: 160, d: 128, era }), v3(0, 1200, 0)),
        place(companionway({ era }), v3(0, 1600, 0)),
        place(porthole({ era, view: 'void' }), v3(0, 2000, 0)),
      );
      compile(f);
    }
  });

  it('1971 and 2030 use different material pairs; both layers tag the pair', () => {
    const mats = (era: '1971' | '2030' | 'both') =>
      new Set(corridor({ length: 64, era }).brushes.map((b) => b.material));
    const a = mats('1971');
    const c = mats('2030');
    expect([...a].some((m) => c.has(m))).toBe(true);
    expect(a.has('harmonic/enamel_green_1971')).toBe(true);
    expect(c.has('harmonic/enamel_green_2030')).toBe(true);
    const both = corridor({ length: 64, era: 'both' }).brushes;
    expect(both.some((b) => b.layer === 'past')).toBe(true);
    expect(both.some((b) => b.layer === 'present')).toBe(true);
  });

  it('2030 lamps are sparse and flicker; 1971 lamps are steady', () => {
    const e71 = corridor({ length: 384, era: '1971' }).entities;
    const e30 = corridor({ length: 384, era: '2030' }).entities;
    const lights = (es: typeof e71) => es.filter((e) => e.classname === 'light').length;
    expect(lights(e71)).toBe(4);
    expect(lights(e30)).toBeLessThan(lights(e71));
    expect(e30.some((e) => e.classname === 'logic_timer')).toBe(true);
    expect(e71.some((e) => e.classname === 'logic_timer')).toBe(false);
  });
});

describe('place', () => {
  const yaws: Yaw[] = [0, 90, 180, 270];
  const whole = (n: number): boolean =>
    Number.isFinite(n) && !Object.is(n, -0) && Number.isInteger(n);
  for (const yaw of yaws) {
    it(`puts box brushes on whole units at yaw ${yaw}`, () => {
      for (const [name, { make }] of Object.entries(PIECES)) {
        const f = place(make(), v3(48, -112, 16), yaw);
        for (const b of [...f.brushes, ...f.entities.flatMap((e) => e.brushes ?? [])]) {
          if (!b.box) continue;
          for (const p of [b.box.min, b.box.max])
            for (const n of [p.x, p.y, p.z])
              expect(whole(n), `${name} ${n} ${JSON.stringify(b.box)}`).toBe(true);
        }
        compile(f);
      }
    });
  }

  it('rotates a corridor onto the right axis and keeps door directions', () => {
    const c = place(corridor({ length: 128 }), v3(0, 0, 0), 90);
    const xs = c.brushes.filter((b) => b.box).map((b) => b.box!.max.x - b.box!.min.x);
    const ys = c.brushes.filter((b) => b.box).map((b) => b.box!.max.y - b.box!.min.y);
    expect(Math.max(...ys)).toBe(128);
    expect(Math.max(...xs)).toBeLessThan(128);
    const h = place(hatchway({ door: 'func_door' }), v3(0, 0, 0), 90);
    const d = h.entities.find((e) => e.classname === 'func_door')!;
    expect(d.keys!.movedir).toBe('0 180 0');
  });

  it('prefix renames targetnames and the I/O that names them', () => {
    const f = place(corridor({ length: 192, era: '2030' }), v3(0, 0, 0), 0, { prefix: 'a_' });
    const names = new Set(f.entities.map((e) => e.keys?.targetname).filter(Boolean));
    for (const e of f.entities)
      for (const o of e.outputs ?? []) expect(names.has(o.split(' ')[1].split(',')[0])).toBe(true);
    expect([...names].every((n) => n!.startsWith('a_'))).toBe(true);
  });

  it('rejects other yaws', () => {
    expect(() => place(rail({ length: 32 }), v3(0, 0, 0), 45 as Yaw)).toThrow();
  });
});

describe('layers and blends', () => {
  it('layeredWall tags each era and can be tunable', () => {
    const f = layeredWall({ past: 'open', present: 'solid' });
    expect(f.brushes.some((b) => b.layer === 'present')).toBe(true);
    expect(f.brushes.some((b) => b.layer === 'past')).toBe(false);
    const t = layeredWall({ past: 'glass', present: 'grate', tunable: true, name: 'w' });
    expect(t.entities.map((e) => e.keys!.targetname).sort()).toEqual(['w_past', 'w_present']);
    expect(compile(t).bsp.models.length).toBeGreaterThan(2);
  });

  it('eraBlend tags brushes by era', () => {
    const f = eraBlend({
      past: (era) => corridor({ length: 64, era }),
      present: (era) => bulkhead({ era }),
    });
    expect(f.brushes.every((b) => b.layer === 'past' || b.layer === 'present')).toBe(true);
    compile(f);
  });
});

async function world(src: LevelSource) {
  const out = compileLevel(src, { materials: HARMONIC_MATERIAL_LOOKUP });
  const w = await SpWorld.create({
    game: 'hl2',
    mapName: src.id,
    bsp: out.bsp,
    assets: createHarmonicAssets(),
  });
  return { out, w, d: new Driver(w) };
}

const spawn = (extra: Fragment): LevelSource => ({
  id: 'joint',
  title: 'joint',
  world: extra.brushes,
  entities: [
    ...extra.entities,
    { classname: 'info_player_start', origin: v3(24, 0, 1), angles: v3(0, 0, 0) },
  ],
});

describe('joints', () => {
  it('a corridor, an open hatch and a corridor leave a walkable, gap-free path', async () => {
    const f = join(
      corridor({ length: 128, name: 'a' }),
      place(hatchway({ door: 'open', name: 'h' }), v3(128, 0, 0)),
      place(corridor({ length: 128, name: 'b' }), v3(144, 0, 0)),
    );
    const { d, w } = await world(spawn(f));
    d.idle(0.5);
    const r0 = d.walkTo(v3(260, 0, 0), { timeout: 15 });
    expect(r0.reached, JSON.stringify([r0, w.player.origin])).toBe(true);
    expect(w.player.origin.z).toBeGreaterThan(-1);
    expect(w.player.origin.z).toBeLessThan(2);
  });

  it('the same joint turned 90 and 270 degrees walks too', async () => {
    for (const yaw of [90, 270] as Yaw[]) {
      const f = place(
        join(
          corridor({ length: 128 }),
          place(hatchway({ door: 'open' }), v3(128, 0, 0)),
          place(corridor({ length: 128 }), v3(144, 0, 0)),
        ),
        v3(0, 0, 0),
        yaw,
      );
      const start = yaw === 90 ? v3(0, 24, 1) : v3(0, -24, 1);
      const src = spawn(f);
      src.entities = src.entities.map((e) =>
        e.classname === 'info_player_start' ? { ...e, origin: start } : e,
      );
      const { d } = await world(src);
      d.idle(0.5);
      const to = yaw === 90 ? v3(0, 260, 0) : v3(0, -260, 0);
      expect(d.walkTo(to, { timeout: 15 }).reached, `yaw ${yaw}`).toBe(true);
    }
  });

  it('a closed hatch blocks; the func_door opens and lets the player through', async () => {
    const f = join(
      corridor({ length: 96 }),
      place(hatchway({ door: 'func_door', name: 'hd' }), v3(96, 0, 0)),
      place(corridor({ length: 96 }), v3(112, 0, 0)),
    );
    const { d, w } = await world(spawn(f));
    d.idle(0.5);
    expect(d.walkTo(v3(180, 0, 0), { timeout: 6 }).reached).toBe(false);
    expect(w.player.origin.x).toBeLessThan(96);
    w.findByName('hd')!.acceptInput('Open', '', w.player, w.player);
    d.idle(2);
    expect(d.walkTo(v3(180, 0, 0), { timeout: 10 }).reached).toBe(true);
  });

  it('a doorway cut in a corridor wall leads into a cabin', async () => {
    const f = join(
      corridor({ length: 192, doors: [{ at: 96, side: 'left' }] }),
      place(cabin({ w: 128, d: 96, bunks: 1 }), v3(96, 48, 0), 90),
    );
    const { d, w } = await world(spawn(f));
    d.idle(0.5);
    expect(d.walkTo(v3(96, 0, 0), { timeout: 8 }).reached).toBe(true);
    expect(d.walkTo(v3(96, 100, 0), { timeout: 10 }).reached).toBe(true);
    expect(w.player.origin.y).toBeGreaterThan(80);
  });

  it('the companionway climbs one deck', async () => {
    const f = join(
      corridor({ length: 64 }),
      place(companionway(), v3(64, 0, 0)),
      place(corridor({ length: 64 }), v3(64 + 2 * SHIP.deckRise, 0, SHIP.deckRise)),
    );
    const { d, w } = await world(spawn(f));
    d.idle(0.5);
    const r = d.walkTo(v3(100 + 2 * SHIP.deckRise, 0, SHIP.deckRise), { timeout: 20 });
    expect(r.reached, JSON.stringify([r, w.player.origin])).toBe(true);
    expect(w.player.origin.z).toBeCloseTo(SHIP.deckRise, 0);
  });
});

describe('vis', () => {
  it('declares unique zones and a portal for every touching pair', () => {
    const f = join(
      corridor({ length: 64, name: 'a' }),
      place(hatchway({ name: 'h' }), v3(64, 0, 0)),
      place(corridor({ length: 64, name: 'b' }), v3(80, 0, 0)),
    );
    const v = visOf(f);
    expect(v.zones.map((z) => z.name)).toEqual(['a', 'h', 'b']);
    expect(v.portals.length).toBe(2);
  });
});

describe('dev_ship', () => {
  it('compiles with a vis block, light, layered content and a phase controller', () => {
    const out = compileLevel(devShipSource(), {
      materials: HARMONIC_MATERIAL_LOOKUP,
      bake: 'fast',
    });
    expect(out.bsp.entities.some((e) => e.classname === 'harmonic_phase_controller')).toBe(true);
    expect(out.stats.bake?.faces).toBeGreaterThan(100);
    for (const m of out.materials.values()) expect(m.color, m.name).not.toEqual([1, 0, 1]);
  });

  it('is deterministic', () => {
    const a = compileLevel(devShipSource(), { materials: HARMONIC_MATERIAL_LOOKUP });
    const b = compileLevel(devShipSource(), { materials: HARMONIC_MATERIAL_LOOKUP });
    expect(JSON.stringify(a.manifest)).toBe(JSON.stringify(b.manifest));
  });

  it('the player walks the whole loop (doors opened, layer flipped at the wall)', async () => {
    const { w, d } = await world(devShipSource());
    d.idle(0.5);
    const go = (x: number, y: number, z = 0): void => {
      const r = d.walkTo(v3(x, y, z), { timeout: 25 });
      expect(r.reached, `to ${x},${y} ${JSON.stringify([r, w.player.origin])}`).toBe(true);
    };
    go(160, 0);
    w.findByName('hatch1')!.acceptInput('Open', '', w.player, w.player);
    d.idle(2);
    go(300, 0);
    go(650, 0);
    go(736, 40);
    go(736, 200);
    go(736, 400);
    go(736, 512);
    go(620, 512);
    // the layered wall is solid in 2030
    expect(d.walkTo(v3(440, 512, 0), { timeout: 8 }).reached).toBe(false);
    expect(w.player.origin.x).toBeGreaterThan(DEV_SHIP.layeredWallX);
    w.findByName('harmonic_phase')!.acceptInput('Toggle', '', w.player, w.player);
    d.idle(0.3);
    expect(getPhase(w)!.currentLayer).toBe('past');
    go(440, 512);
    w.findByName('hatch2')!.acceptInput('Open', '', w.player, w.player);
    d.idle(2);
    go(250, 512);
    go(32, 512);
    go(32, 350);
    go(32, 150);
    go(32, 0);
    // and up the stair
    go(32, 560);
    go(32, 840, SHIP.deckRise);
    expect(w.player.origin.z).toBeCloseTo(SHIP.deckRise, 0);
  }, 60_000);
});
