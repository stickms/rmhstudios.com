/**
 * The building panels: the Engineer's sentry, dispenser and teleporters, and the Spy's sapper
 * (SDK tf_hud_building_status.cpp). The panel files hold every state at once; this says which parts show,
 * how full the bars are, and draws what a `.res` cannot describe: the icons by their `mod_textures.txt`
 * names (`CIconPanel`), the segmented health bar and the alert tray.
 */

import { activeEntries, propsOf } from '@/lib/tf2-hud/kv/props';
import type { KvNode } from '@/lib/tf2-hud/kv/types';
import type { Rect } from '@/lib/tf2-hud/layout/geometry';
import { baseFilesOf, HUD_LAYOUT_FILE, parseCached } from '@/lib/tf2-hud/scene/build';
import type { ImageOp } from '@/lib/tf2-hud/scene/types';
import type { Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { TF_TEAM_BLUE } from '../../core/constants';
import type { HudBuilding, HudState } from '../hud-state';
import type { Drawing } from './draw';
import { moveLeft } from './item-meter-panels';
import { blockProps } from './block-props';
import { MOD_TEXTURES_FILE, modTextures, type HudIcon } from './mod-textures';
import type { SceneSource } from './scene';

const FILES = {
  hud_obj_sentrygun: 'sentry',
  hud_obj_dispenser: 'dispenser',
  hud_obj_tele_entrance: 'entrance',
  hud_obj_tele_exit: 'exit',
} as const;

export const SAPPER_FILE = 'resource/ui/hud_obj_sapper.res';

const baseOf = (file: string): string => /([^/]*?)(?:\.res)?$/i.exec(file)?.[1].toLowerCase() ?? '';

const frac = (n: number, d: number) => (d > 0 ? Math.max(0, Math.min(1, n / d)) : 0);

/** `BuildingHudAlert_t`, in its order: the higher one shows. */
export type BuildingAlert = 'none' | 'low-ammo' | 'low-health' | 'very-low-ammo' | 'very-low-health' | 'sapper';

const ORDER: readonly BuildingAlert[] = ['none', 'low-ammo', 'low-health', 'very-low-ammo', 'very-low-health', 'sapper'];

/**
 * `GetBuildingAlertLevel`. The game divides two whole numbers for the health, so any damage at all reads as
 * very low: the wrench comes out, flashing, for the first scratch.
 */
export function buildingAlert(b: HudBuilding): BuildingAlert {
  if (!b.exists) return 'none';
  const health: BuildingAlert = b.sapped ? 'sapper' : !b.building && b.health < b.maxHealth ? 'very-low-health' : 'none';
  if (b.kind !== 'sentry' || b.carried || b.building || b.maxShells <= 0) return health;
  const shells = b.shells / b.maxShells;
  const ammo: BuildingAlert = shells < 0.25 ? 'very-low-ammo' : shells < 0.5 ? 'low-ammo' : 'none';
  return ORDER.indexOf(ammo) > ORDER.indexOf(health) ? ammo : health;
}

/** The tray's green and blue, a cosine at half a hertz (a sapper: one and a half). */
function trayTint(alert: BuildingAlert, now: number, still: boolean): Rgba {
  const hz = alert === 'sapper' ? 1.5 : alert.startsWith('very') ? 0.5 : 0;
  const v = !hz || still ? 255 : Math.trunc(127 + 127 * Math.cos(now * 2 * Math.PI * hz));
  return { r: 255, g: v, b: v, a: 255 };
}

interface IconRef {
  icon: string;
  color?: string;
}
const iconCache = new Map<string, ReadonlyMap<string, Partial<IconRef>>>();

/** Every panel of a file that names a HUD icon, by its own (lower case) name; its own keys over those of its `#base` files. */
export function iconsOf(source: SceneSource, file: string, depth = 0): ReadonlyMap<string, Partial<IconRef>> {
  const text = source.readText(file);
  if (text === undefined) return new Map();
  let own = iconCache.get(text);
  if (!own) {
    const out = new Map<string, Partial<IconRef>>();
    const walk = (node: KvNode) => {
      for (const e of activeEntries(node, source.env)) {
        if (!e.children) continue;
        const p = propsOf(e, { env: source.env, minmode: source.minmode });
        const icon = p.get('icon')?.toLowerCase();
        const color = p.get('iconcolor');
        if (icon || color) out.set(e.key.text.toLowerCase(), { ...(icon ? { icon } : {}), ...(color ? { color } : {}) });
        walk(e);
      }
    };
    for (const root of parseCached(text).roots) if (root.children) walk(root);
    own = out;
    iconCache.set(text, out);
    if (iconCache.size > 64) iconCache.delete(iconCache.keys().next().value as string);
  }
  const bases = depth < 4 ? baseFilesOf(file, text) : [];
  if (!bases.length) return own;
  const merged = new Map(own);
  for (const b of bases) for (const [name, ref] of iconsOf(source, b, depth + 1)) merged.set(name, { ...ref, ...merged.get(name) });
  return merged;
}

const recharging = (b: HudBuilding) => b.recharging ?? (!b.ready && b.linked && b.charge < 1);

const pow2 = (n: number) => 2 ** Math.ceil(Math.log2(Math.max(1, n)));

/** An icon of a sheet over `rect`: the whole sheet, placed so that the icon lands there (clip it to `rect`). */
export function iconOp(icon: HudIcon, rect: Rect, tint?: Rgba): ImageOp {
  const sx = rect.w / icon.w;
  const sy = rect.h / icon.h;
  return {
    t: 'image',
    rect: {
      x: rect.x - icon.x * sx,
      y: rect.y - icon.y * sy,
      // The sheets are powers of two; the icons start at their corner.
      w: pow2(icon.x + icon.w) * sx,
      h: pow2(icon.y + icon.h) * sy,
    },
    path: icon.path,
    ...(tint ? { tint } : {}),
  };
}

export function buildingBindings(
  state: HudState,
  source: SceneSource | undefined,
  screen: { w: number; h: number } | undefined,
  still = false,
) {
  const local = state.local;
  const blue = local?.team === TF_TEAM_BLUE;
  const sapper = local?.sapper ?? null;

  const buildingOf = (file: string): HudBuilding | undefined => {
    const base = baseOf(file);
    const kind = FILES[base as keyof typeof FILES] as (typeof FILES)[keyof typeof FILES] | undefined;
    return kind ? local?.engineer?.[kind] : undefined;
  };

  const inFile = (file: string) => baseOf(file).startsWith('hud_obj_') && (!!buildingOf(file) || baseOf(file) === 'hud_obj_sapper');

  /** The icon a panel shows now, by its `mod_textures.txt` name. */
  function iconName(file: string, n: string): IconRef | undefined {
    if (!source) return undefined;
    const own = iconsOf(source, file).get(n);
    if (n === 'background') {
      const tall = baseOf(file) === 'hud_obj_sentrygun' ? '_tall' : '';
      const built = baseOf(file) === 'hud_obj_sapper' || buildingOf(file)?.exists;
      return { ...own, icon: `obj_status_background${tall}_${built ? (blue ? 'blue' : 'red') : 'disabled'}` };
    }
    if (n === 'targeticon' && sapper) return { ...own, icon: TARGET_ICON[sapper.kind](sapper.level) };
    return own?.icon ? { ...own, icon: own.icon } : undefined;
  }

  return {
    owns: inFile,
    gate(file: string, n: string): boolean | undefined {
      if (baseOf(file) === 'hud_obj_sapper') {
        if (n === 'notbuiltpanel' || n === 'buildingpanel') return false;
        if (n === 'builtpanel' || n === 'runningpanel' || n === 'health') return !!sapper;
        return undefined;
      }
      const b = buildingOf(file);
      if (!b) return undefined;
      const alert = buildingAlert(b);
      const icon = /^icon_sentry_(\d)$/.exec(n);
      if (icon) return Number(icon[1]) === Math.max(1, b.level);
      const up = /^icon_upgrade_(\d)$/.exec(n);
      if (up) return b.exists && !b.building && !b.mini && Number(up[1]) === b.level;
      switch (n) {
        case 'notbuiltpanel':
          return !b.exists;
        case 'builtpanel':
        case 'health':
          return b.exists;
        case 'buildingpanel':
          return b.building;
        case 'runningpanel':
          return !b.building;
        case 'upgrade':
        case 'upgradeicon':
          return b.level < 3;
        case 'rockets':
        case 'rocketicon':
          return b.level === 3;
        case 'chargingpanel':
          return recharging(b);
        case 'fullychargedpanel':
          return !recharging(b);
        case 'alerttray':
          return alert !== 'none';
        case 'wrenchicon':
          return alert !== 'none' && alert !== 'sapper';
        case 'sappericon':
          return alert === 'sapper';
        default:
          return undefined;
      }
    },
    progress(file: string, n: string): number | undefined {
      if (baseOf(file) === 'hud_obj_sapper') return n === 'targethealth' ? frac(sapper?.health ?? 0, sapper?.maxHealth ?? 1) : undefined;
      const b = buildingOf(file);
      if (!b) return undefined;
      switch (n) {
        case 'health':
          return frac(b.health, b.maxHealth);
        case 'buildingprogress':
          return b.buildProgress;
        case 'upgrade':
          return frac(b.upgradeMetal, b.upgradeMetalRequired);
        case 'shells':
          return frac(b.shells, b.maxShells);
        case 'rockets':
          return frac(b.rockets, b.maxRockets);
        case 'ammo':
          return frac(b.metal, 400);
        case 'recharge':
          return b.charge;
        default:
          return undefined;
      }
    },
    overrides(file: string, n: string): Readonly<Record<string, string>> | undefined {
      if (!source || !inFile(file)) return undefined;
      if (n === 'buildingstatusitem') {
        // RepositionObjectPanels: 9 of the container's own units in from its corner; the panels stack from there.
        const box = blockProps(source.readText(HUD_LAYOUT_FILE) ?? '', source, baseOf(file) === 'hud_obj_sapper' ? 'BuildingStatus_Spy' : 'BuildingStatus_Engineer');
        const across = screen ? (9 * screen.w * 480) / (640 * screen.h) : 9;
        return { xpos: moveLeft(box?.get('xpos') ?? '0', -across), ypos: moveLeft(box?.get('ypos') ?? '0', -9) };
      }
      // Drawn below instead: vgui has no such texture, and the bar runs up, in segments.
      if (n === 'health') return { controlname: 'Panel' };
      if (iconName(file, n)) return { icon: '', image: '' };
      const b = buildingOf(file);
      if (b && (n === 'shells' || n === 'rockets')) {
        const low = n === 'shells' ? frac(b.shells, b.maxShells) : frac(b.rockets, b.maxRockets);
        const color = low < 0.25 ? 'LowHealthRed' : 'ProgressOffWhite';
        return { fgcolor: color, fgcolor_override: color };
      }
      if (PLAIN_BARS.has(n)) return { fgcolor: 'ProgressOffWhite', fgcolor_override: 'ProgressOffWhite' };
      return undefined;
    },
    vars(file: string): ReadonlyMap<string, string> | undefined {
      const b = buildingOf(file);
      if (!b) return undefined;
      return new Map([
        ['numkills', String(b.kills)],
        ['numassists', String(b.assists ?? 0)],
        ['timesused', String(b.timesUsed ?? 0)],
      ]);
    },
    draw(file: string, n: string): Drawing | undefined {
      if (!source || !inFile(file)) return undefined;
      const b = buildingOf(file);
      if (n === 'health') {
        const f = b ? frac(b.health, b.maxHealth) : (sapper?.own ?? 0);
        return {
          key: `h${f}`,
          layers: (at, brush) => {
            // ProgressBar::Paint, PROGRESS_NORTH: whole segments of 3 units and a gap of 1, from the bottom.
            const gap = brush.px(1);
            const seg = brush.px(3);
            const total = Math.trunc(at.h / Math.max(1, gap + seg));
            const back = brush.color('BuildingHealthBar.BgColor', { r: 72, g: 71, b: 69, a: 255 });
            const fore =
              f < 0.5
                ? brush.color('BuildingHealthBar.LowHealth', { r: 255, g: 0, b: 0, a: 255 })
                : brush.color('BuildingHealthBar.Health', { r: 251, g: 235, b: 202, a: 255 });
            const lit = Math.trunc(total * f);
            return [
              {
                ops: Array.from({ length: total }, (_, i) =>
                  brush.fill({ x: at.x, y: at.y + at.h - (i + 1) * (gap + seg), w: at.w, h: seg }, i < lit ? fore : back),
                ),
              },
            ];
          },
        };
      }
      const ref = iconName(file, n);
      const icon = ref && modTextures(source.readText(MOD_TEXTURES_FILE)).get(ref.icon);
      if (!icon) return undefined;
      const tray = n === 'alerttray' && b ? trayTint(buildingAlert(b), state.now, still) : undefined;
      return {
        key: `${ref.icon} ${tray?.g ?? ''}`,
        layers: (at, brush) => [
          { ops: [iconOp(icon, at, tray ?? brush.color(ref.color, { r: 255, g: 255, b: 255, a: 255 }))], clip: at },
        ],
      };
    },
  };
}

const PLAIN_BARS: ReadonlySet<string> = new Set(['buildingprogress', 'upgrade', 'ammo', 'recharge', 'targethealth']);

/** `GetHudStatusIcon` of what a sapper sits on. */
const TARGET_ICON: Readonly<Record<HudBuilding['kind'], (level: number) => string>> = {
  sentry: (level) => `obj_status_sentrygun_${Math.max(1, Math.min(3, level))}`,
  dispenser: () => 'obj_status_dispenser',
  entrance: () => 'obj_status_tele_entrance',
  exit: () => 'obj_status_tele_exit',
};
