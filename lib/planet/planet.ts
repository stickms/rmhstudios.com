/**
 * THE PLANET: how the site is navigated (docs/design/navigation.md). One liquid ball of glass, with a sphere of four
 * dimensions turning in it, holds every place as a drop.
 *
 *  - On a desktop its limb rises along the window's start edge, and the sidebar's links ride it (the stylesheet lays them
 *    on the same circle with `shape-outside`, so they stand there before this runs and without it). The surface swells
 *    toward the pointer. The place on screen is the ember: press another and it runs along the limb to it.
 *  - On a phone the moon alone floats above the bottom edge. It rolls with the page.
 *  - Its moon is a button. Pressed, the planet rolls out to the middle of the window with every place in orbit round it
 *    and the name of the one you point at written across it. A press on the planet goes there.
 *
 * It works on the server's plain links (`.site-sidebar`, `.globe-nav`), which React and Rust draw alike, and owns the
 * attributes it writes: `data-open` and `data-live` on `.globe-nav`, `inert` and `aria-expanded` on its parts,
 * `data-planet-out`, `data-planet-wide` and `data-planet-wet` on the shell's frame, and `data-yield` on the sidebar's rows.
 *
 * COST: nothing while nothing moves: the loop stops itself once every spring is at rest, and while the page is hidden. Only
 * the open planet goes on turning, where the machine keeps up.
 * In motion it is one draw of a strip about 300px wide (the whole window while open) and a transform a drop. Under
 * the Still setting it draws single frames, each at rest.
 */
import { motionStill } from '@/lib/core/motion-still';
import { readJson, removeKey, writeJson } from '@/lib/core/persist';
import { VelocityTracker, classifyDockGesture, pullOpens, swipeStep, type DockGestureKind } from './gesture';
import { globeKeyAction } from './keys';
import { Painter, type Arm, type Ink } from './painter';
import { ARMS, STEPS, THREADS, dye } from './shader';
import { QUICK_MS } from '@/lib/prepaint/planet';
import { fitSidebar, markEdges } from './stem';
import {
  Beat,
  CLOSING,
  STEP,
  Skin,
  aim,
  carry,
  drop,
  ease,
  pack,
  rollSpeed,
  settle,
  spring,
  swing,
  unpack,
  whirl,
  winding,
  within,
  type Drop,
} from './water';

interface Place {
  id: string;
  row: HTMLElement | null;
  pin: HTMLElement | null;
  /** The row's name and its count: they go out and come home on its drop. */
  words: HTMLElement[];
  icon: SVGElement | null;
  drop: Drop;
  /** Where its row stands when nothing touches it: the middle of its icon, in the window. */
  x: number;
  y: number;
  r: number;
  /** Whether it stands there at all: a phone has no rows, a short window yields some. */
  docked: boolean;
  /** How strongly it is pointed at, 0 to 1. */
  heat: number;
  /** How wide its name is in orbit, px, once the planet has been out. */
  wide: number;
  /** The middle of the thread that holds it to the open planet: it hangs on a spring, so the thread bends as it moves. */
  bend: Drop;
  /** Its drop and its name in orbit, and how far the name is up, 0 to 1. */
  dot: HTMLElement | null;
  word: HTMLElement | null;
  shown: number;
}

/** How light the ember may be while white marks stand on it: 3:1 and a little over (WCAG's relative luminance). */
const EMBER_MOST = 0.27;
const light = (ink: Ink) => ink.reduce((sum, n, i) => sum + n ** 2.2 * [0.2126, 0.7152, 0.0722][i]!, 0);
const WHITE: Ink = [1, 1, 1];
const css = (ink: Ink) => `rgb(${ink.map((n) => Math.round(n * 255)).join(' ')})`;
const blend = (a: Ink, b: Ink, t: number) => a.map((n, i) => n + (b[i]! - n) * t) as unknown as Ink;
const ROW = 14.5;
const ROW_HERE = 21;
/** How many steps the page's edges take into the night. */
const NIGHT_STEPS = 12;
/** What stands on the sidebar and on no drop of its own. */
const LOOSE = '.site-sidebar__brand, .site-sidebar__group, .site-sidebar__local';
const KEPT = 'rmh-planet';
/** How long after a press the next page may still pick the motion up, ms. */
const KEPT_MS = 5000;
/** The most canvas pixels drawn a frame while it moves: the open planet is as large as the window. */
const PIXELS = 2.4e6;
interface Kept {
  at: number;
  /** The window it was in: another size has other places. */
  size: string;
  /** Where the ember was, in the canvas's own box: `x y r`, for the first paint (lib/prepaint/planet.ts). */
  ember: string;
  out: boolean;
  /** Every body of water by name, and the places' drops by id (`pack` in water.ts). */
  bodies: Record<string, number[]>;
  skin: number[];
  turn: number;
  time: number;
  turning: number;
  roll?: number;
  /** The sphere in the glass, and the light in it. */
  hyper?: number;
  stir?: number;
  lit?: number;
  glow?: number;
  spin: number;
  /** How far its night and its names are up, and how long it has been going home, s: the next page goes on with them. */
  dusk?: number;
  said?: number;
  closing?: number;
  way?: 1 | -1;
  cost: number | undefined;
  /** The display's own rate, s a frame: a page that starts with the open planet cannot find it out. */
  best?: number;
}

const canvasInk = (() => {
  let context: CanvasRenderingContext2D | null | undefined;
  return (color: string): Ink => {
    if (context === undefined) {
      const canvas = document.createElement('canvas');
      canvas.width = canvas.height = 1;
      context = canvas.getContext('2d', { willReadFrequently: true });
    }
    if (!context) return [0, 0, 0];
    context.fillStyle = color;
    context.fillRect(0, 0, 1, 1);
    const [r = 0, g = 0, b = 0] = context.getImageData(0, 0, 1, 1).data;
    return [r / 255, g / 255, b / 255];
  };
})();

/** What goes from one page to the next that takes its place in the same document: the canvas and all that draws on it. */
export interface Hand {
  canvas: HTMLCanvasElement;
  painter: Painter;
  beat: Beat;
  level: number;
  cost: number | undefined;
}

/**
 * Starts the planet over the shell's markup. Returns what stops it; asked to hand over, that gives what the next page's
 * planet starts with, whose first frame is then the one this page would have drawn next.
 */
export function mountPlanet(root: HTMLElement, hand?: Hand): (over?: boolean) => Hand | undefined {
  const stop = new AbortController();
  const on = <T extends Event>(target: EventTarget, type: string, run: (event: T) => void, options = {}) =>
    target.addEventListener(type, run as EventListener, { signal: stop.signal, ...options });
  const part = <T extends HTMLElement = HTMLElement>(name: string) => root.querySelector<T>(`.globe-nav__${name}`);

  const frame = root.closest<HTMLElement>('.site-shell__frame');
  const stem = frame?.querySelector<HTMLElement>('.site-sidebar__inner') ?? null;
  const moonBox = part('dock');
  const button = part<HTMLButtonElement>('globe');
  const body = part('planet');
  const pins = part('pins');
  const word = part('word');
  if (!frame || !moonBox || !button || !body || !pins || !word) return () => undefined;

  const canvas = hand?.canvas ?? document.createElement('canvas');
  canvas.className = 'globe-nav__water';
  canvas.setAttribute('aria-hidden', 'true');
  body.after(canvas);
  let began = 0;
  /** Null until the graphics card has its program, and for good where there is none: the stylesheet's planet stays. */
  let painter: Painter | null = hand?.painter ?? null;
  /** Until then the water stands as the last page left it, so nothing is missed. A press does not wait. */
  let waiting = !hand;
  /** How long the planet took from nothing to its first frame on the canvas, ms: the next page's cue (`keep`). */
  let cost = hand?.cost;
  root.setAttribute('data-live', '');
  if (painter) {
    frame.setAttribute('data-planet-wet', '');
    body.removeAttribute('style');
  }

  const wide = window.matchMedia('(min-width: 1024px)');
  const planet = drop();
  const moon = drop();
  const ember = drop();
  const tail = drop();
  const skin = new Skin();
  const track = new VelocityTracker();
  let places: Place[] = [];
  let loose: HTMLElement[] = [];
  let width = 0;
  let height = 0;
  let side: 1 | -1 = 1;
  let ink: Ink = [0.05, 0.05, 0.06];
  let signal: Ink = [1, 0.42, 0.17];
  /** The theme's four glasses, and the colour each thread has of them. */
  let dyes: Ink[] = [];
  let hues: Ink[] = [];
  let ground: Ink = [0.94, 0.93, 0.92];
  let night = 0;
  /** The open planet's own night, whatever the page's colours are, or a browser's add-on has made of them. */
  let dark: Ink = [0.06, 0.05, 0.07];
  let dusk = 0;
  /** The sidebar's own inks: a place's name, and the one on screen. */
  let inks: [Ink, Ink] = [ink, ink];
  /** The place on screen, and the one just pressed, until its page is here. */
  let here: Place | undefined;
  let headed: { place: Place; until: number } | null = null;
  /** The place the open planet names. */
  let named: Place | undefined;
  let open = false;
  /** Whether the pins, not the sidebar's rows, are the ones on show: from the press until the planet is home again. */
  let out = false;
  let pointer: { x: number; y: number } | null = null;
  let press: { id: number; x: number; y: number; kind: DockGestureKind; pull: number } | null = null;
  let spin = 0;
  let spinning = 0;
  /** How long the planet has been on its way home, s: the ring turns on and runs down as it winds in (`whirl`). */
  let closing = CLOSING;
  /** Which way it turns meanwhile, and how much of the ring is left, 1 to 0. */
  let way: 1 | -1 = 1;
  let ring = 0;
  /** How far the names in orbit are up. They go before the ring turns. */
  let said = 0;
  let turn = 0;
  let turning = 0;
  /** How far a phone's moon has rolled with the page, how fast it is rolling, and where the page was. */
  let roll = 0;
  let rolling = 0;
  let scrolled: number | undefined;
  /** How far the sphere in the glass has turned in four dimensions, and what a press or a place reached adds to that. */
  let hyper = 0;
  let stir = 0;
  /** The thread that is lit, and how brightly: it goes out before another takes the light. */
  let lit = 0;
  let glow = 0;
  /** Where the moon's box was the last time the water was moved. */
  let rode: { left: number; top: number } | undefined;
  let time = 0;
  let flow = 0;
  /** Whether the canvas is the window: from the press until everything is at rest again. */
  let widened = false;
  /** How sharp the moving frames are, 1 for as sharp as at rest. */
  let level = hand?.level ?? 1;
  let late = 0;
  let onTime = 0;
  /** How many frames in time it takes to try a sharper picture again. */
  let patience = 90;
  let drawnAt = 0;
  let next = 0;
  let last: number | null = null;
  const beat = hand?.beat ?? new Beat();
  let quiet = 0;
  let first = true;
  let still = motionStill();

  // ── What stands where ─────────────────────────────────────────────────────────────────────────────────────────

  function collect(): void {
    const known = new Map(places.map((place) => [place.id, place]));
    const found = new Map<string, Place>();
    const of = (id: string): Place => {
      let place = found.get(id);
      if (!place) {
        const was = known.get(id);
        place = {
          id,
          x: 0,
          y: 0,
          r: 0,
          docked: false,
          heat: 0,
          wide: was?.wide ?? 0,
          drop: was?.drop ?? drop(),
          bend: was?.bend ?? drop(),
          row: null,
          pin: null,
          words: [],
          icon: null,
          dot: null,
          word: null,
          shown: was?.shown ?? 1,
        };
        found.set(id, place);
      }
      return place;
    };
    for (const li of stem?.querySelectorAll<HTMLElement>('li[data-place]') ?? []) {
      const place = of(li.dataset.place!);
      place.row = li.querySelector<HTMLElement>('.site-sidebar__link');
      place.icon = li.querySelector<SVGElement>('.site-sidebar__link > svg');
      place.words = [...li.querySelectorAll<HTMLElement>('.site-sidebar__label, .site-sidebar__count')];
    }
    loose = [...(stem?.querySelectorAll<HTMLElement>(LOOSE) ?? [])];
    for (const a of pins!.querySelectorAll<HTMLElement>('.globe-nav__pin')) {
      const place = of(a.dataset.place!);
      place.pin = a;
      place.dot = a.querySelector<HTMLElement>('.globe-nav__pin-dot');
      place.word = a.querySelector<HTMLElement>('.globe-nav__pin-name');
      // Without its two parts it cannot be drawn in orbit.
      if (!place.dot || !place.word) place.pin = null;
    }
    places = [...found.values()];
    locate();
  }

  function locate(): void {
    const was = here;
    here = places.find((p) => [p.row, p.pin].some((a) => a?.getAttribute('aria-current') === 'page'));
    if (named) named = places.find((p) => p.id === named!.id);
    if (here !== was) headed = null;
  }

  /** The middle of a drop: a row's icon. Without the shift this file gives it. */
  function middle(link: HTMLElement): { x: number; y: number } {
    const box = (link.querySelector('svg') ?? link).getBoundingClientRect();
    const [dx = 0, dy = 0] = (link.style.translate || '0 0').split(' ').map(Number.parseFloat);
    return { x: box.left + box.width / 2 - dx, y: box.top + box.height / 2 - dy };
  }

  function measure(): void {
    const desk = wide.matches;
    const was = size();
    // Where the body scrolls, a scrollbar is the body's: the page is as wide as that leaves.
    width = Math.min(document.documentElement.clientWidth, document.body.clientWidth);
    height = window.innerHeight;
    side = document.documentElement.dir === 'rtl' ? -1 : 1;
    if (size() !== was) home = undefined;
    if (desk && stem) fitSidebar(stem);
    for (const place of places) {
      place.wide = place.word?.offsetWidth ?? 0;
      const link = place.row;
      place.docked = desk && link !== null && link.offsetParent !== null && !link.closest('[data-yield]');
      if (!link || !place.docked) continue;
      Object.assign(place, middle(link));
      place.r = place === here ? ROW_HERE : ROW;
    }
    first ||= still;
    wake();
  }

  function read(): void {
    const style = getComputedStyle(root);
    signal = canvasInk(style.getPropertyValue('--site-accent'));
    if (stem) {
      const own = getComputedStyle(stem);
      inks = [canvasInk(own.getPropertyValue('--site-text-muted')), canvasInk(own.getPropertyValue('--site-text'))];
    }
    // Its text and four borders of no width, so the browser has worked the colours out when they are read (globe-nav.css).
    const glass = getComputedStyle(canvas);
    ink = canvasInk(glass.color);
    dyes = [glass.borderTopColor, glass.borderRightColor, glass.borderBottomColor, glass.borderLeftColor].map(
      canvasInk,
    );
    hues = THREADS.map((at) => dye(at, dyes));
    // While the planet is out the page has the planet's own night under it, on iOS.
    still = motionStill();
    if (out) return wake();
    // The colour the page really has: many have a ground of their own. The glass lets it through.
    const page = getComputedStyle(html.dataset.set ? html : document.body);
    ground = canvasInk(html.dataset.set ? page.backgroundColor : page.getPropertyValue('--site-bg'));
    night = ground[0] + ground[1] + ground[2] < 1.5 ? 1 : 0;
    const most = Math.max(...ground, 0.02);
    dark = ground.map((n) => 0.012 + 0.1 * (n / most) ** 2.6) as unknown as Ink;
    wake();
  }

  // ── Where everything is heading ───────────────────────────────────────────────────────────────────────────────

  /** Where the page's own boxes are. Read before a frame writes anything, so no frame lays the page out twice. */
  let home: DOMRect | undefined;
  let rest: DOMRect;
  let at = look();
  function look() {
    // While the planet is out the moon's button lies over it, but the water goes home to where the moon rises from, which
    // is where it was last seen: to ask the page again restyles the whole frame twice, and only another window needs it.
    // So does the planet: without the canvas its box is the ball on the screen, and would run ahead of itself.
    if (!home || !out) {
      if (out) frame!.removeAttribute('data-planet-out');
      home = moonBox!.getBoundingClientRect();
      if (!painter) body!.style.transform = '';
      rest = body!.getBoundingClientRect();
      if (out) frame!.setAttribute('data-planet-out', '');
    }
    return { box: rest, home, canvas: canvas.getBoundingClientRect() };
  }

  /** A place's radius in orbit, before anything points at it. */
  const orbR = () => (wide.matches ? 27 : 23);

  /** The planet's radius while it is out. A phone keeps room at its sides for the places' names. */
  const ball = () => Math.min(width * (wide.matches ? 0.36 : 0.275), height * 0.27, 250);

  function heading(): void {
    const { box, home: dock } = at;
    const hub = { x: dock.left + dock.width / 2, y: dock.top + dock.height / 2, r: dock.width / 2 };
    const desk = wide.matches;
    if (!open) {
      // A phone has no limb: the planet waits inside the moon.
      if (desk) aim(planet, box.left + box.width / 2, box.top + box.height / 2, box.width / 2);
      else aim(planet, hub.x, hub.y, 0);
      const lift = press?.kind === 'pull' ? press.pull : 0;
      const drag = press?.kind === 'swipe' ? within((pointer!.x - press.x) * 0.5, 64) : 0;
      const heat = moonHeat;
      aim(moon, hub.x + drag - (desk ? 8 * heat * side : 0), hub.y + lift - (desk ? 0 : 4 * heat), hub.r + 4 * heat);
      for (const place of places) {
        if (!place.docked) aim(place.drop, hub.x, hub.y, 0);
        else aim(place.drop, place.x + 12 * place.heat * side, place.y, place.r + 6 * place.heat);
      }
      if (ring <= 0) return;
    }
    const share = open ? 1 : ring;
    /** Out in the middle, or as much of the way there as is left of the ring. */
    const to = (d: Drop, x: number, y: number, r: number) =>
      aim(d, d.tx + (x - d.tx) * share, d.ty + (y - d.ty) * share, d.tr + (r - d.tr) * share);
    const r = ball();
    const across = desk ? Math.min(width * 0.4, r * 1.95) : width * 0.385;
    const down = desk ? r * 1.32 : height * 0.33;
    const middleY = height * 0.46;
    to(planet, width / 2, middleY, r);
    to(moon, width / 2, middleY, 0);
    const orbit = places.filter((p) => p.pin);
    orbit.forEach((place, i) => {
      const angle = spin + (i / orbit.length) * Math.PI * 2 - Math.PI / 2;
      const size = orbR() * (1 + 0.3 * place.heat);
      to(place.drop, width / 2 + Math.cos(angle) * across * side, middleY + Math.sin(angle) * down, size);
    });
    for (const place of places) if (!place.pin) to(place.drop, width / 2, middleY, 0);
  }

  /**
   * The way home is a spin that runs down: the ring turns on about the planet, drops, threads and all, and winds in. What
   * is turned is where they are and where they are going, so no spring has to chase it.
   */
  function wind(dt: number): void {
    if (open || closing >= CLOSING) return;
    const angle = (whirl(closing + dt) - whirl(closing)) * way;
    closing = Math.min(CLOSING, closing + dt);
    ring = Math.min(ring, winding(closing));
    spin += angle;
    const [cos, sin] = [Math.cos(angle * ring * side), Math.sin(angle * ring * side)];
    for (const p of held()) for (const d of [p.drop, p.bend]) swing(d, planet, cos, sin);
    heading();
  }

  /** The place that has the ember: the one on screen, the one just pressed, or the one the open planet names. */
  let bearer: Place | undefined;
  function follow(): void {
    // On the way home it stays with the place it was on.
    const going = out && !open && !headed ? places.find((p) => p.id === bearer?.id) : undefined;
    const place = open ? (named ?? here) : (going ?? headed?.place ?? here);
    bearer = place;
    if (out && place) {
      // In orbit it is that place's drop, wherever that is by now: they come out, turn and go home as one.
      const { x, y, r } = place.drop;
      const far = Math.hypot(x - ember.x, y - ember.y);
      const thin = Math.max(0.62, 1 - far / 420);
      if (ember.r < 1) Object.assign(ember, { x, y });
      if (tail.r < 1) Object.assign(tail, { x, y });
      aim(ember, x, y, r < 2 ? 0 : (r + 1.5) * thin);
      tail.tr = r < 2 ? 0 : r * 0.8 * thin;
    } else if (!place || place.drop.tr <= 0) {
      aim(ember, ember.x, ember.y, 0);
      tail.tr = 0;
    } else {
      const { tx, ty, tr } = place.drop;
      const far = Math.hypot(tx - ember.x, ty - ember.y);
      const thin = Math.max(0.62, 1 - far / 420);
      if (ember.r < 1 && far > 2) Object.assign(ember, { x: tx, y: ty });
      aim(ember, tx, ty, (tr + 1.5) * thin);
      tail.tr = tr * 0.8 * thin;
    }
    tail.tx = ember.x;
    tail.ty = ember.y;
  }

  /** Which thread is a place's: the same one that lights up in the ball when it is the place on screen. */
  const thread = (p: Place) => places.indexOf(p) % THREADS.length;
  /** The places a thread reaches to. */
  const held = () => (out ? places.filter((p) => p.pin).slice(0, ARMS) : []);
  /** Where a place's thread leaves the others: it sweeps round the ball a little as the sphere in it turns. */
  function stand(p: Place, far: number, lean: number): { x: number; y: number } {
    const to = Math.atan2(p.drop.y - planet.y, p.drop.x - planet.x);
    // A phone has the names over and under the drops: there the threads keep to the planet's side of them.
    if (!wide.matches) lean *= 0.4 - 0.8 * Math.sin(2 * to);
    const angle = to + lean * (0.75 + 0.3 * Math.sin(hyper * 0.8 + thread(p) * 1.9));
    return { x: planet.x + Math.cos(angle) * planet.r * far, y: planet.y + Math.sin(angle) * planet.r * far };
  }
  function hang(h: number): number {
    let busy = 0;
    for (const p of held()) {
      // Its middle hangs between the skin and the drop, however near each other those are.
      const far = Math.hypot(p.drop.x - planet.x, p.drop.y - planet.y) / Math.max(planet.r, 1);
      const { x, y } = stand(p, Math.min(1.3, far * 0.72), 0.55);
      aim(p.bend, x, y, p.drop.r);
      busy += (open ? spring(p.bend, h, 90, 8.5) : spring(p.bend, h, 420, 34)) * 0.25;
    }
    return busy;
  }

  // ── The loop ──────────────────────────────────────────────────────────────────────────────────────────────────

  let moonHeat = 0;
  /** Where along the limb a point is, 0 to 1. */
  const along = (d: { y: number }) => d.y / height;
  const swell = () => (out || !wide.matches ? 0 : 1);

  function warm(dt: number): number {
    const focus = document.activeElement;
    let moved = 0;
    for (const place of places) {
      let to = 0;
      if (open) to = place === named ? 1 : 0;
      else if (place.docked) {
        if (focus && focus === place.row && focus.matches(':focus-visible')) to = 1;
        else if (pointer && !press && Math.abs(pointer.x - place.x) < 210) {
          to = Math.exp(-(((pointer.y - place.y) / 30) ** 2));
        }
      }
      const was = place.heat;
      place.heat += (to - was) * ease(dt, 13);
      moved += Math.abs(place.heat - was);
      if (place.shown < 0.99) moved += (1 - place.shown) * 0.2;
      place.shown += (1 - place.shown) * ease(dt, 11);
    }
    const near = pointer && !open && Math.hypot(pointer.x - moon.x, pointer.y - moon.y) < moon.r + 10;
    const to = near || (focus === button && button!.matches(':focus-visible')) || press ? 1 : 0;
    moonHeat += (to - moonHeat) * ease(dt, 13);
    return moved + Math.abs(to - moonHeat);
  }

  function step(dt: number): number {
    let busy = warm(dt) * 40;
    if (open) {
      spin += spinning * dt;
      spinning *= Math.exp(-dt * 2.2);
      busy += Math.abs(spinning) * 20;
    }
    turn += turning * dt;
    turning *= Math.exp(-dt * 2.4);
    // Out in the middle of the window it goes on turning by itself, for as long as somebody is choosing
    // and the machine keeps up.
    const idle = open && level > 0.5;
    hyper += ((idle ? 0.34 : 0) + stir + (open ? spinning * 0.4 * side : 0)) * dt;
    stir *= Math.exp(-dt * 1.7);
    dusk += ((open ? 1 : 0) - dusk) * ease(dt, open ? 9 : 8);
    said += ((open ? 1 : 0) - said) * ease(dt, open ? 9 : 24);
    if (!open && dusk < 0.012) dusk = 0;
    busy += dusk % 1 > 0.01 && dusk < 0.99 ? 4 : 0;
    busy += Math.abs(turning) * 40 + rolls(dt) * 20 + Math.abs(stir) * 30 + (idle ? 4 : 0) + glint(dt) * 9;
    heading();
    const push =
      pointer && swell() && Math.abs(pointer.x - planet.x) < planet.r + 210
        ? (s: number) => 420 * Math.exp(-(((s * height - pointer!.y) / 52) ** 2))
        : undefined;
    const loose = open || out;
    const steps = Math.max(1, Math.ceil(dt / STEP - 0.01));
    const h = dt / steps;
    // A hand on the moon has it: it stays under the finger, and is let go at the finger's speed.
    const pulled = press !== null && press.kind !== 'pending' && !open;
    if (closing < CLOSING) busy += 40;
    const before = busy;
    for (let i = 0; i < steps; i++) {
      busy = before;
      busy += spring(planet, h, loose ? 60 : 200, loose ? 13.5 : 26);
      busy += spring(moon, h, pulled ? 1800 : loose ? 95 : 150, pulled ? 72 : 14);
      const rides = out && bearer ? { ...bearer.drop } : undefined;
      wind(h);
      places.forEach((p, k) => (busy += spring(p.drop, h, loose ? 95 - k * 1.6 : 150, loose ? 13 : 15)));
      // In orbit the ember goes along with its drop, and springs only over what is between them.
      if (rides) for (const d of [ember, tail]) carry(d, bearer!.drop.x - rides.x, bearer!.drop.y - rides.y);
      follow();
      // On its way between two places in orbit it is a drop of its own; on one, it is that one.
      busy += out
        ? spring(ember, h, 260, 30) + spring(tail, h, 150, 22)
        : spring(ember, h, 105, 15) + spring(tail, h, 85, 15);
      busy += skin.step(h, push) * 0.02 + hang(h);
    }
    return busy;
  }

  /** The place on screen, or the one the open planet names, is a thread of the sphere, and has the light. */
  function glint(dt: number): number {
    const place = open ? (named ?? here) : (headed?.place ?? here);
    const want = place ? thread(place) : lit;
    const to = place && want === lit ? 1 : 0;
    if (still) [lit, glow] = [want, place ? 1 : 0];
    else if (glow < 0.02 && to === 0) lit = want;
    else glow += (to - glow) * ease(dt, to ? 5 : 16);
    return Math.abs((place ? 1 : 0) - glow);
  }

  /** The page's own movement rolls the moon of a phone, in the same frame. It runs on a little after the page stops. */
  function rolls(dt: number): number {
    const top = window.scrollY;
    const moved = top - (scrolled ?? top);
    scrolled = top;
    hyper += moved * 0.0011;
    if (wide.matches || open) return (rolling = 0);
    rolling = moved && dt > 0 ? rollSpeed(moved / dt) : rolling * Math.exp(-dt * 6);
    roll += rolling * dt;
    return Math.abs(rolling);
  }

  /**
   * On a phone the toolbar moves the bottom of the window as the page is scrolled, and the stylesheet moves the moon's box
   * and the canvas with it. The water goes along by just as much, so it is drawn where the canvas had it: springs here
   * would show the globe trailing its own button.
   */
  function ride(): void {
    const { left, top } = at.home;
    if (rode && !wide.matches && !out) {
      const [dx, dy] = [left - rode.left, top - rode.top];
      if (dx || dy) for (const d of [planet, moon, ember, tail, ...places.map((p) => p.drop)]) carry(d, dx, dy);
    }
    rode = { left, top };
  }

  function tick(now: number): void {
    next = 0;
    const gap = last === null ? null : (now - last) / 1000;
    const dt = beat.next(gap);
    last = now;
    at = look();
    ride();
    if (headed && now > headed.until) headed = null;
    let busy: number;
    if (first || still) {
      if (still) {
        places.forEach((p) => (p.heat = open ? (p === named ? 1 : 0) : 0));
        spinning = turning = stir = ring = 0;
        closing = CLOSING;
        dusk = said = open ? 1 : 0;
        glint(0);
      }
      heading();
      for (const d of [planet, moon, ...places.map((p) => p.drop)]) settle(d);
      follow();
      ember.x = ember.tx;
      ember.y = ember.ty;
      follow();
      settle(ember);
      settle(tail);
      hang(0);
      for (const p of places) settle(p.bend);
      skin.rest();
      if (first && !still) resume();
      first = false;
      busy = still ? 0 : 9;
    } else {
      busy = step(dt);
      if (gap !== null) pace(gap);
    }
    const running = busy > 3;
    flow += ((running ? 1 : 0) - flow) * ease(dt, running ? 6 : 1.8);
    time += dt * flow;
    if (out && !open && away() < 24 && dusk === 0 && closing >= CLOSING) {
      setOut(false);
      at = look();
      heading();
    }
    place();
    nightfall(painter ? dusk : 0);
    draw();
    if (cost === undefined && painter?.drawn()) cost = Math.round(performance.now() - began);
    quiet = still || (busy < 1.2 && flow < 0.03) ? quiet + 1 : 0;
    if (quiet < (still ? 1 : 6) && !document.hidden) next = requestAnimationFrame(tick);
    else {
      last = null;
      // The canvas is as large as the window until now: to make it smaller while something moves holds the frame up.
      if (!out && widened) {
        frame!.removeAttribute('data-planet-wide');
        widened = false;
        at = look();
        draw(1);
      } else if (drawnAt < 1) draw(1);
      // The frame that stays on screen is drawn whole, however few pixels the moving ones had.
    }
  }

  function wake(): void {
    quiet = 0;
    if (next || stop.signal.aborted || (waiting && !open && !press)) return;
    next = requestAnimationFrame(tick);
  }

  /**
   * A machine that cannot keep up draws fewer pixels, and more again once it can. It aims at the display's own rate, 120 or
   * 240 a second, for as long as that costs only a little sharpness, and at 60 whatever it costs.
   */
  function pace(gap: number): void {
    // A page still loading holds everything up, and a stall is not this canvas's doing.
    if (gap > 0.2 || document.readyState !== 'complete') return;
    if (beat.late(gap, level > 0.62)) {
      late++;
      onTime = 0;
    } else {
      late = Math.max(0, late - 0.5);
      onTime++;
    }
    if (late > 10 && level > 0.45) {
      level *= 0.8;
      late = 0;
      patience = Math.min(1200, patience * 2);
    } else if (onTime > patience && level < 1) {
      level = Math.min(1, level / 0.8);
      onTime = 0;
    }
  }

  /** How far the planet is from where it is heading, px. */
  const away = () => Math.hypot(planet.x - planet.tx, planet.y - planet.ty) + Math.abs(planet.r - planet.tr);

  // ── Drawing ───────────────────────────────────────────────────────────────────────────────────────────────────

  const wet = (d: Drop) => (swell() ? d.x + skin.at(along(d)) * 0.9 * side : d.x);

  /** Writes a style where it changed. The browser looks at every write, the same value or not. */
  const written = new Map<HTMLElement | SVGElement, Record<string, string>>();
  function put(el: HTMLElement | SVGElement, name: string, value: string): void {
    let was = written.get(el);
    if (!was) written.set(el, (was = {}));
    if (was[name] === value) return;
    was[name] = value;
    el.style.setProperty(name, value);
  }

  function place(): void {
    const calm = Math.max(0, 1 - away() / 90);
    // The sidebar's names leave as the ones in orbit come up, and come home on their drops, in the night's white until the
    // page's light is back. What stands on no drop is there again as the ring winds in.
    // One name a drop: the one in orbit is gone before the sidebar's comes up.
    const up = out ? Math.max(0, 1 - said * 2) : 1;
    // Halfway between white and the ink is a grey nobody can read on a page halfway there, so it changes over quickly.
    const white = Math.min(1, Math.max(0, (dusk - 0.26) / 0.14));
    if (stem) put(stem, 'clip-path', up < 0.01 ? 'inset(100%)' : '');
    const back = out ? up * (open ? 1 : 1 - ring) : 1;
    for (const el of loose) put(el, 'opacity', back < 1 ? back.toFixed(2) : '');
    for (const p of places) {
      const d = p.drop;
      const x = wet(d);
      if (up >= 0.01 && p.row && p.docked) {
        // A tenth of a pixel is less than anybody sees, and every write has the browser list the page again.
        put(p.row, 'translate', `${(x - p.x).toFixed(1)}px ${(d.y - p.y).toFixed(1)}px`);
        // On the parts themselves: a property they inherit restyles every line of the icon with them.
        if (p.icon) put(p.icon, 'scale', (1 + p.heat * 0.22 + (p === here ? 0.12 : 0)).toFixed(2));
        if (p.words[0]) {
          put(p.words[0], 'translate', `${((d.r - p.r) * side).toFixed(1)}px`);
          put(p.words[0], 'scale', (1 + p.heat * 0.16).toFixed(2));
        }
        // A place with no drop in orbit waits in the planet's middle.
        const seen = p.pin ? up : back;
        for (const el of p.words) {
          put(el, 'opacity', seen < 1 ? seen.toFixed(2) : '');
          put(el, 'color', white > 0 && painter ? css(blend(inks[p === here ? 1 : 0], WHITE, white)) : '');
        }
      }
      if (out && p.pin) {
        // Nothing here moves a box in the page's layout: a place grows by a scale, and its name makes room by a shift.
        put(p.pin, 'translate', `${x.toFixed(2)}px ${(d.y - height / 2).toFixed(2)}px`);
        put(p.dot!, 'scale', (Math.max(0, d.r) / orbR()).toFixed(4));
        const grown = d.r - orbR();
        const lean = (d.x - width / 2) * side;
        const at =
          !wide.matches || Math.abs(lean) < 34 ? (d.y < planet.y ? 'over' : 'under') : lean > 0 ? 'end' : 'start';
        if (p.pin.dataset.at !== at) {
          // A name that changes sides comes up there afresh.
          if (p.pin.dataset.at && !still) p.shown = 0;
          p.pin.dataset.at = at;
        }
        // A name near the window's edge moves in from it.
        const room = p.wide / 2 + 8;
        let inward = 0;
        if (at === 'over' || at === 'under') {
          // It stands clear of the drop that is named, which is the largest, and then of the window's edges.
          const big = named && named !== p ? named.drop : undefined;
          const line = d.y + (at === 'over' ? -1 : 1) * (d.r + 12);
          if (big && Math.abs(line - big.y) < big.r + 8) {
            const over = p.wide / 2 + big.r + 6 - Math.abs(x - big.x);
            if (over > 0) inward = x < big.x ? -over : over;
          }
          const at0 = x + inward;
          inward += Math.max(room - at0, 0) - Math.max(at0 + room - width, 0);
        }
        const beside = at === 'start' || at === 'end';
        if (beside) inward = grown * (at === 'end' ? 1 : -1) * side;
        const up = beside ? 0 : at === 'over' ? -grown : grown;
        put(p.word!, 'translate', `calc(${beside ? '0px' : '-50%'} + ${inward.toFixed(2)}px) ${up.toFixed(2)}px`);
        put(p.word!, 'opacity', (p.shown * Math.max(0, said * 2 - 1) * Math.max(0, 1 - away() / 200)).toFixed(3));
      }
    }
    if (out) {
      put(word!, 'opacity', open ? calm.toFixed(3) : '0');
      put(word!, 'translate', `${planet.tx}px ${planet.ty - height / 2}px`);
      put(button!, 'translate', '');
    }
    if (!painter) {
      // A phone's still planet has no size at rest: out, it is a circle of the planet's own, placed from the start of the
      // window's middle line, as the pins are.
      const flat = !wide.matches;
      const across = `${flat && out ? 2 * Math.max(0, planet.r) : 0}px`;
      body!.style.width = body!.style.height = flat ? across : '';
      const box = flat ? planet.r : body!.offsetWidth / 2;
      const from = flat ? { x: box, y: box + height / 2 } : { x: rest.x + rest.width / 2, y: rest.y + rest.height / 2 };
      body!.style.transform = out
        ? `translate(${planet.x - from.x}px, ${planet.y - from.y}px) scale(${planet.r / Math.max(1, box)})`
        : '';
    }
  }

  /**
   * Device px a CSS px on the canvas. What the machine cannot keep up with is drawn with fewer (`level`) and stretched to
   * these on the graphics card: another size of canvas is another surface, and every browser stops to make it.
   */
  const sharp = () => {
    const most = Math.min(window.devicePixelRatio || 1, wide.matches ? 1.5 : 2);
    return still ? most : Math.min(most, Math.sqrt(PIXELS / (at.canvas.width * at.canvas.height)));
  };

  function draw(share = still ? 1 : level): void {
    if (!painter) return;
    const box = at.canvas;
    if (box.width === 0) return;
    drawnAt = share;
    const shifted = places.filter((p) => p.drop.r > 0.5).map((p) => ({ ...p.drop, x: wet(p.drop) }));
    painter.paint(
      {
        box,
        window: { width, height },
        planet,
        drops: shifted,
        moon: { ...moon, x: swell() ? moon.x + skin.at(along(moon)) * 0.5 * side : moon.x },
        ember: [
          { ...ember, x: wet(ember) },
          { ...tail, x: wet(tail) },
        ],
        skin,
        swell: swell(),
        join: out ? 30 : 19,
        time,
        turn: turn + (wide.matches ? window.scrollY * 0.0009 : 0),
        roll,
        hyper,
        here: THREADS[lit]!.map((n) => n * (0.96 + 0.04 * glow)) as unknown as Ink,
        // Fewer steps on a machine that falls behind: a thread far in is a little less sharp.
        steps: Math.round(STEPS * Math.max(0.6, level)),
        calm: open && named ? Math.max(0, 1 - away() / 90) : 0,
        // The open planet stands in its own night, and that is what its glass lets through.
        night: night + (1 - night) * dusk,
        ground: blend(ground, dark, dusk),
        dusk,
        dark,
        arms: held().map((p): Arm => ({
          root: stand(p, 0.5, 0.95),
          bend: p.bend,
          drop: p.drop,
          lit: p.heat,
          hue: hues[thread(p)]!,
        })),
        side,
        ink,
        dyes,
        // White marks stand on the ember there, so it is no lighter than they can bear.
        signal: signal.map(
          (n) => n * (1 + (Math.min(1, EMBER_MOST / light(signal)) ** (1 / 2.2) - 1) * dusk),
        ) as unknown as Ink,
      },
      sharp(),
      share,
    );
  }

  // ── Out and home ──────────────────────────────────────────────────────────────────────────────────────────────

  function setOut(value: boolean): void {
    out = value;
    frame!.toggleAttribute('data-planet-out', value);
    if (value) {
      frame!.setAttribute('data-planet-wide', '');
      widened = true;
      return;
    }
    for (const p of places) if (p.pin) put(p.pin, 'translate', '');
  }

  function name(place: Place | undefined): void {
    for (const p of places) p.pin?.toggleAttribute('data-named', p === place);
    named = place;
    const text = place?.word?.textContent ?? '';
    if (word!.textContent !== text) word!.textContent = text;
    word!.style.setProperty('--letters', String(Math.max(5, [...text].length)));
    word!.style.setProperty('--ball', `${ball().toFixed(0)}px`);
  }

  /**
   * THE NIGHT behind the open planet has one level, `dusk`, and everything dark follows it in the same frame: what the
   * canvas lays, the veil under it, and the page's own ground at the window's edges. Two fades with a clock each showed a
   * light page between them, which is a flash.
   * Nothing fixed may be painted at a window's edge on iOS, so there the veil is a sheet of the page itself, as long as it
   * is; and what is past the page (Safari's strips, a scrollbar's gutter) is the root's colour. That goes in a few steps,
   * because each one paints the window, and not at all where there is nothing past the page.
   */
  const veil = part('veil')!;
  const html = document.documentElement;
  const sheet = html.classList.contains('ios-webkit') ? document.createElement('div') : null;
  if (sheet) {
    sheet.className = 'globe-nav__sheet';
    frame.after(sheet);
  }
  let step0 = 0;
  function nightfall(level: number): void {
    for (const layer of sheet ? [veil, sheet] : [veil]) {
      put(layer, '--planet-night', level ? css(dark) : '');
      put(layer, 'opacity', level ? level.toFixed(3) : '');
    }
    if (sheet) put(sheet, 'visibility', level ? 'visible' : '');
    // Past the page is only a scrollbar's gutter elsewhere, where the scrollbar takes room at all.
    const steps = sheet ? NIGHT_STEPS : window.innerWidth > width ? NIGHT_STEPS / 2 : 0;
    const now = steps && Math.round(level * steps) / steps;
    if (now === step0) return;
    step0 = now;
    for (const el of [html, document.body]) put(el, '--planet-dim', now ? css(blend(ground, dark, now)) : '');
    html.toggleAttribute('data-planet-night', now > 0);
  }

  const shut = button.getAttribute('aria-label') ?? '';

  function setOpen(value: boolean, speed = 0): void {
    if (value === open) return;
    open = value;
    root.toggleAttribute('data-open', value);
    button!.setAttribute('aria-expanded', String(value));
    button!.setAttribute('aria-label', value ? (button!.dataset.close ?? shut) : shut);
    pins!.inert = !value;
    const bar = part('bar');
    if (bar) bar.inert = !value;
    if (value) {
      // Where it goes home to, while the page is still as it was.
      at = look();
      setOut(true);
      for (const p of places) {
        p.shown = 1;
        Object.assign(p.bend, { ...moon, tx: moon.x, ty: moon.y });
        p.pin?.style.setProperty('--r', `${orbR()}px`);
      }
      const orbit = places.filter((p) => p.pin);
      const facing = Math.max(
        0,
        orbit.findIndex((p) => p === here),
      );
      spin = (-facing / orbit.length) * Math.PI * 2 - (still ? 0 : 0.35);
      spinning = still ? 0 : 0.9;
      stir = still ? 0 : 1.5;
      closing = CLOSING;
      ring = 0;
      moon.vy = speed * 1000;
      name(here?.pin ? here : orbit[facing]);
      orbit[facing]?.pin?.focus({ preventScroll: true });
    } else {
      name(undefined);
      if (!still) skin.splash(along(moon), 260);
      // It turns on the way it was turning, and the ball on its own axis with it, long after it is home.
      way = spinning < 0 ? -1 : 1;
      closing = still ? CLOSING : 0;
      // A planet that was not out yet has less of a way to go.
      ring = still ? 0 : dusk;
      if (!still) turning += way * side * 5;
      stir = still ? 0 : 2.4;
      if (root.contains(document.activeElement)) button!.focus({ preventScroll: true });
    }
    // The canvas is the window while the planet is out (the stylesheet, by `data-planet-out`).
    wake();
  }

  // ── From one page to the next ─────────────────────────────────────────────────────────────────────────────────

  const size = () => `${width}x${height}${side}`;
  const bodies = () =>
    new Map<string, Drop>([
      ['planet', planet],
      ['moon', moon],
      ['ember', ember],
      ['tail', tail],
      ...places.map((p) => [p.id, p.drop] as const),
    ]);

  /**
   * A page that loads whole takes the water as the last one left it, whatever led to it, and goes on from that very
   * frame. `lib/prepaint/planet.ts` reads this too, for the paint before this file is there.
   */
  function keep(): void {
    if (still) return;
    const kept: Kept = {
      at: Date.now(),
      size: size(),
      ember: out ? '' : [wet(ember) - at.canvas.left, ember.y - at.canvas.top, ember.r].map(Math.round).join(' '),
      out,
      bodies: Object.fromEntries([...bodies()].map(([id, d]) => [id, pack(d)])),
      skin: skin.pack(),
      turn,
      time,
      turning,
      roll,
      hyper,
      stir,
      lit,
      glow,
      spin,
      dusk,
      said,
      closing: open ? 0 : closing,
      way,
      cost,
      best: beat.best,
    };
    writeJson(KEPT, kept, { storage: 'session' });
  }

  function resume(): void {
    const kept = readJson<Kept | null>(KEPT, null, { storage: 'session' });
    removeKey(KEPT, { storage: 'session' });
    document.documentElement.removeAttribute('data-ember-kept');
    if (kept?.best && kept.best >= 1 / 360) beat.best = Math.min(beat.best, kept.best);
    if (!kept?.bodies || Date.now() - kept.at > KEPT_MS || kept.size !== size()) return;
    // A page already on show has its planet at home with the ember where it was: only that goes on.
    const shown = !hand && performance.getEntriesByType('paint').length > 0;
    for (const [id, d] of bodies()) if (!shown || id === 'ember' || id === 'tail') unpack(d, kept.bodies[id]);
    skin.unpack(kept.skin);
    ({ turn, time, turning, spin, roll = 0, hyper = 0, stir = 0, lit = 0, glow = 0 } = kept);
    flow = 1;
    if (kept.out && !shown) {
      ({ dusk = 1, said = 0, closing = 0, way = 1 } = kept);
      ring = winding(closing);
      setOut(true);
      at = look();
    }
  }

  // ── Hands ─────────────────────────────────────────────────────────────────────────────────────────────────────

  const placeAt = (event: Event) => {
    const link = (event.target as Element | null)?.closest?.<HTMLElement>('.site-sidebar__link, .globe-nav__pin');
    return link ? places.find((p) => p.row === link || p.pin === link) : undefined;
  };

  on<PointerEvent>(
    window,
    'pointermove',
    (event) => {
      const was = pointer;
      pointer = { x: event.clientX, y: event.clientY };
      if (press && event.pointerId === press.id) return dragged(event);
      if (event.pointerType === 'touch' && !open) return;
      if (open) {
        const over = placeAt(event);
        if (over && over !== named) name(over);
        return wake();
      }
      if (!wide.matches) return;
      const reach =
        Math.abs(event.clientX - (side > 0 ? 0 : width)) <
        Math.abs(planet.tx + planet.tr * side - (side > 0 ? 0 : width)) + 230;
      if (reach) {
        if (was && !still) turning += (event.clientY - was.y) * -0.0011;
        wake();
      } else if (was && next === 0 && places.some((p) => p.heat > 0.01)) wake();
    },
    { passive: true },
  );
  on(document.documentElement, 'pointerleave', () => {
    pointer = null;
    wake();
  });
  on(window, 'scroll', () => (still ? undefined : wake()), { passive: true });

  on<PointerEvent>(root, 'pointerdown', (event) => {
    if (event.button !== 0) return;
    const target = event.target as Element;
    if (!open && !moonBox.contains(target)) return;
    if (open && target.closest('.globe-nav__bar')) return;
    press = { id: event.pointerId, x: event.clientX, y: event.clientY, kind: 'pending', pull: 0 };
    pointer = { x: event.clientX, y: event.clientY };
    track.reset(event.clientX, event.clientY, event.timeStamp);
    wake();
  });
  let dragX = 0;
  /** The last push a finger gave the ring, and how long it took, ms. */
  let flung = { push: 0, at: 0, over: 0 };
  function dragged(event: PointerEvent): void {
    const dx = event.clientX - press!.x;
    const dy = event.clientY - press!.y;
    track.add(event.clientX, event.clientY, event.timeStamp);
    if (press!.kind === 'pending') {
      press!.kind = classifyDockGesture(dx, dy);
      dragX = event.clientX;
      if (press!.kind !== 'pending' && open) press!.kind = 'turn';
    }
    if (open) {
      if (press!.kind === 'turn') {
        const step = event.clientX - dragX;
        dragX = event.clientX;
        // Over the planet's middle a finger pushes the near side; under it, the ring's. The ring stays with the finger.
        const push = (step * (event.clientY < planet.y ? 1 : -1) * side) / Math.max(60, planet.r * 1.5);
        spin += push;
        spinning = 0;
        flung = { push, at: event.timeStamp, over: event.timeStamp - flung.at };
      }
    } else if (press!.kind === 'pull') press!.pull = Math.min(0, within(dy * 0.7, 88));
    else if (press!.kind === 'swipe') {
      const way = dx < 0 === side > 0 ? 'next' : 'prev';
      if (Math.abs(dx) > 16 && peek(way)) root.dataset.swipe = way;
      else delete root.dataset.swipe;
    }
    wake();
  }
  const peek = (way: string) => root.querySelector<HTMLElement>(`.globe-nav__peek > [data-side="${way}"]`);
  let dragging = false;
  const release = (event: PointerEvent) => {
    if (!press || event.pointerId !== press.id) return;
    const { kind, x, y } = press;
    press = null;
    if (event.pointerType === 'touch') pointer = null;
    // The click that follows a drag is not a press.
    dragging = kind !== 'pending';
    if (dragging) setTimeout(() => (dragging = false), 0);
    delete root.dataset.swipe;
    if (kind === 'turn' && event.timeStamp - flung.at < 60) {
      spinning = Math.max(-9, Math.min(9, (flung.push / Math.max(4, flung.over)) * 1000));
    }
    if (event.type === 'pointerup' && !open) {
      const { vx, vy } = track.velocity(event.timeStamp);
      if (kind === 'pull' && pullOpens(event.clientY - y, vy, 240)) setOpen(true, vy);
      else if (kind === 'swipe') {
        const step = swipeStep(event.clientX - x, vx, side < 0);
        if (step) peek(step > 0 ? 'next' : 'prev')?.click();
      }
    }
    wake();
  };
  on(window, 'pointerup', release);
  on(window, 'pointercancel', release);
  on<DragEvent>(root, 'dragstart', (event) => event.preventDefault());

  on<MouseEvent>(
    window,
    'click',
    (event) => {
      if (!(event.target instanceof Element)) return;
      if (dragging && root.contains(event.target)) {
        event.preventDefault();
        event.stopPropagation();
        return;
      }
      if (button.contains(event.target)) {
        // The keyboard's press (no `detail`) closes; a finger on the open planet goes to the place it names.
        if (!open) setOpen(true);
        else if (event.detail === 0 || !named?.pin || named === here) setOpen(false);
        else named.pin.click();
      } else if (event.target.closest('.globe-nav__veil')) setOpen(false);
      else if (event.target.closest('[data-planet-open]')) setOpen(true);
    },
    { capture: true },
  );
  on<MouseEvent>(document, 'click', (event) => {
    if (open && (event.target as Element).closest?.('.globe-nav__bar-item')) return setOpen(false);
    const to = placeAt(event);
    if (!to || event.metaKey || event.ctrlKey || event.shiftKey || event.button !== 0) return;
    if (to !== here) headed = { place: to, until: performance.now() + 6000 };
    if (!still && !open) skin.splash(along(to.drop), 420);
    if (!still) stir = 1.6;
    if (open) setTimeout(() => setOpen(false), still ? 0 : 180);
    wake();
  });
  on(pins, 'focusin', (event: FocusEvent) => {
    const to = placeAt(event);
    if (open && to) {
      name(to);
      wake();
    }
  });
  for (const type of ['focusin', 'focusout']) on(frame, type, wake);
  on<KeyboardEvent>(document, 'keydown', (event) => {
    if (!open) return;
    const stops = [...root.querySelectorAll<HTMLElement>('.globe-nav__pin, [data-globe-stop], [data-globe-button]')];
    const action = globeKeyAction({
      key: event.key,
      shiftKey: event.shiftKey,
      open,
      stops: stops.length,
      active: stops.indexOf(document.activeElement as HTMLElement),
    });
    if (action.type === 'none') return;
    event.preventDefault();
    if (action.type === 'close') setOpen(false);
    else stops[action.index]?.focus();
  });

  // ── What changes under it ─────────────────────────────────────────────────────────────────────────────────────

  const sizes = new ResizeObserver(measure);
  let watched: Element[] = [];
  function watch(): void {
    const now = [frame!, ...(stem ? [stem, ...stem.querySelectorAll('li, .site-sidebar__local')] : [])];
    for (const el of watched) if (!now.includes(el as HTMLElement)) sizes.unobserve(el);
    for (const el of now) if (!watched.includes(el)) sizes.observe(el);
    watched = now;
  }
  const changes = new MutationObserver((records) => {
    if (records.some((r) => r.type === 'childList')) {
      collect();
      watch();
    } else {
      const was = here;
      locate();
      // A new page: the planet goes home.
      if (here !== was && open) setOpen(false);
    }
    measure();
  });
  const looks = new MutationObserver(read);
  changes.observe(root, { subtree: true, childList: true, attributes: true, attributeFilter: ['aria-current'] });
  if (stem) {
    changes.observe(stem, { subtree: true, childList: true, attributes: true, attributeFilter: ['aria-current'] });
    on(
      stem,
      'scroll',
      (event: Event) => {
        const slot = event.target as HTMLElement;
        if (slot.classList.contains('site-sidebar__local')) markEdges(slot);
      },
      { capture: true, passive: true },
    );
  }
  looks.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ['class', 'style', 'data-jelly-motion', 'dir'],
  });
  on(window, 'resize', measure);
  on(window, 'pagehide', keep);
  on<PageTransitionEvent>(window, 'pageshow', (event) => {
    if (!event.persisted) return;
    // Back from the browser's own cache: this page is as it was left, and the water is where the other page left it.
    headed = null;
    last = null;
    setOpen(false);
    first = true;
    measure();
  });
  on(document, 'visibilitychange', () => document.hidden || wake());
  on(canvas, 'webglcontextlost', () => frame.removeAttribute('data-planet-wet'));

  collect();
  watch();
  read();
  measure();
  // The page is shown first and the canvas drawn after it: on a machine that draws without a graphics card the first frame
  // takes longer than the whole page. Where the last page's planet was quick, this one's is in the first paint.
  const start = () => {
    if (stop.signal.aborted) return;
    began = performance.now();
    Painter.on(canvas, (ready) => {
      if (stop.signal.aborted) return ready?.release();
      painter = ready;
      waiting = false;
      frame.toggleAttribute('data-planet-wet', ready !== null);
      // What the still planet was moved by is the canvas's to draw now.
      if (ready) body.removeAttribute('style');
      wake();
    });
  };
  const quick = (readJson<Kept | null>(KEPT, null, { storage: 'session' })?.cost ?? Infinity) <= QUICK_MS;
  if (hand) wake();
  else if (quick || performance.getEntriesByType('paint').length > 0) start();
  else requestAnimationFrame(() => setTimeout(start));

  return (over = false) => {
    if (over) keep();
    stop.abort();
    if (next) cancelAnimationFrame(next);
    for (const observer of [sizes, changes, looks]) observer.disconnect();
    if (!over) painter?.release();
    canvas.remove();
    nightfall(0);
    sheet?.remove();
    // This page may be shown again: it is left as the server drew it.
    for (const [el, styles] of written) for (const name in styles) el.style.removeProperty(name);
    if (open) {
      button.setAttribute('aria-expanded', 'false');
      button.setAttribute('aria-label', shut);
      pins.inert = true;
      const bar = part('bar');
      if (bar) bar.inert = true;
      name(undefined);
    }
    for (const name of ['data-live', 'data-open', 'data-swipe']) root.removeAttribute(name);
    for (const name of ['data-planet-out', 'data-planet-wide', 'data-planet-wet']) frame.removeAttribute(name);
    return over && painter ? { canvas, painter, beat, level, cost } : undefined;
  };
}
