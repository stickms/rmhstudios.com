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
 * The one thing that moves in the hero is a node the reader drags with the mouse (`dragAllowed`, `./zoom`: where motion
 * is on). Pressing a hub or leaf link with the primary mouse button and moving 4 CSS pixels turns the press into a drag
 * (touch and pen are left alone, so a swipe still scrolls and a tap still follows the link; before the 4 pixels a press
 * is a click). The drag pins the node in the entry's own simulation (`./sim`), which springs the rest of the web after
 * it and, once let go, back to the model's layout. While that simulation is awake the loop runs every frame, whatever
 * the 150 ms linger, steps it by the real frame time and draws its live points, and each moved link is shifted by the
 * same offset as its point (an inline `translate`), so the canvas and the links coincide. When the simulation sleeps the
 * inline translates come off, one last frame is drawn at the layout's seats and the loop stops: at rest nothing moves
 * and no frame is requested. The click that ends a drag is swallowed so the link is not followed. A change of layout,
 * the canvas leaving sight, motion being turned off or the canvas being unregistered ends the drag and drops the
 * simulation, its translates, its marks on the map and its listeners.
 *
 * The `'sections'` mode is the canvas in the sticky layer behind Explore's sections (`ExploreSections`): its camera
 * flies from hub to hub as each section arrives (`sectionCamera`), driven by the page's scroll through one passive
 * listener. Scrolling schedules the same loop, which stops 150 ms after the last scroll event, and a frame redraws only
 * when the camera (to a hundredth) or the lit hub changed. It runs only where `zoomAllowed` (`./zoom`: a wide window
 * with motion on, not iOS, not Globe motion Still): there it marks the sections `data-zoom`, which shows the layer,
 * and `data-drawn` once drawn, which hides each section's still drawing so the canvas shows through. Anywhere else, or
 * when that stops being true (the window narrows, motion is turned off), it removes both and the stills come back.
 *
 * Each frame reads the lit hubs from the page (the link under the pointer and the one with focus, as the stylesheet's
 * `:has()` does) and the size the ResizeObserver last reported, so it causes no layout; the sections' frame also reads
 * where each section's top is, which a scroll leaves already laid out. The backing store is clamped to
 * a DPR of 2 and reallocated only when the box changes size; a change of DPR alone (another screen) redraws too.
 */
import { TALL_H, type ExploreIndexModel, type HubId } from '@/lib/explore-index';
import {
  drawWeb,
  projection,
  readPalette,
  sectionCamera,
  wholeCamera,
  type Camera,
  type Layout,
  type Palette,
} from './draw';
import { createSim, pin, reset, step, unpin, type WebSim } from './sim';
import { DRAG_MEDIA, ZOOM_MEDIA, dragAllowed, zoomAllowed } from './zoom';

export type Mode = 'hero' | 'sections';

/** The loop keeps running this long after the last event that could change the drawing. */
const LINGER = 150;
/** A press becomes a drag after the pointer has moved this far, in CSS pixels. */
const DRAG_SLOP = 4;
/** A drag's click is swallowed until it comes, or this long (ms) after the pointer is released. */
const SWALLOW = 100;
/** A link moves by its offset only when the offset has changed by more than this many CSS pixels. */
const MOVE_EPS = 0.05;

/** The map's hub and leaf links, by node index (`./nodes`: every hub, then every hub's leaves), and what is written to them. */
interface MapNodes {
  els: HTMLElement[];
  index: Map<HTMLElement, number>;
  /** Per node, the offset last written to its `translate` in CSS pixels (x, y), and whether any is written. */
  applied: Float64Array;
  written: Uint8Array;
}

/** A press on a node link: until it has moved `DRAG_SLOP` it is only a press (`node` is -1), then a drag. */
interface Drag {
  id: number;
  el: HTMLElement;
  x: number;
  y: number;
  node: number;
  /** The pointer's distance from the node's centre when the drag began, in model units, so the node does not jump. */
  offX: number;
  offY: number;
}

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
  /** The hero's own listeners, removed with it. */
  off: Array<() => void>;
  /** Where the hero's nodes may be dragged (`DRAG_MEDIA`). */
  dragMq?: MediaQueryList;
  /** The hero's simulation, made by its first drag and dropped when the drag cannot go on. Never shared between canvases. */
  sim?: WebSim;
  /** The map's links, found by the first drag: undefined until then, null when they do not match the model. */
  nodes?: MapNodes | null;
  drag: Drag | null;
  /** The capture listener on the window that eats the click ending a drag, and the timer that disarms it. */
  swallow?: { fn: (ev: Event) => void; timer: number };
  /** The time of the last simulation step (0 when it is not running), and a count of steps, for the paint key. */
  last: number;
  steps: number;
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
 * The hubs lit as the stylesheet lights them: the one whose link (on the map or in the index) is under the pointer, the
 * one whose link has keyboard focus, and the one whose node is being dragged.
 */
function litHubs(host: HTMLElement): Set<HubId> {
  const lit = new Set<HubId>();
  for (const a of [
    host.querySelector('[data-hub] a:hover'),
    host.querySelector('[data-hub] a:focus-visible'),
    host.querySelector('.xi-cluster[data-dragging]'),
  ]) {
    const hub = a?.closest<HTMLElement>('[data-hub]')?.dataset.hub as HubId | undefined;
    if (hub) lit.add(hub);
  }
  return lit;
}

const zoomOn = (): boolean => zoomAllowed(!!zoom?.matches, document);

function paint(e: Entry, now: number): void {
  let camera: Camera = wholeCamera(e.layout);
  let lit: Set<HubId>;
  let moving = false;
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
    const sighted = e.seen && e.width >= 1 && e.height >= 1;
    // A drag cannot go on out of sight, across a change of layout or where motion has been turned off.
    if (e.sim && (!sighted || e.layout !== e.sim.layout || !dragOn(e))) dropSim(e);
    if (!sighted) return;
    lit = litHubs(e.host);
    if (e.sim?.awake) moving = advance(e, now);
  }
  const dpr = Math.min(devicePixelRatio || 1, 2);
  const at = `${camera.x.toFixed(2)},${camera.y.toFixed(2)},${camera.scale.toFixed(2)}`;
  // The simulation's points change in place, so a frame while it moves is always a new picture.
  const key = `${e.width}x${e.height}@${dpr}:${e.layout}:${at}:${[...lit].sort().join()}${moving ? `:${e.steps}` : ''}`;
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
  drawWeb(e.g, e.model, camera, lit, e.palette, view, moving ? e.sim?.live : undefined);
  // The canvas is the web now: the stylesheet hides the SVG under it.
  if (!e.map.hasAttribute('data-drawn')) e.map.setAttribute('data-drawn', '');
}

/**
 * Steps the entry's simulation by the real time since its last frame (a sixtieth of a second for the first), then moves
 * each link by the offset its point is drawn at. Returns whether it is still awake. When it has fallen asleep the links
 * go back to the stylesheet's place and the next paint draws the layout's own seats.
 */
function advance(e: Entry, now: number): boolean {
  const sim = e.sim!;
  const dt = e.last ? Math.max(0, (now - e.last) / 1000) : 1 / 60;
  e.last = now;
  e.steps++;
  if (step(sim, dt)) {
    moveLinks(e, sim);
    return true;
  }
  e.last = 0;
  clearLinks(e);
  e.drawn = '';
  return false;
}

/** Shifts every link by the simulation's offset from its seat, in CSS pixels, as the canvas draws it. */
function moveLinks(e: Entry, sim: WebSim): void {
  const nodes = e.nodes;
  if (!nodes) return;
  const { k } = projection({ width: e.width, height: e.height, layout: e.layout }, wholeCamera(e.layout));
  const { live, home } = sim;
  const { els, applied, written } = nodes;
  for (let n = 0; n < els.length; n++) {
    const dx = (live.x[n]! - home.x[n]!) * k;
    const dy = (live.y[n]! - home.y[n]!) * k;
    if (Math.abs(dx - applied[2 * n]!) <= MOVE_EPS && Math.abs(dy - applied[2 * n + 1]!) <= MOVE_EPS) continue;
    applied[2 * n] = dx;
    applied[2 * n + 1] = dy;
    written[n] = 1;
    els[n]!.style.translate = `calc(-50% + ${dx}px) calc(-50% + ${dy}px)`;
  }
}

/** Takes every inline translate off, so the stylesheet's own `translate` places the links again. */
function clearLinks(e: Entry): void {
  const nodes = e.nodes;
  if (!nodes) return;
  for (let n = 0; n < nodes.els.length; n++) {
    if (!nodes.written[n]) continue;
    nodes.els[n]!.style.removeProperty('translate');
    nodes.written[n] = 0;
    nodes.applied[2 * n] = nodes.applied[2 * n + 1] = 0;
  }
}

const dragOn = (e: Entry): boolean => dragAllowed(!!e.dragMq?.matches, document);

/**
 * The map's hub and leaf links by node index, in document order (one `.xi-cluster` per hub in `model.hubs` order, its
 * `.xi-hub`, then its `.xi-leaf` links in `hub.leaves` order). Null when they do not match the model, and the map then
 * cannot be dragged.
 */
function findNodes(e: Entry): MapNodes | null {
  const clusters = e.map.querySelectorAll<HTMLElement>('.xi-cluster');
  const { hubs } = e.model;
  if (clusters.length !== hubs.length) return null;
  const hubEls: HTMLElement[] = [];
  const leafEls: HTMLElement[] = [];
  for (let i = 0; i < hubs.length; i++) {
    const cluster = clusters[i]!;
    const hubEl = cluster.querySelector<HTMLElement>('.xi-hub');
    const leaves = cluster.querySelectorAll<HTMLElement>('.xi-leaf');
    if (!hubEl || cluster.dataset.hub !== hubs[i]!.id || leaves.length !== hubs[i]!.leaves.length) return null;
    hubEls.push(hubEl);
    leafEls.push(...leaves);
  }
  const els = [...hubEls, ...leafEls];
  return {
    els,
    index: new Map(els.map((el, n) => [el, n])),
    applied: new Float64Array(els.length * 2),
    written: new Uint8Array(els.length),
  };
}

/** A pointer's place in model units, from the canvas's box as it is now (the page or the modal may have scrolled). */
function toModel(e: Entry, ev: PointerEvent): [number, number] {
  const r = e.canvas.getBoundingClientRect();
  const { k, ox, oy } = projection({ width: e.width, height: e.height, layout: e.layout }, wholeCamera(e.layout));
  return [(ev.clientX - r.left - ox) / k, (ev.clientY - r.top - oy) / k];
}

/** Arms the capture listener on the window that eats the click ending a drag, before any handler under it sees it. */
function arm(e: Entry): void {
  disarm(e);
  const fn = (ev: Event) => {
    ev.preventDefault();
    ev.stopPropagation();
    disarm(e);
  };
  addEventListener('click', fn, true);
  e.swallow = { fn, timer: 0 };
}

function disarm(e: Entry): void {
  const s = e.swallow;
  if (!s) return;
  removeEventListener('click', s.fn, true);
  clearTimeout(s.timer);
  e.swallow = undefined;
}

/** A primary mouse press on a node link of the map: a drag, once it has moved. */
function onDown(e: Entry, ev: PointerEvent): void {
  disarm(e);
  // A press that ended off the map never reported its release: a pending press is replaced, a started drag has capture.
  if (e.drag && e.drag.node < 0) e.drag = null;
  if (e.drag || !dragOn(e)) return;
  if (ev.pointerType !== 'mouse' || ev.button !== 0 || !ev.isPrimary) return;
  if (ev.ctrlKey || ev.metaKey || ev.shiftKey || ev.altKey) return;
  const el = ev.target instanceof Element ? ev.target.closest<HTMLElement>('.xi-node') : null;
  if (!el || !e.map.contains(el)) return;
  e.drag = { id: ev.pointerId, el, x: ev.clientX, y: ev.clientY, node: -1, offX: 0, offY: 0 };
}

function onMove(e: Entry, ev: PointerEvent): void {
  const d = e.drag;
  if (!d || ev.pointerId !== d.id) return;
  if (!(ev.buttons & 1)) {
    endDrag(e);
    return;
  }
  if (d.node < 0) {
    if (Math.hypot(ev.clientX - d.x, ev.clientY - d.y) < DRAG_SLOP) return;
    if (!beginDrag(e, d, ev)) {
      e.drag = null;
      return;
    }
  }
  const [mx, my] = toModel(e, ev);
  pin(e.sim!, d.node, mx + d.offX, my + d.offY);
  schedule();
}

/** The press has moved far enough: pin its node in the entry's simulation (made now if it has none). */
function beginDrag(e: Entry, d: Drag, ev: PointerEvent): boolean {
  if (!e.seen || e.width < 1 || e.height < 1) return false;
  if (e.sim && e.sim.layout !== e.layout) dropSim(e);
  if (e.nodes === undefined) e.nodes = findNodes(e);
  const node = e.nodes?.index.get(d.el);
  if (node === undefined) {
    e.nodes = undefined;
    return false;
  }
  const sim = (e.sim ??= createSim(e.model, e.layout));
  const [mx, my] = toModel(e, ev);
  d.node = node;
  d.offX = sim.live.x[node]! - mx;
  d.offY = sim.live.y[node]! - my;
  try {
    d.el.setPointerCapture(d.id);
  } catch {
    // A pointer that has already gone: the drag ends with its own events.
  }
  e.map.setAttribute('data-dragging', '');
  d.el.closest('.xi-cluster')?.setAttribute('data-dragging', '');
  arm(e);
  return true;
}

/** Lets go of the node, which keeps its speed, and ends the drag's marks and capture. The simulation settles by itself. */
function endDrag(e: Entry): void {
  const d = e.drag;
  if (!d) return;
  e.drag = null;
  if (d.node < 0) return;
  if (e.sim) unpin(e.sim);
  try {
    if (d.el.hasPointerCapture(d.id)) d.el.releasePointerCapture(d.id);
  } catch {
    // Already released.
  }
  e.map.removeAttribute('data-dragging');
  d.el.closest('.xi-cluster')?.removeAttribute('data-dragging');
  // The click that follows the release comes straight after it; if none does, the swallow is dropped.
  if (e.swallow) e.swallow.timer = window.setTimeout(() => disarm(e), SWALLOW);
  schedule();
}

/** Ends any drag and puts the web back: the simulation reset and dropped, the links and the click swallow let go. */
function dropSim(e: Entry): void {
  endDrag(e);
  disarm(e);
  if (e.sim) reset(e.sim);
  e.sim = undefined;
  clearLinks(e);
  e.last = 0;
  e.drawn = '';
}

function tick(now: number): void {
  frame = 0;
  let moving = false;
  for (const e of entries.values()) {
    paint(e, now);
    if (e.sim?.awake) moving = true;
  }
  if (moving || now < until) frame = requestAnimationFrame(tick);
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

/** The hero's drag: pointer listeners on the map, the native link drag held off, and the query that allows it. */
function listenDrag(e: Entry): void {
  const { map } = e;
  const on = <T extends Event>(type: string, fn: (ev: T) => void) => {
    map.addEventListener(type, fn as EventListener);
    e.off.push(() => map.removeEventListener(type, fn as EventListener));
  };
  const mine = (ev: PointerEvent) => !!e.drag && ev.pointerId === e.drag.id;
  on<PointerEvent>('pointerdown', (ev) => onDown(e, ev));
  on<PointerEvent>('pointermove', (ev) => onMove(e, ev));
  on<PointerEvent>('pointerup', (ev) => {
    if (mine(ev)) endDrag(e);
  });
  on<PointerEvent>('pointercancel', (ev) => {
    if (mine(ev)) endDrag(e);
  });
  on<PointerEvent>('lostpointercapture', (ev) => {
    if (mine(ev)) endDrag(e);
  });
  // The browser would drag the link itself, as a link or an image to drop somewhere.
  on<DragEvent>('dragstart', (ev) => {
    if (dragOn(e) && ev.target instanceof Element && ev.target.closest('.xi-node')) ev.preventDefault();
  });
  const mq = matchMedia(DRAG_MEDIA);
  e.dragMq = mq;
  mq.addEventListener('change', schedule);
  e.off.push(() => {
    mq.removeEventListener('change', schedule);
    e.dragMq = undefined;
  });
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
    off: [],
    drag: null,
    last: 0,
    steps: 0,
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
      for (const off of e.off) off();
      e.off = [];
      dropSim(e);
      e.nodes = undefined;
    },
  };
  if (mode === 'hero') listenDrag(e);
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
