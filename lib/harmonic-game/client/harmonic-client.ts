/**
 * Harmonic's client: the HL2/Portal single-player client (`SpClient`) with Harmonic's content
 * injected through its `content` seam — levels compiled in the browser by `compileLevel`, textures
 * generated on demand, and `SpAssets` from TypeScript. The simulation is the `'hl2'` one (plan D9).
 * Death reloads the level-start checkpoint inside the world (`SpWorld.reloadAfterDeath`).
 *
 * Browser only (it imports the procedural texture cache).
 */
import {
  createSpClient,
  type SpClient,
  type SpClientOptions,
  type SpContent,
} from '../../tf2-game/client/sp-client';
import { compileLevel, type BakeMode } from '../compiler';
import { HARMONIC_MATERIAL_LOOKUP, createHarmonicAssets } from '../assets';
import { createHarmonicModelLibrary } from '../assets/models/library';
import { createProceduralTextureCache } from '../assets/texture-cache';
import { HARMONIC_LEVELS, findHarmonicLevel } from '../levels';
import { attachHarmonicSim, harmonicSim } from '../sim';
import type { SpWorld } from '../../sp-game/world/sp-world';
import { onPhaseLevelReady } from './phase-view';
import { createHarmonicAudio } from '../audio/player';
import { applyNarrativeHud } from '../narrative';
import { readHudState } from './hud-state';
import { saveLevelStart } from './save';

export type HarmonicClientOptions = Omit<
  SpClientOptions,
  'game' | 'map' | 'content' | 'transition'
> & {
  /** A level id from `HARMONIC_LEVELS`; defaults to the first. */
  level?: string;
  /** Lightmap bake (H5.1); defaults from the Quality setting (`bakeModeFor`). */
  bake?: BakeMode;
};

/**
 * The lightmap bake for a Quality setting: `high` and a capable `auto` device bake `full`, every
 * other tier `fast`. (`off` is only for tests and A/B shots: unbaked levels read as fullbright.)
 */
export function bakeModeFor(
  quality: string,
  nav?: Pick<Navigator, 'hardwareConcurrency' | 'userAgent'>,
): BakeMode {
  if (quality === 'high') return 'full';
  if (quality !== 'auto') return 'fast';
  const mobile = /Android|iPhone|iPad|iPod|Mobile/i.test(nav?.userAgent ?? '');
  return !mobile && (nav?.hardwareConcurrency ?? 0) >= 8 ? 'full' : 'fast';
}

/** The content seam for Harmonic: no network, no game install. */
export function harmonicContent(bake: BakeMode = 'fast'): SpContent {
  let world: SpWorld | null = null; // the current level's sim, for the narrative HUD slice
  return {
    maps: HARMONIC_LEVELS.map((l) => ({ name: l.id, title: l.titleDefault })),
    async loadLevel(map, progress) {
      const level = findHarmonicLevel(map);
      if (!level) throw new Error(`unknown Harmonic level "${map}"`);
      progress.begin('map', 1);
      const compiled = compileLevel(level.source(), { materials: HARMONIC_MATERIAL_LOOKUP, bake });
      progress.finish('map');
      saveLevelStart(level.id); // the Continue slot (H1.4)
      return {
        bsp: compiled.bsp,
        manifest: compiled.manifest,
        hulls: null,
        title: level.titleDefault,
      };
    },
    createAssets: async () => createHarmonicAssets(),
    attachWorld: (w) => {
      world = w;
      return attachHarmonicSim(w);
    },
    weaponContext: (w) => harmonicSim(w)?.weapons.weaponContext(),
    viewModel: (w) => harmonicSim(w)?.weapons.viewFrame() ?? null,
    createTextures: (core) =>
      createProceduralTextureCache({
        renderer: core.renderer,
        maxSize: core.plan.maxTextureSize,
        anisotropy: core.plan.anisotropy,
      }),
    // Procedural models: an in-memory index and a stub loader (assets/models/library.ts).
    createModels: () => createHarmonicModelLibrary(),
    // Nothing from the HL2/Portal channels: no suit HUD (Harmonic's own HUD rides `hud`) and no
    // write to the HL2 save slot (Harmonic saves in loadLevel).
    // Sound is Harmonic's own synthesised bank, injected through `createAudio` (H3.3).
    features: { audio: false, suitHud: false, saves: false },
    onLevelReady: (ctx) => onPhaseLevelReady(ctx),
    createAudio: createHarmonicAudio,
    hud: (snap, now) =>
      applyNarrativeHud(readHudState(snap, world ? harmonicSim(world) : null), world, now),
  };
}

export function createHarmonicClient(opts: HarmonicClientOptions): SpClient {
  const { level, bake, ...mount } = opts;
  return createSpClient({
    ...mount,
    game: 'hl2',
    map: level ?? HARMONIC_LEVELS[0].id,
    content: harmonicContent(
      bake ??
        bakeModeFor(
          opts.settings.quality,
          typeof navigator === 'undefined' ? undefined : navigator,
        ),
    ),
  });
}
