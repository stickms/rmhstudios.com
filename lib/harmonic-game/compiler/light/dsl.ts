/**
 * Level-source helpers for the lights the bake reads (`light`, `light_spot`, `light_environment`).
 * They are ordinary `EntitySource`s; the keys are documented here and parsed in `parse.ts`.
 * Colours are sRGB 0..255 like every other colour in the DSL.
 */
import type { EntitySource, Vec3 } from '../types';

type Rgb = [number, number, number];

const num = (n: number): string => String(Math.round(n * 1e4) / 1e4);
const rgb = (c: Rgb): string => `${num(c[0])} ${num(c[1])} ${num(c[2])}`;

export interface PointLightOptions {
  origin: Vec3;
  /** sRGB 0..255. Default a warm white. */
  color?: Rgb;
  /** Default 1 (a surface facing the light at `falloff` units reads 0.5). */
  intensity?: number;
  /** Cut-off distance, units. Default 512. */
  radius?: number;
  /** Half-light distance, units. Default 96. */
  falloff?: number;
  /** Shadow-side fill, 0..1. Default 0.15. */
  bounce?: number;
  /** Bulb radius for soft shadows. Default 6. */
  size?: number;
  name?: string;
}

/** A point light (`light`). */
export function pointLight(o: PointLightOptions): EntitySource {
  const keys: Record<string, string> = {};
  if (o.name) keys.targetname = o.name;
  if (o.color) keys.color = rgb(o.color);
  if (o.intensity !== undefined) keys.intensity = num(o.intensity);
  if (o.radius !== undefined) keys.radius = num(o.radius);
  if (o.falloff !== undefined) keys.falloff = num(o.falloff);
  if (o.bounce !== undefined) keys.bounce = num(o.bounce);
  if (o.size !== undefined) keys.size = num(o.size);
  return { classname: 'light', origin: o.origin, keys };
}

export interface SpotLightOptions extends PointLightOptions {
  /** Source angles: pitch (positive looks DOWN) and yaw, degrees. */
  pitch: number;
  yaw: number;
  /** Outer half-angle, degrees. Default 45. */
  cone?: number;
  /** Inner half-angle (full strength within), degrees. Default 70% of `cone`. */
  inner?: number;
}

/** A spot light (`light_spot`). */
export function spotLight(o: SpotLightOptions): EntitySource {
  const e = pointLight(o);
  e.classname = 'light_spot';
  e.angles = { x: o.pitch, y: o.yaw, z: 0 };
  if (o.cone !== undefined) e.keys!.cone = num(o.cone);
  if (o.inner !== undefined) e.keys!.inner = num(o.inner);
  return e;
}

export interface EnvironmentOptions {
  /** Sun colour, sRGB 0..255. */
  color?: Rgb;
  /** Sun strength (linear), default 1. 0 for a fully overcast sky. */
  intensity?: number;
  /** Heading of the sun (the direction it sits in), degrees. */
  yaw?: number;
  /** Sun height above the horizon, degrees. Default 50. */
  elevation?: number;
  /** Sky (ambient dome) colour, sRGB 0..255. */
  sky?: Rgb;
  /** Sky strength (linear). Default 0.5. */
  skyIntensity?: number;
  /** Rays ending above this z count as sky (for levels roofed by a fogged slab, not a sky brush). */
  skyAbove?: number;
}

/** The outdoor light (`light_environment`): a sun plus an ambient sky. At most one per level. */
export function lightEnvironment(o: EnvironmentOptions = {}): EntitySource {
  const keys: Record<string, string> = {
    yaw: num(o.yaw ?? 0),
    elevation: num(o.elevation ?? 50),
  };
  if (o.color) keys.color = rgb(o.color);
  if (o.intensity !== undefined) keys.intensity = num(o.intensity);
  if (o.sky) keys.sky = rgb(o.sky);
  if (o.skyIntensity !== undefined) keys.skyintensity = num(o.skyIntensity);
  if (o.skyAbove !== undefined) keys.skyabove = num(o.skyAbove);
  return { classname: 'light_environment', origin: { x: 0, y: 0, z: 0 }, keys };
}

export type { Vec3 };
