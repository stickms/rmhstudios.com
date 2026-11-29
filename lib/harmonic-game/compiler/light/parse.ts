/**
 * Reads the light entities of a level source into `LevelLights`. Keys (all optional):
 *
 *   light / light_spot:  color "r g b" (sRGB 0..255) · intensity · radius · falloff · bounce · size
 *                        light_spot also: angles "pitch yaw 0" · cone · inner (degrees)
 *   light_environment:   color · intensity (sun) · yaw · elevation (sun position, degrees)
 *                        sky "r g b" · skyintensity · skyabove
 *
 * Spawnflag 1 on a `light` means "initially dark" in Source; such a light does not bake.
 */
import type { EntitySource, LevelSource } from '../types';
import type { EnvironmentLight, LevelLights, PointLight } from './types';

export const DEFAULT_LIGHT_COLOR: [number, number, number] = [255, 236, 208];
export const DEFAULT_SKY_COLOR: [number, number, number] = [200, 214, 236];
export const DEFAULT_SUN_COLOR: [number, number, number] = [255, 244, 228];
export const DEFAULT_FILL_COLOR: [number, number, number] = [196, 208, 228];
/** Level-wide fill when the source does not set `ambientLight`. */
export const DEFAULT_FILL_INTENSITY = 0.035;
export const DEFAULT_LIGHT_RADIUS = 512;
export const DEFAULT_LIGHT_FALLOFF = 96;
export const DEFAULT_LIGHT_BOUNCE = 0.15;
export const DEFAULT_LIGHT_SIZE = 6;
export const DEFAULT_SUN_ELEVATION = 50;
export const DEFAULT_SKY_INTENSITY = 0.5;
export const DEFAULT_SPOT_CONE = 45;
/** A spot's inner cone as a fraction of its outer. */
export const SPOT_INNER_FRACTION = 0.7;

const GAMMA = 2.2;
const DEG = Math.PI / 180;

const toLinear = (c: [number, number, number]): [number, number, number] => [
  Math.pow(Math.max(0, c[0]) / 255, GAMMA),
  Math.pow(Math.max(0, c[1]) / 255, GAMMA),
  Math.pow(Math.max(0, c[2]) / 255, GAMMA),
];

function number(e: EntitySource, key: string, d: number): number {
  const v = e.keys?.[key];
  if (v === undefined) return d;
  const n = parseFloat(v);
  return Number.isFinite(n) ? n : d;
}

function color(
  e: EntitySource,
  key: string,
  d: [number, number, number],
): [number, number, number] {
  const v = e.keys?.[key];
  if (v === undefined) return d;
  const p = v.trim().split(/\s+/).map(Number);
  if (p.length < 3 || p.some((x) => !Number.isFinite(x))) return d;
  return [p[0], p[1], p[2]];
}

function point(e: EntitySource, spot: boolean): PointLight | null {
  if (!e.origin) return null;
  if ((parseInt(e.keys?.spawnflags ?? '0', 10) & 1) !== 0) return null;
  const l: PointLight = {
    origin: e.origin,
    color: toLinear(color(e, 'color', DEFAULT_LIGHT_COLOR)),
    intensity: Math.max(0, number(e, 'intensity', 1)),
    radius: Math.max(1, number(e, 'radius', DEFAULT_LIGHT_RADIUS)),
    falloff: Math.max(1, number(e, 'falloff', DEFAULT_LIGHT_FALLOFF)),
    bounce: Math.max(0, number(e, 'bounce', DEFAULT_LIGHT_BOUNCE)),
    size: Math.max(0, number(e, 'size', DEFAULT_LIGHT_SIZE)),
  };
  if (spot) {
    const pitch = (e.angles?.x ?? 0) * DEG;
    const yaw = (e.angles?.y ?? 0) * DEG;
    l.spotDir = {
      x: Math.cos(pitch) * Math.cos(yaw),
      y: Math.cos(pitch) * Math.sin(yaw),
      z: -Math.sin(pitch),
    };
    const outer = Math.min(89, Math.max(1, number(e, 'cone', DEFAULT_SPOT_CONE)));
    const inner = Math.min(outer, Math.max(0, number(e, 'inner', outer * SPOT_INNER_FRACTION)));
    l.cosOuter = Math.cos(outer * DEG);
    l.cosInner = Math.cos(inner * DEG);
  }
  return l;
}

function environment(e: EntitySource): EnvironmentLight {
  const yaw = number(e, 'yaw', 0) * DEG;
  const el = number(e, 'elevation', DEFAULT_SUN_ELEVATION) * DEG;
  const sun = toLinear(color(e, 'color', DEFAULT_SUN_COLOR));
  const sky = toLinear(color(e, 'sky', DEFAULT_SKY_COLOR));
  const si = Math.max(0, number(e, 'intensity', 1));
  const ki = Math.max(0, number(e, 'skyintensity', DEFAULT_SKY_INTENSITY));
  return {
    sunDir: { x: Math.cos(el) * Math.cos(yaw), y: Math.cos(el) * Math.sin(yaw), z: Math.sin(el) },
    sun: [sun[0] * si, sun[1] * si, sun[2] * si],
    sky: [sky[0] * ki, sky[1] * ki, sky[2] * ki],
    skyAbove: number(e, 'skyabove', Infinity),
  };
}

/** The level's lights, in entity order (deterministic). */
export function parseLights(src: LevelSource): LevelLights {
  const points: PointLight[] = [];
  let env: EnvironmentLight | null = null;
  for (const e of src.entities) {
    if (e.classname === 'light' || e.classname === 'light_spot') {
      const p = point(e, e.classname === 'light_spot');
      if (p) points.push(p);
    } else if (e.classname === 'light_environment' && !env) {
      env = environment(e);
    }
  }
  const a = src.ambientLight;
  const fillColor = toLinear(a?.color ?? DEFAULT_FILL_COLOR);
  const k = a ? a.intensity : DEFAULT_FILL_INTENSITY;
  return { points, env, fill: [fillColor[0] * k, fillColor[1] * k, fillColor[2] * k] };
}

const gamma = (v: number): number =>
  Math.round(255 * Math.pow(Math.min(1, Math.max(0, v)), 1 / GAMMA));

/**
 * The keys the runtime reads from a `light_environment` (render/lighting.ts `parseLightEnvironment`):
 * the sun on models, `_ambient`, and the direction. The bake writes them so entities share the sun.
 */
export function engineEnvironmentKeys(env: EnvironmentLight): Array<[string, string]> {
  const mx = Math.max(env.sun[0], env.sun[1], env.sun[2], 1e-6);
  const smx = Math.max(env.sky[0], env.sky[1], env.sky[2], 1e-6);
  const col = (c: [number, number, number], m: number): string =>
    `${gamma(c[0] / m)} ${gamma(c[1] / m)} ${gamma(c[2] / m)}`;
  const pitch = -Math.asin(Math.max(-1, Math.min(1, env.sunDir.z))) / DEG;
  const yaw = Math.atan2(env.sunDir.y, env.sunDir.x) / DEG;
  const r = (n: number): string => String(Math.round(n * 100) / 100);
  return [
    // "r g b brightness": linear sun = (rgb/255)^2.2 * brightness/255.
    ['_light', `${col(env.sun, mx)} ${r(mx * 255)}`],
    ['_ambient', `${col(env.sky, smx)} ${r(smx * 255)}`],
    ['pitch', r(pitch)],
    ['angles', `${r(pitch)} ${r(yaw + 180)} 0`],
  ];
}
