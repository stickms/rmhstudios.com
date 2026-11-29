/**
 * Lighting for compiled levels (H5.1): light entities in the DSL, the lightmap bake, and the
 * quality presets. See `bake.ts` for the method.
 */
import type { BakeMode, BakeSettings } from './types';

export * from './types';
export { pointLight, spotLight, lightEnvironment } from './dsl';
export type { PointLightOptions, SpotLightOptions, EnvironmentOptions } from './dsl';
export { parseLights, engineEnvironmentKeys } from './parse';
export { bakeLighting, readFaceLuxels } from './bake';
export type { BakeStats } from './bake';

/** The tunables per mode (`off` bakes nothing). */
export const BAKE_PRESETS: Record<Exclude<BakeMode, 'off'>, BakeSettings> = {
  fast: {
    luxelSize: 24,
    maxDim: 48,
    maxFaceLuxels: 900,
    skyRays: 5,
    aoRays: 4,
    aoRadius: 96,
    softShadowRays: 1,
    bounceProbes: 1,
    blur: true,
    leafRays: 12,
    leafAxisSamples: 2,
    leafSpacing: 512,
  },
  full: {
    luxelSize: 12,
    maxDim: 64,
    maxFaceLuxels: 3600,
    skyRays: 14,
    aoRays: 10,
    aoRadius: 96,
    softShadowRays: 4,
    bounceProbes: 2,
    blur: true,
    leafRays: 32,
    leafAxisSamples: 3,
    leafSpacing: 256,
  },
};
