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
import { attachHarmonicSim, COLD_MAX, enemyAi, type HarmonicNpc } from '../sim';
import { findHarmonicLevel, HARMONIC_LEVELS } from './index';
import { H2, H2_ENEMIES, h2ListeningSource } from './h2_listening';

const MAX_BRUSHES = 1500;
const MAX_FACES = 24000;
const ENEMY_RANGE = [6, 12] as const;
/** The array part of the path: from the fence to the last mast row. */
const ARRAY_END_INDEX = 14;

const compile = () => compileLevel(h2ListeningSource(), { materials: HARMONIC_MATERIAL_LOOKUP });

async function load() {
  const level = compile();
  const world = await SpWorld.create({
    game: 'hl2',
    mapName: 'h2_listening',
    bsp: level.bsp,
    assets: createHarmonicAssets(),
  });
  const sim = attachHarmonicSim(world);
  const d = new Driver(world);
  return { level, world, sim, d };
}

const locale = JSON.parse(
  readFileSync(new URL('../../../locales/en/harmonic.json', import.meta.url), 'utf8'),
) as Record<string, string>;

const v = (x: number, y: number, z: number): Vec3 => ({ x, y, z });

function npcs(world: SpWorld): HarmonicNpc[] {
  return H2_ENEMIES.map((e) => world.findByName(e.name) as unknown as HarmonicNpc);
}

/** Walks `p` in short hops so the meter is sampled all along the way. */
function makeWalker(world: SpWorld, d: Driver, watch: () => void) {
  return (p: Vec3, radius = 14) => {
    for (let guard = 0; guard < 300; guard++) {
      const r = d.walkTo(p, { radius, timeout: 0.5 });
      watch();
      expect(r.stuck, `stuck walking to ${p.x},${p.y} at ${world.player.origin.x}`).toBe(false);
      if (r.reached) return;
    }
    throw new Error(`never reached ${p.x},${p.y}`);
  };
}

describe('h2_listening', () => {
  it('is registered under the chapter title key and compiles within budget', () => {
    const entry = findHarmonicLevel('h2_listening');
    expect(entry?.titleKey).toBe('chapter_h2_listening');
    expect(HARMONIC_LEVELS.map((l) => l.id)).toContain('h2_listening');
    expect(locale.chapter_h2_listening).toBe(entry?.titleDefault);
    const level = compile();
    for (const m of level.materials.values()) expect(m.color).not.toEqual([1, 0, 1]);
    expect(level.stats.faces).toBeLessThan(MAX_FACES);
    expect(level.stats.faces).toBeGreaterThan(200);
    expect(level.stats.brushes).toBeLessThan(MAX_BRUSHES);
  });

  it('has between 6 and 12 enemies, all in the roster', async () => {
    const level = compile();
    const count = level.bsp.entities.filter((e) => e.classname.startsWith('npc_meridian_')).length;
    expect(count).toBeGreaterThanOrEqual(ENEMY_RANGE[0]);
    expect(count).toBeLessThanOrEqual(ENEMY_RANGE[1]);
    expect(count).toBe(H2_ENEMIES.length);
    const { world } = await load();
    for (const n of npcs(world)) expect(n).toBeTruthy();
  });

  it('spawns the player on the ground with a full meter and no weapon', async () => {
    const { world, d, sim } = await load();
    d.idle(1);
    expect(world.player.health).toBe(100);
    expect(world.player.origin.z).toBeGreaterThan(H2.start.z - 3);
    expect(world.player.origin.z).toBeLessThan(H2.start.z + 3);
    expect(sim.weapons.state.owned.pulse).toBeFalsy();
    expect(sim.cold.value).toBeGreaterThan(COLD_MAX - 5);
  });

  it('sneaks through the array without an alert (sentries keep to their cones)', async () => {
    const { world, d } = await load();
    const ai = enemyAi(world);
    const alerts: string[] = [];
    ai.on((e) => {
      if (e.type === 'state' && e.to !== 'idle') alerts.push(`${e.type}:${e.to}`);
    });
    d.idle(0.3);
    const walk = makeWalker(world, d, () => {});
    // Only the array squads (alpha, bravo) and the tower matter on this stretch.
    for (const p of H2.path.slice(1, ARRAY_END_INDEX + 1)) walk(p);
    expect(alerts).toEqual([]);
    for (const n of npcs(world)) expect(n.brain.state, n.targetname).toBe('idle');
    expect(world.player.health).toBe(100);
  });

  it('walks fence -> array -> yard -> cell -> control mast with the cold survivable', async () => {
    const { world, d, sim } = await load();
    d.idle(0.3);
    // Enemies off for the route test: they have their own tests.
    for (const n of npcs(world)) n.acceptInput('Sleep', '', null, null);
    let minCold = COLD_MAX;
    let hurtAt = '';
    const watch = () => {
      minCold = Math.min(minCold, sim.cold.value);
      if (!hurtAt && world.player.health < 100)
        hurtAt = `${Math.round(world.player.origin.x)},${Math.round(world.player.origin.y)} cold ${sim.cold.value}`;
    };
    const walk = makeWalker(world, d, watch);
    const rest = () =>
      d.idle(40, () => {
        watch();
        return sim.cold.value >= COLD_MAX;
      });

    // The fence and the prybar by the cut.
    walk(H2.path[1]);
    walk(v(H2.prybar.x, H2.prybar.y, 0), 24);
    d.idle(0.4);
    expect(sim.weapons.state.owned.prybar).toBe(true);
    walk(H2.path[2]);
    expect(world.player.origin.x).toBeGreaterThan(H2.fenceX);
    // The array to the relay shed (index 8..10), rest, and on to the last row.
    for (const p of H2.path.slice(3, 10)) walk(p);
    expect(sim.cold.sheltered).toBe(true);
    const beforeShed = sim.cold.value;
    expect(beforeShed).toBeLessThan(COLD_MAX - 5);
    rest();
    expect(sim.cold.value).toBe(COLD_MAX);
    for (const p of H2.path.slice(10, 16)) walk(p);

    // The yard: the pistol, then the hut and the radio.
    for (const p of H2.path.slice(16, 18)) walk(p);
    d.idle(0.5);
    expect(sim.weapons.state.owned.pulse).toBe(true);
    expect(d.fired('yard_dialogue.start')).toBe(true);
    for (const p of H2.path.slice(18, 22)) walk(p);
    expect(sim.cold.sheltered).toBe(true);
    d.idle(1);
    expect(d.fired('ops_dialogue.start')).toBe(true);
    rest();
    for (const p of H2.path.slice(22, 25)) walk(p);

    // The cell hall; the first scene starts in front of the panels.
    for (const p of H2.path.slice(25, 27)) walk(p);
    d.idle(0.5);
    expect(d.fired('sana_dialogue.start')).toBe(true);
    // The mast room stays shut until the keys are given.
    const door = world.findByName('mast_door') as unknown as { disabled: boolean };
    expect(door.disabled).toBe(false);
    // Choose: take the keys through the slot (the stealthier, colder choice).
    walk(v(5700, 56, 0), 16);
    d.idle(40, () => d.fired('hint_choice.showhint'));
    d.look(H2.panelSlot);
    d.idle(0.1);
    d.use();
    d.idle(4);
    expect(door.disabled).toBe(true);
    expect(d.fired('keys_given.trigger')).toBe(true);

    for (const p of H2.path.slice(27, 30)) walk(p);
    d.idle(0.5);
    expect(sim.cold.sheltered).toBe(true);
    expect(hurtAt).toBe('');
    expect(minCold).toBeGreaterThan(15);
    // The countdown scene, then the chapter end.
    expect(d.fired('mast_dialogue.start')).toBe(true);
    d.idle(60);
    expect(d.fired('chapter_end.end')).toBe(true);
    for (const n of ['fence', 'array', 'yard', 'ops', 'sana', 'left', 'mast'])
      expect(d.fired(`${n}_dialogue.start`), n).toBe(true);
    expect(getFlags(world).get('sanaHelped')).toBe(false);
  });

  it('opening the cell sets sanaHelped, frees Sana and reaches the chapter end', async () => {
    const { world, d } = await load();
    d.idle(0.3);
    for (const n of npcs(world)) n.acceptInput('Sleep', '', null, null);
    // Start in front of the panels (the earlier route is covered above).
    world.teleportEntity(world.player, v(5700, -56, 0), null, null);
    d.idle(0.5);
    expect(getFlags(world).get('sanaHelped')).toBe(false);
    expect(world.findByName('sana')).toBeTruthy();
    d.idle(40, () => d.fired('hint_choice.showhint'));
    d.look(H2.panelOpen);
    d.idle(0.1);
    d.use();
    d.idle(1);
    expect(getFlags(world).get('sanaHelped')).toBe(true);
    // The other panel is dead now: the choice is made once.
    d.look(H2.panelSlot);
    d.idle(0.1);
    d.use();
    d.idle(0.5);
    expect(d.fired('left_dialogue.start')).toBe(false);
    d.idle(12);
    expect(d.fired('helped_dialogue.start')).toBe(true);
    expect(d.fired('cell_door.disable')).toBe(true);
    const sana = world.findByName('sana');
    expect(sana == null || (sana as unknown as { removed: boolean }).removed).toBe(true);
    const door = world.findByName('mast_door') as unknown as { disabled: boolean };
    expect(door.disabled).toBe(true);
    // The control mast: walk in and finish.
    world.teleportEntity(world.player, v(6420, 0, 0), null, null);
    d.idle(0.3);
    const walk = makeWalker(world, d, () => {});
    walk(v(6540, 0, 0));
    d.idle(60);
    expect(d.fired('chapter_end.end')).toBe(true);
    expect(getFlags(world).get('sanaHelped')).toBe(true);
  });

  it('wakes only the squad that sees her: a trooper in the yard alerts charlie, not alpha', async () => {
    const { world, d } = await load();
    d.idle(0.3);
    world.teleportEntity(world.player, v(4100, -100, 0), null, null);
    d.idle(4);
    const states = new Map(npcs(world).map((n) => [n.targetname, n.brain.state]));
    const charlie = H2_ENEMIES.filter((e) => e.squad === 'charlie').map((e) => states.get(e.name));
    expect(charlie.some((s) => s !== 'idle')).toBe(true);
    for (const e of H2_ENEMIES.filter((e) => e.squad === 'alpha' || e.squad === 'bravo'))
      expect(states.get(e.name), e.name).toBe('idle');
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
        expect(names.has(target), `${e.classname}.${k} -> ${target}`).toBe(true);
        if (/^chapter_end,end,/i.test(val)) endWired = true;
      }
    }
    expect(outputs).toBeGreaterThan(30);
    expect(endWired).toBe(true);
    expect(names.has('chapter_end')).toBe(true);
    // The flag is set only on the helped branch.
    const setters = level.bsp.entities.filter((e) =>
      [...e.props].some(([k, val]) => /^On/.test(k) && /,set,sanaHelped 1,/i.test(val)),
    );
    expect(setters).toHaveLength(1);
    expect(setters[0].get('targetname')).toBe('choice_open');

    for (const e of level.bsp.entities) {
      if (e.classname === 'harmonic_dialogue') {
        const script = findScript(e.get('script') ?? '');
        expect(script, e.get('script')).toBeTruthy();
        for (const line of script!.lines)
          expect(locale[line.key], line.key).toBe(line.defaultValue);
      }
      if (e.classname === 'harmonic_hint')
        expect(locale[e.get('hintkey') ?? ''], e.get('hintkey')).toBe(e.get('hinttext'));
      if (e.classname === 'trigger_harmonic_exposure' && e.get('hintkey')) {
        const key = (e.get('hintkey') ?? '').replace(/^harmonic:/, '');
        expect(locale[key], key).toBe(e.get('hint'));
      }
    }
  });
});
