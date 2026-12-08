/**
 * When a 3D scene may run, as pure functions of what the browser reports, plus the small reads that gather those
 * facts on the client. Nothing here imports three: `Scene.tsx` (which a route reaches) uses it to decide whether the
 * lazy stage is fetched at all.
 *
 * The rule (spec, "3D scenes"): the stage mounts only when ALL hold: client, WebGL available, motion allowed and not
 * Still, a fine pointer or a screen 820px wide or more, not a low-end device, the stage has not failed (a lost
 * context) and the host is within one screen of the viewport. Once mounted it stays until the host is more than two
 * screens away (the gap between one and two screens is hysteresis, so a reader hovering at the edge does not
 * mount and unmount a context on every nudge).
 */
import { isLowEndCapability } from '@/lib/low-end';
import { prefersReducedMotion } from '../tape/prefers';

export interface SceneEnv {
  /** Rendering in a browser (false on the server and before hydration). */
  client: boolean;
  /** A WebGL context can be created. */
  webgl: boolean;
  /** Reduced motion, from the system or the site's "Motion: Still" setting. */
  reducedMotion: boolean;
  /** `(pointer: fine)` matches. */
  finePointer: boolean;
  /** The window's inner width in CSS px. */
  width: number;
  /** `isLowEndCapability()` (Data Saver, a slow link, little memory, two cores, a software renderer). */
  lowEnd: boolean;
  /** This scene's stage already failed in this session (a lost context, a load error). */
  failed: boolean;
}

/** How far the host is from the viewport, in screens of the tape's scroller. */
export type Proximity = 'near' | 'keep' | 'far';

/** The width at which a coarse pointer still gets the live scene (a tablet in landscape, a laptop with touch). */
export const SCENE_MIN_WIDTH = 820;

/** May a scene ever run in this environment (ignoring where the host is)? */
export function sceneAllowed(env: SceneEnv): boolean {
  return (
    env.client &&
    env.webgl &&
    !env.reducedMotion &&
    (env.finePointer || env.width >= SCENE_MIN_WIDTH) &&
    !env.lowEnd &&
    !env.failed
  );
}

/**
 * Should the stage be mounted next, given whether it is mounted now? Mount at `near` (within one screen), keep it
 * through `keep` (one to two screens), unmount at `far` (beyond two), and unmount at once whenever the environment
 * stops allowing it (reduced motion switched on, Still chosen, a lost context).
 */
export function nextMounted(mounted: boolean, env: SceneEnv, proximity: Proximity): boolean {
  if (!sceneAllowed(env)) return false;
  if (proximity === 'near') return true;
  if (proximity === 'far') return false;
  return mounted;
}

/** The proximity from the two observers: within one screen, and within two. */
export function proximityOf(withinOne: boolean, withinTwo: boolean): Proximity {
  if (withinOne) return 'near';
  return withinTwo ? 'keep' : 'far';
}

let probed: boolean | null = null;

/** Can a WebGL context be created here? The probe context is released at once; the answer is cached for the page. */
export function webglAvailable(): boolean {
  if (probed !== null) return probed;
  if (typeof document === 'undefined') return false;
  try {
    const canvas = document.createElement('canvas');
    const gl = (canvas.getContext('webgl2') ?? canvas.getContext('webgl')) as WebGLRenderingContext | null;
    probed = Boolean(gl);
    gl?.getExtension('WEBGL_lose_context')?.loseContext();
  } catch {
    probed = false;
  }
  return probed;
}

/** The environment as it stands now, read on the client. `failed` is the caller's own memory. */
export function readSceneEnv(failed: boolean): SceneEnv {
  if (typeof window === 'undefined') {
    return {
      client: false,
      webgl: false,
      reducedMotion: false,
      finePointer: false,
      width: 0,
      lowEnd: false,
      failed,
    };
  }
  const reducedMotion = prefersReducedMotion();
  return {
    client: true,
    // Skip the probe (it creates a context) when motion already rules the scene out.
    webgl: reducedMotion ? false : webglAvailable(),
    reducedMotion,
    finePointer: typeof window.matchMedia === 'function' && window.matchMedia('(pointer: fine)').matches,
    width: window.innerWidth,
    lowEnd: isLowEndCapability(),
    failed,
  };
}
