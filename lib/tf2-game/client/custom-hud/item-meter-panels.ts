/**
 * The item meters on screen (SDK tf_hud_itemeffectmeter.cpp and tf_hud_demomanpipes / _demomancharge /
 * _bowcharge.cpp): which panel file each of the loadout's meters loads, its label, count, fill and colour,
 * and how the meters share the corner.
 *
 * Every enabled meter is a panel of its own named `HudItemEffectMeter`, made after `hudlayout.res` is read,
 * so its place is the one its own file gives. Two meters can load the same file; the second is read through
 * a virtual folder (`resource/ui/~1/…`, scene.ts `realFile`), so each has its own variables and overrides.
 */

import { propsOf, type Props } from '@/lib/tf2-hud/kv/props';
import { baseClosure, parseCached } from '@/lib/tf2-hud/scene/build';
import type { HudItemMeter, HudLocalPlayer, HudState } from '../hud-state';
import type { SceneSource } from './scene';

const ui = (name: string) => `resource/ui/${name}.res`;

export const PIPES_FILE = ui('huddemomanpipes');
export const CHARGE_FILE = ui('huddemomancharge');
export const BOW_FILE = ui('hudbowcharge');
const BASE_METER = 'huditemeffectmeter';

/** Meter kind (client/item-meters.ts) → its .res, by `CreateHudElementsForClass`'s table (null there: the base file). */
const METER_FILE: Readonly<Record<string, string>> = {
  cloak: BASE_METER,
  jarate: BASE_METER,
  ball: BASE_METER,
  crikey: BASE_METER,
  razorback: BASE_METER,
  'gas-passer': BASE_METER,
  sandvich: BASE_METER,
  'buff-banner': BASE_METER,
  bonk: 'huditemeffectmeter_scout',
  sodapopper: 'huditemeffectmeter_sodapopper',
  cleaver: 'huditemeffectmeter_cleaver',
  phlog: 'huditemeffectmeter_pyro',
  mangler: 'huditemeffectmeter_particlecannon',
  raygun: 'huditemeffectmeter_raygun',
  pomson: 'huditemeffectmeter_pomson',
  eyelander: 'huditemeffectmeter_demoman',
  airstrike: 'huditemeffectmeter_demoman',
  bazaar: 'huditemeffectmeter_sniper',
  focus: 'huditemeffectmeter_sniperfocus',
  spycicle: 'huditemeffectmeter_spyknife',
  revolver: 'huditemeffectmeter_spy',
  crits: 'huditemeffectmeter_engineer',
  organs: 'huditemeffectmeter_organs',
  killstreak: 'huditemeffectmeter_killstreak',
  rocketpack: 'hudrocketpack',
};

/** Every meter file (fetched with the HUD). */
export const METER_FILES: readonly string[] = [
  PIPES_FILE,
  CHARGE_FILE,
  BOW_FILE,
  ...[...new Set(Object.values(METER_FILE))].map(ui),
];

/** One meter on screen. */
export interface MeterPanel {
  /** The file as the scene reads it (a virtual folder when another meter shows the same file). */
  file: string;
  meter: HudItemMeter;
}

export interface MeterPanels {
  panels: readonly MeterPanel[];
  byFile: ReadonlyMap<string, HudItemMeter>;
  /** The files, meters first (the pipes, charge and bow bars are HUD elements of their own). */
  files: readonly string[];
}

const DEMOMAN = 4;
const MEDIC = 5;
const SPY = 8;

/** The item meters of the living local player, in the order the game makes them. */
export function meterPanels(local: HudLocalPlayer | null): MeterPanels {
  const panels: MeterPanel[] = [];
  const byFile = new Map<string, HudItemMeter>();
  if (!local || !local.alive) return { panels, byFile, files: [] };
  const items = [...(local.meters.items ?? [])];
  if (local.cls === SPY && local.meters.cloak !== null && !items.some((i) => i.kind === 'cloak'))
    items.push({ kind: 'cloak', label: '#TF_CLOAK', value: local.meters.cloak });
  for (const meter of items) {
    const name = METER_FILE[meter.kind];
    if (!name) continue;
    let file = ui(name);
    for (let i = 1; byFile.has(file); i++) file = `resource/ui/~${i}/${name}.res`;
    byFile.set(file, meter);
    panels.push({ file, meter });
  }
  const files = panels.map((p) => p.file);
  // CHudDemomanPipes: every living Demoman's, whatever he carries.
  if (local.cls === DEMOMAN) files.push(PIPES_FILE);
  // CHudDemomanChargeMeter: while the weapon out can charge up.
  if (local.meters.chargeUp !== null && local.meters.chargeUp !== undefined) files.push(CHARGE_FILE);
  if (items.some((i) => i.kind === 'huntsman')) files.push(BOW_FILE);
  return { panels, byFile, files };
}

/** A block's settings in a panel file, with what the files it is `#base`d on give it. */
export function fileProps(source: SceneSource, file: string, name: string): Props | undefined {
  const want = name.toLowerCase();
  const found: Props[] = [];
  for (const f of [file, ...baseClosure([file], source.readText)]) {
    const text = source.readText(f);
    const top = text === undefined ? undefined : parseCached(text).roots.find((n) => n.children);
    const block = top?.children?.find((n) => n.children && n.key.text.toLowerCase() === want);
    if (block) found.push(propsOf(block, { env: source.env, minmode: source.minmode }));
  }
  return found[0];
}

/** `xpos` moved left by `by`, in the units it is written in ("r174" is 174 from the right edge). */
export function moveLeft(xpos: string, by: number): string {
  const m = /^\s*([rc]?)(-?\d+(?:\.\d+)?)\s*$/i.exec(xpos);
  if (!m || !by) return xpos;
  const n = Number(m[2]);
  return `${m[1]}${m[1].toLowerCase() === 'r' ? n + by : n - by}`;
}

/** The bar's red while a full meter flashes: 160 … 250 in ten steps a second. */
export const flashRed = (now: number, steps = 10): number => 160 + (Math.floor(now * 10) % steps) * 10;

/** What the game sets in the meter files; undefined where the file's own settings stand. */
export function meterBindings(state: HudState, source: SceneSource | undefined) {
  const local = state.local;
  const { byFile, files, panels } = meterPanels(local);
  const own = new Set(files);
  const shield = local?.meters.items?.find((i) => i.kind === 'shield');
  const bow = local?.meters.items?.find((i) => i.kind === 'huntsman');
  const pipes = local?.meters.stickyCount ?? 0;
  // CHudItemEffectMeter::PerformLayout: more than one meter up (a Medic counts one more) moves each by its own offset.
  const crowded = panels.length + (local?.cls === MEDIC ? 1 : 0) > 1;

  const barKeys = (m: HudItemMeter | undefined): Readonly<Record<string, string>> | undefined => {
    const color = m?.flash ? `${flashRed(state.now)} 0 0 255` : (m?.color ?? '255 255 255 255');
    return m && { fgcolor: color, fgcolor_override: color };
  };

  return {
    gate(file: string, n: string): boolean | undefined {
      if (!own.has(file)) return undefined;
      if (byFile.has(file)) return n === 'huditemeffectmeter' ? true : undefined;
      if (file === PIPES_FILE) {
        if (n === 'huddemomanpipes') return true;
        // Charge mode (a shield worn) shows the charge in place of the pipes, never both.
        const charging = !!local?.meters.shieldEquipped || !!shield;
        if (n === 'chargemeter' || n === 'chargelabel') return charging;
        if (n === 'pipespresentpanel') return !charging && pipes > 0;
        if (n === 'nopipespresentpanel') return !charging && pipes <= 0;
      }
      return n === 'huddemomancharge' || n === 'hudbowcharge' ? true : undefined;
    },
    progress(file: string, n: string): number | undefined {
      if (!own.has(file)) return undefined;
      const m = byFile.get(file);
      if (m) {
        if (m.kind !== 'rocketpack') return n.startsWith('itemeffectmeter') ? m.value : undefined;
        // Two bars, half the charge each.
        const bar = n === 'itemeffectmeter2' ? 1 : 0;
        return Math.max(0, Math.min(1, m.value * 2 - bar));
      }
      if (n !== 'chargemeter') return undefined;
      if (file === PIPES_FILE) return shield?.value ?? 0;
      return file === BOW_FILE ? (bow?.value ?? 0) : (local?.meters.chargeUp ?? 0);
    },
    overrides(file: string, n: string): Readonly<Record<string, string>> | undefined {
      if (!own.has(file)) return undefined;
      const m = byFile.get(file);
      if (!m) return n === 'chargemeter' && file === PIPES_FILE ? barKeys(shield) : undefined;
      if (n === 'itemeffectmeterlabel') return { labeltext: m.label };
      if (n === 'itemeffectmeter' || n === 'itemeffectmeter2') return barKeys(m);
      if (n !== 'huditemeffectmeter' || !source) return undefined;
      const p = fileProps(source, file.replace(/\/~\d+\//, '/'), 'HudItemEffectMeter');
      if (!p) return undefined;
      const out: Record<string, string> = {};
      for (const k of ['xpos', 'ypos', 'wide', 'tall'] as const) {
        const v = p.get(k);
        if (v !== undefined) out[k] = v;
      }
      if (out.xpos && crowded && m.kind !== 'rocketpack') out.xpos = moveLeft(out.xpos, p.num('x_offset', 0));
      return out;
    },
    /** The panel's own dialog variables. */
    vars(file: string): ReadonlyMap<string, string> | undefined {
      const m = byFile.get(file);
      if (!m) return undefined;
      return new Map([['progresscount', m.count === undefined ? '' : `${m.count}${m.percent ? '%' : ''}`]]);
    },
  };
}
