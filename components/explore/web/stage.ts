/**
 * Explore's web stage: sizes each web canvas, keeps its lit hubs in step with the page, and draws it (`./draw`). It
 * loads from `webCanvas` (`./ref`), off the critical path; until it has drawn, and always without script, the map's SVG
 * is the web.
 *
 * Nothing moves at rest (Steel R5; the spec's anti-goal "anything that animates at rest"). The loop runs only after
 * something that can change the drawing: the canvas first coming into sight, a resize, the pointer moving over the
 * panel (a passive listener on the panel only), the pointer entering or leaving a link or the index, and focus moving.
 * It stops 150 ms after the last of these, and a frame redraws only when its size, DPR, layout or lit hubs changed, so
 * pointing around inside one cluster draws once. The `'hero'` mode shows the whole web and has no camera to move. With
 * OS reduced motion or Globe motion Still the hero's drawing is the same still picture: a lit change redraws it, nothing
 * animates.
 *
 * The `'sections'` mode is the canvas in the sticky layer behind Explore's sections (`ExploreSections`): its camera
 * flies from hub to hub as each section arrives (`sectionCamera`), driven by the page's scroll through one passive
 * listener. Scrolling schedules the same loop, which stops 150 ms after the last scroll event, and a frame redraws only
 * when the camera (to a hundredth) or the lit hub changed. It runs only on a wide window with motion on and not on iOS
 * (`ZOOM_MEDIA`, `html.ios-webkit`, Globe motion Still): there it marks the sections `data-zoom`, which shows the layer,
 * and `data-drawn` once drawn, which hides each section's still drawing so the canvas shows through. Anywhere else, or
 * when that stops being true (the window narrows, motion is turned off), it removes both and the stills come back.
 *
 * Each frame reads the lit hubs from the page (the link under the pointer and the one with focus, as the stylesheet's
 * `:has()` does) and the size the ResizeObserver last reported, so it causes no layout; the sections' frame also reads
 * where each section's top is, which a scroll leaves already laid out. The backing store is clamped to
 * a DPR of 2 and reallocated only when the box changes size; a change of DPR alone (another screen) redraws too.
 */
import { TALL_H, type ExploreIndexModel, type HubId } from '@/lib/explore-index';
import { motionStill } from '@/lib/appearance/prefs';
import { drawWeb, readPalette, sectionCamera, wholeCamera, type Camera, type Layout, type Palette } from './draw';
import { ZOOM_MEDIA } from './ref';

export type Mode = 'hero' | 'sections';

/** The loop keeps running this long after the last event that could change the drawing. */
const LINGER = 150;

interface Entry {
  canvas: HTMLCanvasElement;
  g: CanvasRenderingContext2D;
  model: ExploreIndexModel;
  mode: Mode;
  palette: Palette;
  /** The panel (`.xi-map`), which carries `data-drawn` and the layout's `--h`; for the sections, their root (`.xs`). */
  map: HTMLElement;
  /** The sections, in `model.hubs` order (the `'sections'` mode). */
  sections: HTMLElement[];
  /** Where the sections' layer sticks (its `top`, in CSS pixels): the line their arrival is measured from. */
  stick: number;
  /** Where a pointer or focus can light a cluster: the hero, with its index. */
  host: HTMLElement;
  width: number;
  height: number;
  layout: Layout;
  seen: boolean;
  /** What the canvas last drew: its size, DPR, layout and lit hubs. */
  drawn: string;
  unlisten: () => void;
}

const entries = new Map<HTMLCanvasElement, Entry>();
let frame = 0;
let until = 0;
let io: IntersectionObserver | undefined;
let ro: ResizeObserver | undefined;
/** Where the sections may zoom (`ZOOM_MEDIA`), watched while a sections canvas is registered. */
let zoom: MediaQueryList | undefined;
/** Matches the screen's DPR; its change (the window moved to another screen, a zoom) redraws, and it re-arms. */
let dppx: MediaQueryList | undefined;

function onDpr(): void {
  watchDpr();
  schedule();
}

function watchDpr(): void {
  dppx?.removeEventListener('change', onDpr);
  dppx = matchMedia(`(resolution: ${devicePixelRatio || 1}dppx)`);
  dppx.addEventListener('change', onDpr);
}

/**
 * The hubs lit as the stylesheet lights them: the one whose link (on the map or in the index) is under the pointer, and
 * the one whose link has keyboard focus.
 */
function litHubs(host: HTMLElement): Set<HubId> {
  const lit = new Set<HubId>();
  for (const a of [host.querySelector('[data-hub] a:hover'), host.querySelector('[data-hub] a:focus-visible')]) {
    const hub = a?.closest<HTMLElement>('[data-hub]')?.dataset.hub as HubId | undefined;
    if (hub) lit.add(hub);
  }
  return lit;
}

const zoomOn = (): boolean =>
  !!zoom?.matches && !document.documentElement.classList.contains('ios-webkit') && !motionStill();

function paint(e: Entry): void {
  let camera: Camera = wholeCamera(e.layout);
  let lit: Set<HubId>;
  if (e.mode === 'sections') {
    // Show the layer first (it is not laid out until marked), so the observers can size it and see it.
    if (!zoomOn()) {
      e.map.removeAttribute('data-zoom');
      e.map.removeAttribute('data-drawn');
      e.drawn = '';
      return;
    }
    if (!e.map.hasAttribute('data-zoom')) e.map.setAttribute('data-zoom', '');
    if (!e.seen || e.width < 1 || e.height < 1) return;
    // Measured from where the layer sticks, not from where it is: until the first section reaches that line the layer
    // scrolls in with it (it is that section's window), and the camera is still arriving.
    const view = sectionCamera(
      e.model,
      e.sections.map((s) => s.getBoundingClientRect().top - e.stick),
      e.height,
    );
    camera = view.camera;
    lit = new Set(view.lit ? [view.lit] : []);
  } else {
    if (!e.seen || e.width < 1 || e.height < 1) return;
    lit = litHubs(e.host);
  }
  const dpr = Math.min(devicePixelRatio || 1, 2);
  const at = `${camera.x.toFixed(2)},${camera.y.toFixed(2)},${camera.scale.toFixed(2)}`;
  const key = `${e.width}x${e.height}@${dpr}:${e.layout}:${at}:${[...lit].sort().join()}`;
  if (key === e.drawn) return;
  e.drawn = key;
  const w = Math.round(e.width * dpr);
  const h = Math.round(e.height * dpr);
  if (e.canvas.width !== w || e.canvas.height !== h) {
    e.canvas.width = w;
    e.canvas.height = h;
  }
  e.g.setTransform(w / e.width, 0, 0, h / e.height, 0, 0);
  const view = { width: e.width, height: e.height, layout: e.layout, boxes: e.mode === 'sections' };
  drawWeb(e.g, e.model, camera, lit, e.palette, view);
  // The canvas is the web now: the stylesheet hides the SVG under it.
  if (!e.map.hasAttribute('data-drawn')) e.map.setAttribute('data-drawn', '');
}

function tick(now: number): void {
  frame = 0;
  for (const e of entries.values()) paint(e);
  if (now < until) frame = requestAnimationFrame(tick);
}

function schedule(): void {
  until = performance.now() + LINGER;
  if (!frame) frame = requestAnimationFrame(tick);
}

function start(): void {
  io = new IntersectionObserver((records) => {
    for (const rec of records) {
      const e = entries.get(rec.target as HTMLCanvasElement);
      if (e) e.seen = rec.isIntersecting;
    }
    schedule();
  });
  ro = new ResizeObserver((records) => {
    for (const rec of records) {
      const e = entries.get(rec.target as HTMLCanvasElement);
      if (!e) continue;
      e.width = rec.contentRect.width;
      e.height = rec.contentRect.height;
      // The layout the stylesheet chose for the links and the SVG (`--h` on the map: 1000 wide, 1500 tall). The sections
      // zoom only on a wide window, so theirs is always the wide one.
      e.layout =
        e.mode === 'hero' && Number(getComputedStyle(e.map).getPropertyValue('--h')) === TALL_H ? 'tall' : 'wide';
      if (e.mode === 'sections' && e.canvas.parentElement)
        e.stick = parseFloat(getComputedStyle(e.canvas.parentElement).top) || 0;
    }
    schedule();
  });
  watchDpr();
}

function stop(): void {
  io?.disconnect();
  ro?.disconnect();
  io = ro = undefined;
  dppx?.removeEventListener('change', onDpr);
  dppx = undefined;
  if (frame) cancelAnimationFrame(frame);
  frame = 0;
}

/** The sections' canvases registered: the scroll listener and the zoom query are held while there is one. */
let sectionCanvases = 0;

function listenSections(on: boolean): void {
  if (on) {
    zoom = matchMedia(ZOOM_MEDIA);
    zoom.addEventListener('change', schedule);
    addEventListener('scroll', schedule, { passive: true });
  } else {
    zoom?.removeEventListener('change', schedule);
    zoom = undefined;
    removeEventListener('scroll', schedule);
  }
}

export function register(canvas: HTMLCanvasElement, model: ExploreIndexModel, mode: Mode): () => void {
  const map = canvas.closest<HTMLElement>(mode === 'hero' ? '.xi-map' : '.xs');
  const g = canvas.getContext('2d');
  const palette = g && readPalette(canvas, g);
  if (!map || !g || !palette || entries.has(canvas)) return () => {};
  if (entries.size === 0) start();
  const host = mode === 'hero' ? (map.closest<HTMLElement>('.xi') ?? map) : map;
  const opts = { passive: true } as const;
  if (mode === 'hero') {
    host.addEventListener('pointerover', schedule, opts);
    host.addEventListener('pointerout', schedule, opts);
    host.addEventListener('focusin', schedule, opts);
    host.addEventListener('focusout', schedule, opts);
    map.addEventListener('pointermove', schedule, opts);
  } else if (sectionCanvases++ === 0) listenSections(true);
  const e: Entry = {
    canvas,
    g,
    model,
    mode,
    palette,
    map,
    sections: mode === 'sections' ? [...map.querySelectorAll<HTMLElement>('[data-xs-section]')] : [],
    stick: 0,
    host,
    width: 0,
    height: 0,
    layout: 'wide',
    seen: false,
    drawn: '',
    unlisten: () => {
      if (mode === 'sections') {
        if (--sectionCanvases === 0) listenSections(false);
        map.removeAttribute('data-zoom');
        return;
      }
      host.removeEventListener('pointerover', schedule);
      host.removeEventListener('pointerout', schedule);
      host.removeEventListener('focusin', schedule);
      host.removeEventListener('focusout', schedule);
      map.removeEventListener('pointermove', schedule);
    },
  };
  entries.set(canvas, e);
  io?.observe(canvas);
  ro?.observe(canvas);
  return () => {
    io?.unobserve(canvas);
    ro?.unobserve(canvas);
    e.unlisten();
    entries.delete(canvas);
    map.removeAttribute('data-drawn');
    if (entries.size === 0) stop();
  };
}
