/**
 * Lighting types (H5.1): the bake modes, their tunables, and the parsed light sources.
 * Environment-agnostic: no DOM.
 */
import type { Vec3 } from '../types';

/** `off` keeps every face fullbright (`lightOfs = -1`); `fast` and `full` bake lightmaps. */
export type BakeMode = 'off' | 'fast' | 'full';

/** Every tunable of the bake. A preset per mode; `compileLevel({ bakeSettings })` overrides single values. */
export interface BakeSettings {
  /** World units per luxel on a face that needs no coarsening. */
  luxelSize: number;
  /** Most luxels along one axis of a face (before the +1 border luxel). */
  maxDim: number;
  /** Most luxels on one face, `(w+1)*(h+1)`; larger faces get coarser luxels. */
  maxFaceLuxels: number;
  /** Hemisphere rays per luxel toward the sky (needs a `light_environment`). */
  skyRays: number;
  /** Short hemisphere rays per luxel for ambient occlusion of the fill light. */
  aoRays: number;
  /** Reach of an ambient-occlusion ray, in units. */
  aoRadius: number;
  /** Shadow rays per point light and luxel (>1 samples the light's `size`: soft shadows). */
  softShadowRays: number;
  /** Visibility probes for a point light's bounce fill (lifted off the surface). */
  bounceProbes: number;
  /** Blur the indirect term (sky, fill, bounce) with a 3x3 kernel to hide the ray pattern. */
  blur: boolean;
  /**
   * Bake Source's bumped lightmaps (H7.2) for faces whose material has a normal map: three more
   * luxel blocks per face, from the same traces. Default true; set false to bake flat only.
   */
  bump?: boolean;
  /** Directions per leaf ambient sample. */
  leafRays: number;
  /** Most ambient samples along one axis of a leaf. */
  leafAxisSamples: number;
  /** Units of leaf extent per extra ambient sample along an axis. */
  leafSpacing: number;
}

export interface PointLight {
  origin: Vec3;
  /** Linear RGB, 0..1. */
  color: [number, number, number];
  /** Linear value on a surface facing the light at `falloff` units is `intensity / 2`. */
  intensity: number;
  /** Beyond this distance the light is zero. */
  radius: number;
  /** Distance at which the inverse-square falloff has halved the light. */
  falloff: number;
  /** Fraction of the unshadowed light that fills the shadowed side (room bounce). */
  bounce: number;
  /** Radius of the bulb: the penumbra of soft shadows. */
  size: number;
  /** Spot: unit direction the cone points along. */
  spotDir?: Vec3;
  /** Spot: cos of the outer half-angle (no light beyond) and of the inner (full light within). */
  cosOuter?: number;
  cosInner?: number;
}

export interface EnvironmentLight {
  /** Unit vector pointing TOWARD the sun. */
  sunDir: Vec3;
  /** Linear RGB sun colour times intensity. */
  sun: [number, number, number];
  /** Linear RGB sky colour times intensity: light from the whole dome. */
  sky: [number, number, number];
  /** A ray that ends above this height counts as sky (levels roofed by a fogged slab). */
  skyAbove: number;
}

export interface LevelLights {
  points: PointLight[];
  env: EnvironmentLight | null;
  /** Linear RGB level-wide fill (occluded by ambient occlusion). */
  fill: [number, number, number];
}

/** Classnames the compiler consumes (they never reach the runtime entity lump, except the environment's engine keys). */
export const LIGHT_CLASSES: ReadonlySet<string> = new Set([
  'light',
  'light_spot',
  'light_environment',
]);
