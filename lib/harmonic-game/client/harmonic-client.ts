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
import type { PostOptions } from '../../tf2-game/render/post';
import { compileLevel, type BakeMode, type CullMode } from '../compiler';
import { createHarmonicAssets } from '../assets';
import { createHarmonicModelLibrary } from '../assets/models/library';
import { createProceduralTextureCache } from '../assets/texture-cache';
import { loadPhotoIndex, photoMaterials, type PhotoMaterials } from './photo';
import { HARMONIC_LEVELS, findHarmonicLevel } from '../levels';
import { attachHarmonicSim, harmonicSim } from '../sim';
import type { SpWorld } from '../../sp-game/world/sp-world';
import { onPhaseLevelReady } from './phase-view';
import { createHarmonicAudio } from '../audio/player';
import { applyNarrativeHud } from '../narrative';
import { readHudState } from './hud-state';
import { saveLevelStart } from './save';
import { noteChapterReached } from '../narrative/flags';
import { ChapterFlow } from './flow';

export type HarmonicClientOptions = Omit<
  SpClientOptions,
  'game' | 'map' | 'content' | 'transition'
> & {
  /** A level id from `HARMONIC_LEVELS`; defaults to the first. */
  level?: string;
  /** Lightmap bake (H5.1); defaults from the Quality setting (`bakeModeFor`). */
  bake?: BakeMode;
  /** Debug switches for A/B comparisons (H5.2): `cull: 'off'` keeps every face, `vis: 'all'` drops the PVS. */
  compile?: HarmonicCompileDebug;
  /** Realistic-graphics switches (H7.2), all on by default; `false` for A/B comparisons and tests. */
  graphics?: HarmonicGraphics;
};

export interface HarmonicGraphics {
  /** Bumped lightmaps + normal-mapped surfaces. */
  bump?: boolean;
  /** HDR frame, filmic tone map and bloom (bloom is dropped on the phone tier by the client). */
  post?: boolean;
}

/** The image look every level starts from; a level's `grade` adjusts exposure and bloom strength. */
export const HARMONIC_POST: PostOptions = {
  toneMapping: 'filmic',
  exposure: 1,
  bloom: { strength: 0.12, threshold: 0.9, radius: 0.6 },
};

/** The post options for a level (`LevelSource.grade` over `HARMONIC_POST`). */
export function postOptionsFor(
  grade: { exposure?: number; bloom?: number } | undefined,
): PostOptions {
  const b = HARMONIC_POST.bloom;
  return {
    ...HARMONIC_POST,
    exposure: grade?.exposure ?? HARMONIC_POST.exposure,
    bloom: b ? { ...b, strength: grade?.bloom ?? b.strength } : null,
  };
}

export interface HarmonicCompileDebug {
  cull?: CullMode;
  vis?: 'all';
}

/**
 * The lightmap bake for a Quality setting: `high` and a capable `auto` device bake `full`, every
 * other tier `fast`. (`off` is only for tests and A/B shots: unbaked levels read as fullbright.)
 */
export function bakeModeFor(
  quality: string,
  nav?: Pick<Navigator, 'hardwareConcurrency' | 'userAgent'>,
): BakeMode {
  // 'full' takes ~4.5 s for a chapter on the main thread (no bake worker yet), so only an
  // explicit High picks it; Auto always takes 'fast' (~0.8 s). `nav` is kept for when a worker
  // makes 'full' cheap enough to choose by hardware.
  void nav;
  return quality === 'high' ? 'full' : 'fast';
}

/** The content seam for Harmonic: no network, no game install. */
export function harmonicContent(
  bake: BakeMode = 'fast',
  debug: HarmonicCompileDebug = {},
  graphics: HarmonicGraphics = {},
): SpContent {
  const bump = graphics.bump !== false;
  const post = graphics.post !== false;
  const grades = new Map<string, { exposure?: number; bloom?: number } | undefined>(); // per loaded level
  let world: SpWorld | null = null; // the current level's sim, for the narrative HUD slice
  // The photographic materials of the level being loaded (H7.1); none → today's procedural look.
  let photo: PhotoMaterials = photoMaterials(null);
  const flow = new ChapterFlow(); // chapter transitions and endings (H3.2)
  return {
    bumpLighting: bump,
    post: post ? (map) => postOptionsFor(grades.get(map)) : undefined,
    maps: HARMONIC_LEVELS.map((l) => ({ name: l.id, title: l.titleDefault })),
    async loadLevel(map, progress) {
      const level = findHarmonicLevel(map);
      if (!level) throw new Error(`unknown Harmonic level "${map}"`);
      progress.begin('map', 1);
      photo = photoMaterials(await loadPhotoIndex());
      const source = level.source();
      grades.set(level.id, source.grade);
      const compiled = compileLevel(debug.vis ? { ...source, vis: debug.vis } : source, {
        materials: photo.lookup,
        bake,
        cull: debug.cull,
        bakeSettings: { bump },
      });
      progress.finish('map');
      saveLevelStart(level.id); // the Continue slot (H1.4)
      noteChapterReached(level.id);
      flow.levelLoaded(level.id);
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
        remote: photo.textureUrls,
      }),
    // Procedural models: an in-memory index and a stub loader (assets/models/library.ts).
    createModels: () => createHarmonicModelLibrary(),
    // Nothing from the HL2/Portal channels: no suit HUD (Harmonic's own HUD rides `hud`) and no
    // write to the HL2 save slot (Harmonic saves in loadLevel).
    // Sound is Harmonic's own synthesised bank, injected through `createAudio` (H3.3).
    features: { audio: false, suitHud: false, saves: false },
    onLevelReady: (ctx) => {
      const off = onPhaseLevelReady(ctx);
      return () => {
        flow.cancel();
        off?.();
      };
    },
    onClientCommand: (command, host) => flow.handle(command, host),
    createAudio: createHarmonicAudio,
    hud: (snap, now) =>
      Object.assign(
        applyNarrativeHud(readHudState(snap, world ? harmonicSim(world) : null), world, now),
        flow.readHud(now),
      ),
  };
}

export function createHarmonicClient(opts: HarmonicClientOptions): SpClient {
  const { level, bake, compile, graphics, ...mount } = opts;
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
      compile,
      graphics,
    ),
  });
}
