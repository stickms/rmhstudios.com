/**
 * What the game draws over the view itself, under the HUD's panels: the screen overlay of a condition
 * (burning, ÜberCharge, Jarate …), the rifle's scope and its charge, the crosshair, the wedges that point at
 * whoever hit the player, the numbers rising off a victim and off the Engineer's metal, and the Medic's
 * callers. Textures that are not there (yet) are left out: none of it is worth a checkerboard over the view.
 */

import type { Rect } from '@/lib/tf2-hud/layout/geometry';
import type { DrawOp, PanelNode } from '@/lib/tf2-hud/scene/types';
import type { Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { TF_COND } from '../../sim/conditions';
import { isTextureCrosshair } from '../settings';
import { colorOf, elementNode, fontFrom, layoutBlock, textAt, units, type ElementEnv, type HudElement } from './elements';
import { blockProps } from './block-props';

const DAMAGE_FILE = 'resource/ui/huddamageaccount.res';
const ACCOUNT_FILE = 'resource/ui/hudaccountpanel.res';
const CALLER_FILE = 'resource/ui/mediccallerpanel.res';
export const VIEW_FILES: readonly string[] = [DAMAGE_FILE, ACCOUNT_FILE, CALLER_FILE];

/** Under every panel, in this order. */
const Z = { overlay: -300, scope: -200, charge: -190, hurt: -100, crosshair: -90 } as const;

const WHITE: Rgba = { r: 255, g: 255, b: 255, a: 255 };
const BLACK: Rgba = { r: 0, g: 0, b: 0, a: 255 };

const loaded = (env: ElementEnv, path: string): boolean => !!env.images?.get(path);
const screenRect = (env: ElementEnv): Rect => ({ x: 0, y: 0, w: env.screen.w, h: env.screen.h });

/** `TF_SCREEN_OVERLAY_MATERIAL_*`. The game keeps one at a time; the one that matters most is first. */
const OVERLAYS: readonly (readonly [number, string])[] = [
  [TF_COND.BURNING, 'imcookin'],
  [TF_COND.URINE, 'jarate_overlay'],
  [TF_COND.MAD_MILK, 'milk_screen'],
  [TF_COND.GAS, 'gas_overlay'],
  [TF_COND.BLEEDING, 'bleed_overlay'],
  [64, 'stealth_overlay'], // TF_COND_STEALTHED_USER_BUFF
  [TF_COND.PHASE, 'dodge_overlay'],
];

function overlayElement(env: ElementEnv): HudElement | null {
  const l = env.state.local;
  if (!l?.alive) return null;
  const c = l.conditions;
  const name = c.ubered
    ? `invuln_overlay_${l.team === 3 ? 'blue' : 'red'}`
    : OVERLAYS.find(([cond]) => c.active?.includes(cond))?.[1];
  const path = name && `materials/effects/${name}`;
  if (!path || !loaded(env, path)) return null;
  const rect = screenRect(env);
  return {
    id: 'ScreenOverlay',
    key: [path, rect.w, rect.h].join('|'),
    z: Z.overlay,
    build: () => [elementNode('ScreenOverlay', rect, [{ t: 'image', rect, path }])],
  };
}

/** The Classic has a scope of its own, the Sydney Sleeper a meter of its own. */
const CLASSIC = 1098;
const SLEEPER = 230;

/** `CHudScope::Paint`: four corners around the middle in 4:3, black beyond them. */
function scopeElement(env: ElementEnv): HudElement | null {
  const l = env.state.local;
  if (!l?.alive || !l.conditions.zoomed) return null;
  const alt = l.activeWeapon?.defindex === CLASSIC ? 'alt_' : '';
  // The materials that need no refraction (`$fallbackmaterial`), which look the same on a flat screen.
  const path = `materials/hud/scope_sniper_${alt}ul_dx80`;
  const { w, h } = env.screen;
  return {
    id: 'HudScope',
    key: [path, loaded(env, path), w, h].join('|'),
    z: Z.scope,
    build() {
      const [wide, tall] = w > h ? [Math.trunc((h * 4) / 3), h] : [w, Math.trunc((w * 3) / 4)];
      const cx = Math.trunc(w / 2);
      const cy = Math.trunc(h / 2);
      const hw = Math.trunc(wide / 2);
      const hh = Math.trunc(tall / 2);
      const ops: DrawOp[] = [];
      if (loaded(env, path)) {
        const corner = (x: number, y: number, rotate?: 1 | 2 | 3) =>
          ops.push({ t: 'image', rect: { x, y, w: hw, h: hh }, path, ...(rotate ? { rotate } : {}) });
        // The one corner turned: the lens is as round as it is wide.
        corner(cx - hw, cy - hh);
        corner(cx, cy - hh, 1);
        corner(cx, cy, 3);
        corner(cx - hw, cy, 2);
      } else {
        ops.push({ t: 'rect', rect: { x: cx - hw, y: cy, w: wide, h: 1 }, fill: BLACK, radius: 0 });
        ops.push({ t: 'rect', rect: { x: cx, y: cy - hh, w: 1, h: tall }, fill: BLACK, radius: 0 });
      }
      const bars: Rect[] = [
        { x: 0, y: 0, w: cx - hw, h },
        { x: cx + hw, y: 0, w: w - cx - hw, h },
        { x: 0, y: 0, w, h: cy - hh },
        { x: 0, y: cy + hh, w, h: h - cy - hh },
      ];
      for (const rect of bars) if (rect.w > 0 && rect.h > 0) ops.push({ t: 'rect', rect, fill: BLACK, radius: 0 });
      return [elementNode('HudScope', screenRect(env), ops)];
    },
  };
}

/** How much of the meter's width is lit, 0…1 of the texture: the white edge of `sniperscope_numbers`. */
export const chargeEdge = (charge: number): number => (4 + 12.5 * Math.max(0, Math.min(1, charge))) / 32;
/** The bars end here; the bolt and the "100%" after them light up with a full charge only. */
const BARS_END = 0.56;
/** What is not lit is `sniperscope_numbers`' grey. */
const DIM = 99 / 255;

/** `CHudScopeCharge`: the bars right of the scope that light up as the rifle charges. */
function scopeChargeElement(env: ElementEnv): HudElement | null {
  const l = env.state.local;
  const charge = l?.meters.sniperCharge ?? null;
  if (!l?.alive || !l.conditions.zoomed || charge === null) return null;
  const path = `materials/hud/sniperscope_numbers${l.activeWeapon?.defindex === SLEEPER ? 3 : 2}_lit`;
  if (!loaded(env, path)) return null;
  const { rect } = layoutBlock(env, 'HudScopeCharge', { xpos: 'c64', ypos: 'c-64', wide: '64', tall: '128' });
  const full = charge >= 1;
  const edge = Math.round(rect.w * (full ? 1 : chargeEdge(charge)));
  return {
    id: 'HudScopeCharge',
    key: [path, rect.x, rect.y, rect.w, edge].join('|'),
    z: Z.charge,
    build(): PanelNode[] {
      const part = (id: string, x0: number, x1: number, alpha: number): PanelNode =>
        elementNode(`HudScopeCharge/${id}`, { ...rect, x: rect.x + x0, w: x1 - x0 }, [{ t: 'image', rect, path }], {
          alpha,
          clip: { ...rect, x: rect.x + x0, w: x1 - x0 },
        });
      const end = Math.round(rect.w * BARS_END);
      return full ? [part('lit', 0, rect.w, 1)] : [part('lit', 0, edge, 1), part('dim', edge, end, DIM)];
    },
  };
}

const rgb = (css: string): Rgba => {
  const m = /(\d+)\D+(\d+)\D+(\d+)/.exec(css);
  return m ? { r: Number(m[1]), g: Number(m[2]), b: Number(m[3]), a: 255 } : { r: 200, g: 200, b: 200, a: 255 };
};

function crosshairElement(env: ElementEnv): HudElement | null {
  const l = env.state.local;
  const ch = env.ui.view?.crosshair;
  if (!ch || !isTextureCrosshair(ch.style) || !l?.alive || l.conditions.zoomed || l.conditions.taunting) return null;
  // `cl_crosshair_scale` counts real pixels: 32 is the texture at its own size.
  const size = Math.max(8, Math.round(32 * ch.scale));
  const icon = ch.style === 'default' ? env.icons.get('crosshair_default') : undefined;
  const path = icon?.path ?? `materials/vgui/crosshairs/${ch.style}`;
  const sheet = icon || ch.style !== 'default' ? env.images?.get(path) : null;
  const tint = rgb(ch.color);
  const cx = Math.trunc(env.screen.w / 2);
  const cy = Math.trunc(env.screen.h / 2);
  const rect: Rect = { x: cx - Math.trunc(size / 2), y: cy - Math.trunc(size / 2), w: size, h: size };
  return {
    id: 'HudCrosshair',
    key: [path, !!sheet, ch.color, rect.x, rect.y, size].join('|'),
    z: Z.crosshair,
    build() {
      let ops: DrawOp[];
      if (sheet && icon) {
        const k = size / icon.w;
        const at: Rect = { x: rect.x - icon.x * k, y: rect.y - icon.y * k, w: sheet.width * k, h: sheet.height * k };
        ops = [{ t: 'image', rect: at, path, tint }];
      } else if (sheet) {
        ops = [{ t: 'image', rect, path, tint }];
      } else {
        // The sheet is not there: a plain cross, so there is always something to aim with.
        const thick = Math.max(1, Math.round(size / 16));
        const arm = Math.round(size / 4);
        const line = (x: number, y: number, w: number, h: number): DrawOp => ({ t: 'rect', rect: { x, y, w, h }, fill: tint, radius: 0 });
        const half = Math.trunc(thick / 2);
        ops = [
          line(rect.x, cy - half, arm, thick),
          line(rect.x + size - arm, cy - half, arm, thick),
          line(cx - half, rect.y, thick, arm),
          line(cx - half, rect.y + size - arm, thick, arm),
        ];
      }
      return [elementNode('HudCrosshair', rect, ops, { clip: rect })];
    },
  };
}

const HURT_PATH = 'materials/vgui/damageindicator';

/** `CHudDamageIndicator::Paint`: a wedge for each hit, larger and longer for more damage, that fades at the end. */
function hurtElements(env: ElementEnv): HudElement[] {
  const hurts = env.state.hurts;
  if (!hurts?.length || !env.state.local?.alive || !loaded(env, HURT_PATH)) return [];
  const { props } = layoutBlock(env, 'HudDamageIndicator', {});
  const v = (key: string, fallback: number) => props.num(key.toLowerCase(), fallback);
  const s = env.screen.h / 480;
  return hurts.flatMap((h): HudElement[] => {
    const part = Math.min(1, h.amount / v('MaximumDamage', 100));
    const life = v('MinimumTime', 1) + (v('MaximumTime', 2) - v('MinimumTime', 1)) * part;
    const age = Math.max(0, env.state.now - h.at);
    if (age >= life) return [];
    const wide = Math.trunc((v('MinimumWidth', 10) + (v('MaximumWidth', 100) - v('MinimumWidth', 10)) * part) * s);
    const tall = Math.trunc((v('MinimumHeight', 20) + (v('MaximumHeight', 100) - v('MinimumHeight', 20)) * part) * s);
    const moved = env.still ? 1 : Math.min(1, age / v('TravelTime', 0.1));
    const radius = (v('StartRadius', 140) + (v('EndRadius', 120) - v('StartRadius', 140)) * moved) * s;
    const fadeAt = v('FadeOutPercentage', 0.7);
    const past = age / life;
    const alpha = past <= fadeAt ? 1 : Math.round((1 - (past - fadeAt) / (1 - fadeAt)) * 20) / 20;
    if (alpha <= 0) return [];
    const angle = Math.round(h.angle);
    const a = (angle * Math.PI) / 180;
    const x = Math.trunc(env.screen.w / 2 + radius * Math.sin(a));
    const y = Math.trunc(env.screen.h / 2 - radius * Math.cos(a));
    const id = `HudDamageIndicator/${h.id}`;
    return [
      {
        id,
        key: [x, y, wide, tall, angle, alpha].join('|'),
        z: Z.hurt,
        build() {
          const reach = Math.ceil(Math.hypot(wide, tall) / 2) + 1;
          const rect: Rect = { x: x - reach, y: y - reach, w: reach * 2, h: reach * 2 };
          const at: Rect = { x: x - wide / 2, y: y - tall / 2, w: wide, h: tall };
          return [elementNode(id, rect, [{ t: 'image', rect: at, path: HURT_PATH, angle }], { alpha })];
        },
      },
    ];
  });
}

/** `delta_lifetime`: numbers fade in the second half of their life. */
const DELTA_SECONDS = 1.5;
const deltaAlpha = (past: number): number => (past <= 0.5 ? 1 : Math.max(0, Math.round((1 - (past - 0.5) / 0.5) * 20) / 20));

function deltaElement(env: ElementEnv, id: string, words: string, font: string, color: Rgba, x: number, y: number, past: number): HudElement[] {
  const alpha = deltaAlpha(past);
  if (alpha <= 0 || past >= 1) return [];
  return [
    {
      id,
      key: [words, x, y, alpha, font, color.r, color.g, color.b].join('|'),
      z: 0,
      build() {
        const f = fontFrom(env.source.scheme, font, env.screen);
        const w = env.textWidth(words, f);
        return [elementNode(id, { x, y, w: w + 4, h: Math.ceil(f.px) + 4 }, [textAt(x, y, w, words, f, color)], { alpha })];
      },
    },
  ];
}

/** `CDamageAccountPanel`: the damage dealt, rising from over the victim's head. */
function damageElements(env: ElementEnv): HudElement[] {
  const { damageNumbers, local, now } = env.state;
  if (!env.ui.view?.damageNumbers || !damageNumbers.length || !local?.alive) return [];
  const text = env.source.readText(DAMAGE_FILE);
  const props = text === undefined ? undefined : blockProps(text, env.source, 'CDamageAccountPanel');
  // `hud_combattext_red` … 255 0 0, whatever the panel's NegativeColor says.
  const color: Rgba = { r: 255, g: 0, b: 0, a: 255 };
  return damageNumbers.flatMap((d) => {
    if (!d.screen) return [];
    const font = d.crit ? (props?.get('delta_item_font_big') ?? 'HudFontMedium') : (props?.get('delta_item_font') ?? 'HudFontSmall');
    const x = Math.trunc(d.screen.x * env.screen.w);
    const y = Math.trunc(d.screen.y * env.screen.h);
    return deltaElement(env, `CDamageAccountPanel/${d.id}`, `-${d.amount}`, font, color, x, y, (now - d.at) / DELTA_SECONDS);
  });
}

/** `CHudAccountPanel`: metal gained and spent, rising over the metal count. */
function metalElements(env: ElementEnv): HudElement[] {
  const deltas = env.state.metalDeltas;
  if (!deltas?.length || !env.state.local?.alive) return [];
  const text = env.source.readText(ACCOUNT_FILE);
  const props = text === undefined ? undefined : blockProps(text, env.source, 'CHudAccountPanel');
  const { rect } = layoutBlock(env, 'CHudAccountPanel', { xpos: 'r162', ypos: 'r152', wide: '116', tall: '180' });
  const num = (k: string, d: number) => units(env, props?.num(k, d) ?? d);
  const [x0, y0, y1] = [num('delta_item_x', 28), num('delta_item_start_y', 90), num('delta_item_end_y', 70)];
  const x1 = props?.get('delta_item_end_x') === undefined ? x0 : num('delta_item_end_x', 28);
  const font = props?.get('delta_item_font') ?? 'HudFontMedium';
  return deltas.flatMap((d) => {
    const past = (env.state.now - d.at) / DELTA_SECONDS;
    const at = env.still ? 1 : past;
    const color =
      d.amount > 0
        ? colorOf(env.source.scheme, props?.get('positivecolor'), { r: 0, g: 255, b: 0, a: 255 })
        : colorOf(env.source.scheme, props?.get('negativecolor'), { r: 255, g: 0, b: 0, a: 255 });
    const x = rect.x + Math.trunc(x0 + (x1 - x0) * at);
    const y = rect.y + Math.trunc(y0 + (y1 - y0) * at);
    return deltaElement(env, `CHudAccountPanel/${d.id}`, `${d.amount > 0 ? '+' : ''}${d.amount}`, font, color, x, y, past);
  });
}

const ARROW_PATH = 'materials/hud/medic_arrow';

/** `CTFMedicCallerPanel`: a caller out of sight, on a circle around the middle with an arrow, or faint over him. */
function callerElements(env: ElementEnv): HudElement[] {
  const text = env.state.callers?.length ? env.source.readText(CALLER_FILE) : undefined;
  if (text === undefined) return [];
  // XRES and YRES: the panel is measured by the screen's width across and its height down.
  const xres = (n: number) => Math.trunc((n * env.screen.w) / 640);
  const yres = (n: number) => Math.trunc((n * env.screen.h) / 480);
  return (env.state.callers ?? []).map((c): HudElement => {
    const wide = xres(56);
    const tall = yres(48);
    const a = (Math.round(c.angle) * Math.PI) / 180;
    const cx = c.screen ? Math.trunc(c.screen.x * env.screen.w) : Math.trunc(env.screen.w / 2 + yres(100) * Math.sin(a));
    const cy = c.screen ? Math.trunc(c.screen.y * env.screen.h) : Math.trunc(env.screen.h / 2 - yres(100) * Math.cos(a));
    const scale = Math.round(c.scale * 20) / 20;
    const hurt = Math.min(1, Math.round((c.hurt + 75 / 255) * 20) / 20);
    const id = `MedicCallerPanel/${c.id}`;
    return {
      id,
      key: [cx, cy, scale, hurt, c.burning, c.bleeding, !!c.screen, c.angle > 0, env.screen.w, env.screen.h].join('|'),
      z: 0,
      build() {
        const rect: Rect = { x: cx - Math.trunc(wide / 2), y: cy - Math.trunc(tall / 2), w: wide, h: tall };
        const part = (name: string, on: boolean, alpha = 1): PanelNode[] => {
          const p = on ? blockProps(text, env.source, name) : undefined;
          const image = p?.get('image');
          if (!p || !image) return [];
          const w = Math.trunc(units(env, p.num('wide', 30)) * scale);
          const h = Math.trunc(units(env, p.num('tall', 30)) * scale);
          const at: Rect = { x: cx - Math.trunc(w / 2), y: cy - Math.trunc(h / 2), w, h };
          const path = `materials/${image.replace(/^\.\.\//, '')}`.toLowerCase();
          return [elementNode(`${id}/${name}`, at, [{ t: 'image', rect: at, path }], { alpha: alpha * (c.screen ? 92 / 255 : 1), clip: rect })];
        };
        const arrow: Rect = {
          x: c.angle > 0 ? rect.x + wide - xres(16) : rect.x,
          y: rect.y + Math.trunc((tall - yres(24)) / 2),
          w: xres(16),
          h: yres(24),
        };
        return [
          ...part('CallerBG', true),
          ...part('CallerBurning', c.burning),
          ...part('CallerHealth', true, hurt),
          ...part('CallerBleeding', c.bleeding),
          ...(c.screen
            ? []
            : [elementNode(`${id}/arrow`, arrow, [{ t: 'image', rect: arrow, path: ARROW_PATH, tint: WHITE, ...(c.angle > 0 ? {} : { rotate: 3 as const }) }])]),
        ];
      },
    };
  });
}

export function viewElements(env: ElementEnv): HudElement[] {
  return [
    overlayElement(env),
    scopeElement(env),
    scopeChargeElement(env),
    crosshairElement(env),
    ...hurtElements(env),
    ...damageElements(env),
    ...metalElements(env),
    ...callerElements(env),
  ].filter((e) => e !== null);
}
