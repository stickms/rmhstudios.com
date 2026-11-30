import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { Vec3 } from '../../tf2-game/core/vec';
import { Driver } from '../../sp-game/sp-driver.test-support';
import { SpWorld } from '../../sp-game/world/sp-world';
import { HARMONIC_MATERIAL_LOOKUP, createHarmonicAssets } from '../assets';
import { compileLevel, type LevelSource } from '../compiler';
import type { SaveStorage } from '../client/save';
import '../narrative';
import {
  EPILOGUE_LEVELS,
  ENDINGS,
  endingLines,
  getFlags,
  setDefaultFlagStorage,
  type Ending,
} from '../narrative';
import { findScript } from '../narrative/scripts';
import '../sim';
import { attachHarmonicSim } from '../sim';
import { findHarmonicLevel, HARMONIC_LEVELS } from './index';
import { H7, h7HarmonicSource } from './h7_harmonic';
import { H7A, h7EpilogueAnchorSource } from './h7_epilogue_anchor';
import { H7R, h7EpilogueReleaseSource } from './h7_epilogue_release';
import { H7S, h7EpilogueSilenceSource } from './h7_epilogue_silence';

const MAX_BRUSHES = 1500;
const MAX_FACES = 24000;

const SOURCES: Record<string, () => LevelSource> = {
  h7_harmonic: h7HarmonicSource,
  h7_epilogue_anchor: h7EpilogueAnchorSource,
  h7_epilogue_release: h7EpilogueReleaseSource,
  h7_epilogue_silence: h7EpilogueSilenceSource,
};

const locale = JSON.parse(
  readFileSync(new URL('../../../locales/en/harmonic.json', import.meta.url), 'utf8'),
) as Record<string, string>;

const v = (x: number, y: number, z: number): Vec3 => ({ x, y, z });

function memory(): SaveStorage {
  const data = new Map<string, string>();
  return {
    getItem: (k) => data.get(k) ?? null,
    setItem: (k, val) => void data.set(k, val),
    removeItem: (k) => void data.delete(k),
  };
}
beforeEach(() => setDefaultFlagStorage(memory()));
afterEach(() => setDefaultFlagStorage(undefined));

async function load(id: string, flags: { sanaHelped?: boolean; vossSpared?: boolean } = {}) {
  const level = compileLevel(SOURCES[id](), { materials: HARMONIC_MATERIAL_LOOKUP });
  const world = await SpWorld.create({
    game: 'hl2',
    mapName: id,
    bsp: level.bsp,
    assets: createHarmonicAssets(),
  });
  attachHarmonicSim(world);
  if (flags.sanaHelped !== undefined) getFlags(world).set('sanaHelped', flags.sanaHelped);
  if (flags.vossSpared !== undefined) getFlags(world).set('vossSpared', flags.vossSpared);
  const d = new Driver(world);
  d.idle(0.3);
  return { level, world, d };
}

function walker(world: SpWorld, d: Driver) {
  return (p: Vec3, radius = 14) => {
    for (let guard = 0; guard < 400; guard++) {
      const r = d.walkTo(p, { radius, timeout: 0.5 });
      expect(
        r.stuck,
        `stuck to ${p.x},${p.y} at ${world.player.origin.x},${world.player.origin.y},${world.player.origin.z}`,
      ).toBe(false);
      if (r.reached) return;
    }
    throw new Error(`never reached ${p.x},${p.y},${p.z}`);
  };
}

const commands = (d: Driver) =>
  d.events.filter((e) => e.type === 'clientcommand').map((e) => (e as { command: string }).command);

describe('chapter 7 levels: registration and budgets', () => {
  it('registers h7_harmonic and the three epilogue ids, and compiles within budget', () => {
    expect(findHarmonicLevel('h7_harmonic')?.titleKey).toBe('chapter_h7_harmonic');
    expect(locale.chapter_h7_harmonic).toBe('Harmonic');
    for (const e of ENDINGS) {
      const id = EPILOGUE_LEVELS[e];
      const entry = findHarmonicLevel(id);
      expect(entry, id).toBeTruthy();
      expect(locale[entry!.titleKey]).toBe(entry!.titleDefault);
      expect(HARMONIC_LEVELS.map((l) => l.id)).toContain(id);
    }
    for (const id of Object.keys(SOURCES)) {
      const level = compileLevel(SOURCES[id](), { materials: HARMONIC_MATERIAL_LOOKUP });
      for (const m of level.materials.values()) expect(m.color, id).not.toEqual([1, 0, 1]);
      expect(level.stats.faces, id).toBeLessThan(MAX_FACES);
      expect(level.stats.faces, id).toBeGreaterThan(100);
      expect(level.stats.brushes, id).toBeLessThan(MAX_BRUSHES);
    }
  });

  it('has every I/O target, every dialogue key and hint in the locale, in all four levels', () => {
    for (const id of Object.keys(SOURCES)) {
      const level = compileLevel(SOURCES[id](), { materials: HARMONIC_MATERIAL_LOOKUP });
      const names = new Set<string>();
      for (const e of level.bsp.entities) {
        const n = e.get('targetname');
        if (n) names.add(n.toLowerCase());
      }
      for (const e of level.bsp.entities) {
        for (const [k, val] of e.props) {
          if (!/^On[A-Z]/.test(k)) continue;
          const target = val.split(',')[0].toLowerCase();
          expect(names.has(target), `${id}: ${e.classname}.${k} -> ${target}`).toBe(true);
        }
        if (e.classname === 'harmonic_dialogue') {
          const script = findScript(e.get('script') ?? '');
          expect(script, `${id}: ${e.get('script')}`).toBeTruthy();
          for (const line of script!.lines)
            expect(locale[line.key], line.key).toBe(line.defaultValue);
        }
        if (e.classname === 'harmonic_hint')
          expect(locale[e.get('hintkey') ?? ''], e.get('hintkey')).toBe(e.get('hinttext'));
      }
    }
  });
});

describe('h7_harmonic: the console', () => {
  it('plays the scene, unlocks the panels after it, and offers all three whatever the flags', async () => {
    for (const flags of [{}, { sanaHelped: true, vossSpared: true }]) {
      const { d, world } = await load('h7_harmonic', flags);
      const sana = !!(flags as { sanaHelped?: boolean }).sanaHelped;
      const voss = !!(flags as { vossSpared?: boolean }).vossSpared;
      // A panel pressed before the scene ends does nothing (locked).
      d.walkTo(H7.at(0), { radius: 10 });
      d.look(v(H7.panelX, 0, 36));
      d.use();
      d.idle(1);
      expect(d.fired('seq_release.trigger')).toBe(false);
      d.idle(120, () => d.fired('unlock.trigger'));
      expect(d.fired('console_dialogue.start')).toBe(true);
      expect(d.fired(sana ? 'sana_yes_dialogue.start' : 'sana_no_dialogue.start')).toBe(true);
      expect(d.fired(sana ? 'sana_no_dialogue.start' : 'sana_yes_dialogue.start')).toBe(false);
      expect(d.fired(voss ? 'voss_yes_dialogue.start' : 'voss_no_dialogue.start')).toBe(true);
      expect(d.fired('options_dialogue.start')).toBe(true);
      for (const p of H7.panels) expect(d.fired(`panel_${p.ending}.unlock`)).toBe(true);
      expect(world.curtime).toBeGreaterThan(5);
    }
  });

  for (const ending of ENDINGS) {
    it(`panel ${ending}: runs the sequence, sets the flag, routes to ${EPILOGUE_LEVELS[ending]}`, async () => {
      const { d, world } = await load('h7_harmonic');
      d.idle(120, () => d.fired('unlock.trigger'));
      const p = H7.panels.find((x) => x.ending === ending)!;
      const walk = walker(world, d);
      walk(H7.at(p.y), 10);
      d.look(v(H7.panelX + 4, p.y, 36));
      d.idle(0.2);
      d.use();
      d.idle(30, () => commands(d).length > 0);
      expect(d.fired(`seq_${ending}.trigger`)).toBe(true);
      expect(d.fired('hint_tuner.showhint')).toBe(true);
      expect(d.fired(`seq_${ending}_dialogue.start`)).toBe(true);
      expect(d.fired('ending.choose')).toBe(true);
      expect(getFlags(world).get('ending')).toBe(ending);
      expect(commands(d)).toEqual([`harmonic_flow goto ${EPILOGUE_LEVELS[ending]}`]);
      // The other panels are locked once one is pressed.
      for (const o of H7.panels)
        if (o.ending !== ending) expect(d.fired(`panel_${o.ending}.lock`)).toBe(true);
    });
  }
});

/** Fire the closing chain and check it plays endingLines(ending, flags) in order and ends the run. */
async function closes(ending: Ending, flags: { sanaHelped: boolean; vossSpared: boolean }) {
  const { d, world } = await load(EPILOGUE_LEVELS[ending], flags);
  world.fireInput('end_base', 'Start', '');
  d.idle(80, () => d.fired('chapter_end.end'));
  const lines = endingLines(ending, flags);
  // The three scripts that played are exactly the three keys endingLines returns.
  const wanted = [
    ['end_base', lines[0].key],
    [flags.sanaHelped ? 'end_sana_yes' : 'end_sana_no', lines[1].key],
    [flags.vossSpared ? 'end_voss_yes' : 'end_voss_no', lines[2].key],
  ] as const;
  for (const [name, key] of wanted) {
    expect(d.fired(`${name}.start`), name).toBe(true);
    const ent = world.findByName(name) as unknown as { kvString(k: string): string };
    expect(ent.kvString('script')).toBe(key);
    expect(locale[key]).toBe(findScript(key)!.lines[0].defaultValue);
  }
  const other = [
    flags.sanaHelped ? 'end_sana_no' : 'end_sana_yes',
    flags.vossSpared ? 'end_voss_no' : 'end_voss_yes',
  ];
  for (const n of other) expect(d.fired(`${n}.start`), n).toBe(false);
  expect(d.fired('chapter_end.end')).toBe(true);
  // No next chapter: the run ends (the end card).
  expect(commands(d)).toEqual(['harmonic_flow end']);
}

describe('epilogues: closing lines for every sanaHelped x vossSpared', () => {
  for (const ending of ENDINGS)
    for (const sanaHelped of [false, true])
      for (const vossSpared of [false, true])
        it(`${ending} (sana ${sanaHelped}, voss ${vossSpared})`, async () => {
          await closes(ending, { sanaHelped, vossSpared });
        });
});

describe('epilogues: the Driver walks each path', () => {
  it('anchor: the ice, the gangway, the deck, the echoes, the watch, the end', async () => {
    const { d, world } = await load('h7_epilogue_anchor', { sanaHelped: true });
    const walk = walker(world, d);
    d.idle(4);
    expect(d.fired('arrive_dialogue.start')).toBe(true);
    for (const p of H7A.path) walk(p, 18);
    expect(world.player.origin.z).toBeGreaterThan(H7A.ship.deck - 5);
    d.idle(40, () => d.fired('watch.unlock'));
    expect(d.fired('deck_dialogue.start')).toBe(true);
    expect(d.fired('echoes_fade.trigger')).toBe(true);
    expect(d.fired('echo_pavel.disable')).toBe(true);
    // The watch is locked until Pavel has spoken, then it is taken with use.
    walk(v(H7A.watch.x - 40, H7A.watch.y, 330), 14);
    d.look(H7A.watch);
    d.idle(0.2);
    d.use();
    d.idle(120, () => d.fired('chapter_end.end'));
    expect(d.fired('watch_dialogue.start')).toBe(true);
    expect(d.fired('end_base.start')).toBe(true);
    expect(d.fired('end_sana_yes.start')).toBe(true);
    expect(d.fired('end_voss_no.start')).toBe(true);
    expect(commands(d)).toEqual(['harmonic_flow end']);
    // The convoy's lamps ran.
    expect(d.fired('convoy_0.enable')).toBe(true);
  });

  it("release: Pavel on the quay, the office, the register, Odile's log, the end", async () => {
    const { d, world } = await load('h7_epilogue_release', { vossSpared: true });
    const walk = walker(world, d);
    d.idle(40, () => d.fired('ledger.unlock'));
    expect(d.fired('pavel_dialogue.start')).toBe(true);
    expect(d.fired('fig_voss.enable')).toBe(true);
    expect(d.fired('fig_sana.enable')).toBe(false);
    for (const p of H7R.path) walk(p, 16);
    d.idle(1);
    expect(d.fired('office_dialogue.start')).toBe(true);
    walk(v(H7R.ledger.x - 40, 0, 0), 12);
    d.look(H7R.ledger);
    d.idle(0.2);
    d.use();
    d.idle(160, () => d.fired('chapter_end.end'));
    expect(d.fired('log_dialogue.start')).toBe(true);
    expect(d.fired('end_voss_yes.start')).toBe(true);
    expect(commands(d)).toEqual(['harmonic_flow end']);
  });

  it('silence: wakes by the wreck, walks west, ends at the far line', async () => {
    const { d, world } = await load('h7_epilogue_silence');
    const walk = walker(world, d);
    d.idle(10);
    expect(d.fired('wake_dialogue.start')).toBe(true);
    for (const p of H7S.path) walk(p, 18);
    expect(world.player.origin.x).toBeLessThan(H7S.endLine);
    expect(d.fired('walk_dialogue.start')).toBe(true);
    d.idle(120, () => d.fired('chapter_end.end'));
    expect(d.fired('end_base.start')).toBe(true);
    expect(d.fired('end_sana_no.start')).toBe(true);
    expect(d.fired('end_voss_no.start')).toBe(true);
    expect(commands(d)).toEqual(['harmonic_flow end']);
  });
});
