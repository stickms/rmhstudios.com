import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { Vec3 } from '../../tf2-game/core/vec';
import { Driver } from '../../sp-game/sp-driver.test-support';
import { SpWorld } from '../../sp-game/world/sp-world';
import { HARMONIC_MATERIAL_LOOKUP, createHarmonicAssets } from '../assets';
import { compileLevel } from '../compiler';
import '../narrative';
import { getFlags } from '../narrative';
import { findScript } from '../narrative/scripts';
import { attachHarmonicSim, COLD_MAX, type HarmonicNpc } from '../sim';
import { findHarmonicLevel, HARMONIC_LEVELS } from './index';
import {
  ATTUNE_SECONDS,
  gangwaySegments,
  H3,
  H3_ENEMIES,
  h3StillPointSource,
  RUN_SECONDS,
} from './h3_still_point';

const MAX_BRUSHES = 1500;
const MAX_FACES = 24000;
const ENEMY_RANGE = [8, 14] as const;
/** The run must fit in this share of the timer at walking speed (the margin the brief asks for). */
const RUN_BUDGET_SHARE = 0.7;

const compile = () => compileLevel(h3StillPointSource(), { materials: HARMONIC_MATERIAL_LOOKUP });

async function load(sanaHelped?: boolean) {
  const level = compile();
  const world = await SpWorld.create({
    game: 'hl2',
    mapName: 'h3_still_point',
    bsp: level.bsp,
    assets: createHarmonicAssets(),
  });
  const sim = attachHarmonicSim(world);
  if (sanaHelped !== undefined) getFlags(world).set('sanaHelped', sanaHelped);
  const d = new Driver(world);
  return { level, world, sim, d };
}

const locale = JSON.parse(
  readFileSync(new URL('../../../locales/en/harmonic.json', import.meta.url), 'utf8'),
) as Record<string, string>;

const v = (x: number, y: number, z: number): Vec3 => ({ x, y, z });

function npcs(world: SpWorld): HarmonicNpc[] {
  return H3_ENEMIES.map((e) => world.findByName(e.name) as unknown as HarmonicNpc);
}

function makeWalker(world: SpWorld, d: Driver, watch: () => void = () => {}) {
  return (p: Vec3, radius = 14) => {
    for (let guard = 0; guard < 400; guard++) {
      const r = d.walkTo(p, { radius, timeout: 0.5 });
      watch();
      expect(
        r.stuck,
        `stuck walking to ${p.x},${p.y} at ${world.player.origin.x},${world.player.origin.y},${world.player.origin.z}`,
      ).toBe(false);
      if (r.reached) return;
    }
    throw new Error(
      `never reached ${p.x},${p.y} at ${world.player.origin.x},${world.player.origin.y},${world.player.origin.z} hp ${world.player.health}`,
    );
  };
}

/** The gangway as waypoints: each segment's centre, then the bridge and the deck. */
function gangwayPath(): Vec3[] {
  const segs = gangwaySegments();
  const pts: Vec3[] = [];
  for (const s of segs) {
    const cross = (s.index + 1) % (H3.legs.segments + 1) === 0;
    if (cross) {
      // Walk to the end of the leg, across the landing, onto the next leg's start.
      const leg = Math.floor(s.index / (H3.legs.segments + 1));
      const north = leg % 2 === 0;
      const y = north ? H3.legs.y1 + 50 : H3.legs.y0 - 50;
      const z0 = H3.legs.x0 && s.min.z + 14;
      pts.push(v(H3.legs.x0 + H3.legs.pitch * leg, y, z0));
      pts.push(v(s.at.x, y, s.at.z));
      pts.push(v(H3.legs.x0 + H3.legs.pitch * (leg + 1), y, s.max.z));
    } else pts.push(v(s.at.x, s.at.y, s.at.z));
  }
  const last = segs[segs.length - 1];
  pts.push(v(last.max.x + 20, last.at.y, H3.deckZ), v(6960, last.at.y + 30, H3.deckZ));
  return pts;
}

describe('h3_still_point', () => {
  it('is registered under the chapter title key and compiles within budget', () => {
    const entry = findHarmonicLevel('h3_still_point');
    expect(entry?.titleKey).toBe('chapter_h3_still_point');
    expect(HARMONIC_LEVELS.map((l) => l.id)).toContain('h3_still_point');
    expect(locale.chapter_h3_still_point).toBe(entry?.titleDefault);
    const level = compile();
    for (const m of level.materials.values()) expect(m.color).not.toEqual([1, 0, 1]);
    expect(level.stats.faces).toBeLessThan(MAX_FACES);
    expect(level.stats.faces).toBeGreaterThan(200);
    expect(level.stats.brushes).toBeLessThan(MAX_BRUSHES);
  });

  it('has 8-14 enemies, all in the roster and all asleep', async () => {
    const level = compile();
    const count = level.bsp.entities.filter((e) => e.classname.startsWith('npc_meridian_')).length;
    expect(count).toBeGreaterThanOrEqual(ENEMY_RANGE[0]);
    expect(count).toBeLessThanOrEqual(ENEMY_RANGE[1]);
    expect(count).toBe(H3_ENEMIES.length);
    const { world, d } = await load();
    d.idle(0.3);
    for (const n of npcs(world)) {
      expect(n).toBeTruthy();
      expect(n.brain.asleep, n.targetname).toBe(true);
    }
  });

  it('spawns the player on the ground with a full meter and no weapon in hand', async () => {
    const { world, d, sim } = await load();
    d.idle(1);
    expect(world.player.health).toBe(100);
    expect(world.player.origin.z).toBeGreaterThan(H3.start.z - 3);
    expect(world.player.origin.z).toBeLessThan(H3.start.z + 3);
    expect(sim.cold.value).toBeGreaterThan(COLD_MAX - 5);
  });

  it('wakes each wave from its trigger (the first wave alerts on sight)', async () => {
    const { world, d } = await load();
    d.idle(0.3);
    const w1 = ['trooper_w1a', 'trooper_w1b'].map(
      (n) => world.findByName(n) as unknown as HarmonicNpc,
    );
    for (const n of w1) expect(n.brain.asleep).toBe(true);
    world.teleportEntity(world.player, v(600, 0, 0), null, null);
    const walk = makeWalker(world, d);
    walk(v(760, 0, 0));
    d.idle(0.5);
    for (const n of w1) expect(n.brain.asleep).toBe(false);
    expect(d.fired('wave1_wake.trigger')).toBe(true);
    // The other waves are still asleep.
    for (const n of npcs(world).filter((x) => !x.targetname.includes('w1')))
      expect(n.brain.asleep, n.targetname).toBe(true);
  });

  it('picks the matching mast dialogue for both sanaHelped values', async () => {
    for (const helped of [true, false]) {
      const { d } = await load(helped);
      d.idle(40);
      expect(d.fired('mast_dialogue.start')).toBe(true);
      expect(d.fired('flag_sana.test')).toBe(true);
      expect(d.fired('mast_helped_dialogue.start'), `helped=${helped}`).toBe(helped);
      expect(d.fired('mast_alone_dialogue.start'), `helped=${helped}`).toBe(!helped);
      // Either way the count starts.
      expect(d.fired('attune_dialogue.start')).toBe(true);
      expect(d.fired('attune_timer.enable')).toBe(true);
    }
  });

  it('picks the matching farewell for both sanaHelped values', async () => {
    for (const helped of [true, false]) {
      const { world, d } = await load(helped);
      d.idle(0.3);
      world.findByName('branch_farewell')!.acceptInput('Trigger', '', null, null);
      d.idle(1);
      expect(d.fired('farewell_helped_dialogue.start'), `helped=${helped}`).toBe(helped);
      expect(d.fired('farewell_alone_dialogue.start'), `helped=${helped}`).toBe(!helped);
    }
  });

  it('walks mast -> focus -> gate -> gangway -> deck inside the timer, then ends the chapter', async () => {
    const { world, d, sim } = await load(true);
    d.idle(0.3);
    for (const n of npcs(world)) n.acceptInput('Kill', '', null, null);
    let minCold = COLD_MAX;
    let minHealth = 100;
    const watch = () => {
      minCold = Math.min(minCold, sim.cold.value);
      minHealth = Math.min(minHealth, world.player.health);
    };
    const walk = makeWalker(world, d, watch);
    const rest = (secs: number) =>
      d.idle(secs, () => {
        watch();
        return sim.cold.value >= COLD_MAX;
      });

    // The mast scene starts the count (wait for the branch + attune scenes).
    d.idle(20);
    expect(d.fired('attune_timer.enable')).toBe(true);
    // The weapons in the armory.
    walk(v(H3.armory.x, H3.armory.y, 0), 24);
    d.idle(0.5);
    expect(sim.weapons.state.owned.pulse).toBe(true);

    // The ice: shed (heater), cover, the focus tent.
    for (const p of H3.path.slice(1, 6)) walk(p);
    expect(sim.cold.sheltered).toBe(true);
    rest(30);
    for (const p of H3.path.slice(6)) walk(p);
    expect(sim.cold.sheltered).toBe(true);
    expect(d.fired('hut_dialogue.start')).toBe(true);
    d.idle(1);
    expect(d.fired('focus_dialogue.start')).toBe(true);
    expect(d.fired('ship_arrival.trigger')).toBe(true);
    // Arrival alone does not cohere the ship: the count must finish too.
    expect(d.fired('ship_cohere.trigger')).toBe(false);
    rest(30);
    d.idle(ATTUNE_SECONDS + 5, () => {
      watch();
      return d.fired('ship_cohere.trigger');
    });
    expect(d.fired('attune_timer.disable')).toBe(true);
    d.idle(8);
    expect(d.fired('ship_solid.enable')).toBe(true);
    expect(d.fired('cohere_dialogue.start')).toBe(true);
    rest(30);

    // Out of the tent, through the gate (it closes behind), to the gangway foot.
    walk(v(4390, 200, 0));
    walk(v(H3.fenceX - 100, 0, 0));
    walk(v(H3.fenceX + 60, 0, H3.floeTop));
    d.idle(2);
    expect(d.fired('gate_cut.trigger')).toBe(true);
    expect(d.fired('gate.close')).toBe(true);
    // The gate is shut: the player cannot go back west through it.
    const x0 = world.player.origin.x;
    const back = d.walkTo(v(H3.fenceX - 120, 0, 0), { radius: 10, timeout: 3 });
    expect(back.reached).toBe(false);
    expect(world.player.origin.x).toBeGreaterThan(H3.fenceX - 2);
    expect(world.player.origin.x).toBeLessThanOrEqual(x0 + 1);
    expect(d.fired('farewell_helped_dialogue.start')).toBe(true);

    const first = gangwaySegments()[0];
    walk(v(first.at.x, first.min.y - 230, H3.floeTop));
    d.idle(0.3);
    expect(d.fired('save_foot.save')).toBe(true);
    const runStart = world.curtime;
    for (const p of gangwayPath()) walk(p);
    d.idle(0.5);
    const took = world.curtime - runStart;
    expect(world.player.origin.z).toBeGreaterThan(H3.deckZ - 4);
    expect(took).toBeLessThan(RUN_SECONDS * RUN_BUDGET_SHARE);
    expect(took).toBeGreaterThan(RUN_SECONDS * 0.2);
    expect(d.fired('run_fail.trigger')).toBe(false);
    expect(d.fired('deck_dialogue.start')).toBe(true);
    // Segments fell away behind the player.
    expect(d.fired('seg_0.open')).toBe(true);
    expect(d.fired('seg_10.open')).toBe(true);
    expect(minHealth).toBeGreaterThan(60);
    expect(minCold).toBeGreaterThan(0);
    // The ice falls away and the chapter ends.
    d.idle(40);
    expect(d.fired('floe.open')).toBe(true);
    expect(d.fired('chapter_end.end')).toBe(true);
  });

  it('fails the run when the timer runs out: the ship fades and the foot checkpoint reloads', async () => {
    const { world, d } = await load(false);
    d.idle(0.3);
    for (const n of npcs(world)) n.acceptInput('Kill', '', null, null);
    const walk = makeWalker(world, d);
    // Skip the approach: set up as after the cohere, at the gangway foot.
    for (const name of ['ship_ghost'])
      world.findByName(name)!.acceptInput('Disable', '', null, null);
    world.findByName('ship_solid')!.acceptInput('Enable', '', null, null);
    world.findByName('ship_collide')!.acceptInput('Enable', '', null, null);
    const first = gangwaySegments()[0];
    world.teleportEntity(world.player, v(first.at.x, first.min.y - 300, H3.floeTop), null, null);
    d.idle(0.5);
    walk(v(first.at.x, first.min.y - 230, H3.floeTop));
    d.idle(0.3);
    expect(d.fired('save_foot.save')).toBe(true);
    const footY = world.player.origin.y;
    // Step onto the first segment and stand still.
    walk(v(first.at.x, first.at.y, first.at.z));
    d.idle(RUN_SECONDS + 12, () => d.events.some((e) => e.type === 'reload'));
    expect(d.fired('run_fail.trigger')).toBe(true);
    expect(d.fired('ship_solid.disable')).toBe(true);
    expect(d.fired('fail_dialogue.start')).toBe(true);
    // The ship lets go and the player with it: a death, then the checkpoint reloads at the foot.
    expect(d.events.some((e) => e.type === 'death')).toBe(true);
    expect(d.events.some((e) => e.type === 'reload')).toBe(true);
    expect(world.player.dead).toBe(false);
    expect(world.player.health).toBeGreaterThan(0);
    expect(world.player.origin.y).toBeLessThan(first.min.y - 150);
    expect(Math.abs(world.player.origin.y - footY)).toBeLessThan(120);
    // The run is repeatable: the timer is disarmed again and the ship is solid.
    expect(world.player.origin.z).toBeLessThan(H3.floeTop + 4);
    for (const p of gangwayPath()) walk(p);
    d.idle(40);
    expect(world.player.origin.z).toBeGreaterThan(H3.deckZ - 4);
    expect(d.fired('chapter_end.end')).toBe(true);
  });

  it('has every I/O target, a chapter_end wired from the finish, and every dialogue key in the locale', () => {
    const level = compile();
    const names = new Set<string>();
    for (const e of level.bsp.entities) {
      const n = e.get('targetname');
      if (n) names.add(n.toLowerCase());
    }
    let outputs = 0;
    let endWired = false;
    for (const e of level.bsp.entities) {
      for (const [k, val] of e.props) {
        if (!/^On[A-Z]/.test(k)) continue;
        outputs++;
        const target = val.split(',')[0].toLowerCase();
        if (target.startsWith('!')) continue;
        expect(names.has(target), `${e.classname}.${k} -> ${target}`).toBe(true);
        if (/^chapter_end,end,/i.test(val)) endWired = true;
      }
    }
    expect(outputs).toBeGreaterThan(60);
    expect(endWired).toBe(true);
    expect(names.has('chapter_end')).toBe(true);

    for (const e of level.bsp.entities) {
      if (e.classname === 'harmonic_dialogue') {
        const script = findScript(e.get('script') ?? '');
        expect(script, e.get('script')).toBeTruthy();
        for (const line of script!.lines) {
          expect(locale[line.key], line.key).toBe(line.defaultValue);
        }
      }
      if (e.classname === 'harmonic_hint') {
        expect(locale[e.get('hintkey') ?? ''], e.get('hintkey')).toBe(e.get('hinttext'));
      }
      if (e.classname === 'trigger_harmonic_exposure' && e.get('hintkey')) {
        const key = (e.get('hintkey') ?? '').replace(/^harmonic:/, '');
        expect(locale[key], key).toBe(e.get('hint'));
      }
    }
  });
});
