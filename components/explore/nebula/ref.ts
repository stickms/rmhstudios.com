/**
 * The nebula's canvas (`ExploreNebula`): `nebulaCanvas(model)` is the ref callback for its `<canvas>`, and
 * `collapseNebula()` plays the black hole on the stage that is up, for the page to await before it leaves. The engine
 * (`./engine`) loads on the first canvas that mounts, off the critical path; until it has drawn, and always without
 * script, the stage is its CSS gradient with the links at their seats.
 */
import type { ExploreIndexModel } from '@/lib/explore-index';
import { orFallback } from '@/lib/errors/settle';
import { motionStill } from '@/lib/appearance/prefs';
import { isLowEndCapability } from '@/lib/low-end';
import { tempoScale } from '@/lib/tempo';
import { whenArrived } from '@/lib/route/arrival';
import type { Nebula } from './engine';

type CanvasRef = (canvas: HTMLCanvasElement | null) => (() => void) | undefined;
type Engine = typeof import('./engine');

let engine: Promise<Engine | undefined> | undefined;
/** The stage on screen now, if its engine has loaded. */
let live: Nebula | null = null;

/** Loaded once. A failed load (a stale chunk after a deploy) is reported and not kept, so the next mount tries again. */
function loadEngine(): Promise<Engine | undefined> {
  engine ??= orFallback(import('./engine'), undefined, { source: 'explore-nebula' }).then((m) => {
    if (!m) engine = undefined;
    return m;
  });
  return engine;
}

let reduce: MediaQueryList | undefined;

/** No opening, closing, orbit or parallax: Globe motion Still, OS reduced motion, or a device that should keep it small.
 *  Asked a few times a frame, so the media query is made once (a live list: it follows the OS setting). */
function still(): boolean {
  reduce ??= window.matchMedia('(prefers-reduced-motion: reduce)');
  return motionStill() || reduce.matches || isLowEndCapability();
}

const refs = new WeakMap<ExploreIndexModel, CanvasRef>();

export function nebulaCanvas(model: ExploreIndexModel): CanvasRef {
  let ref = refs.get(model);
  if (ref) return ref;
  ref = (canvas) => {
    if (!canvas) return undefined;
    const host = canvas.closest<HTMLElement>('[data-xn]');
    if (!host) return undefined;
    let neb: Nebula | null = null;
    let gone = false;
    void loadEngine().then((m) => {
      if (!m || gone) return;
      neb = new m.Nebula(canvas, host, model, { still, tempo: tempoScale });
      live = neb;
      // The opening waits for the navigation that brought the page to settle (the route declares `ownEntrance`).
      neb.open(whenArrived());
    });
    return () => {
      gone = true;
      if (live === neb) live = null;
      neb?.destroy();
    };
  };
  refs.set(model, ref);
  return ref;
}

/** Play the black hole on the stage that is up, resolving when it has closed (at once when there is none). */
export function collapseNebula(): Promise<void> {
  return live ? live.collapse() : Promise.resolve();
}
