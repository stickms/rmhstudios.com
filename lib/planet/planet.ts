/**
 * THE GLOBE: how the site is navigated (docs/design/navigation.md). A ball of plasma with a tree of lightning in it, and a
 * place's name at the end of every limb.
 *
 *  - On a desktop it stands at the window's start edge, always, and always alive. The limb of the place pointed at takes
 *    that place's own colour and swells; bare glass draws a bolt to the hand; a press sends a strike down the limb.
 *  - On a phone it is small and floats over the bottom edge. A press, or a pull upward, and it grows to fill the window with
 *    every name on it. The finger that pulled it up can go on along the names and let go on one: one stroke.
 *
 *  - A press on a desktop's bare glass, and the ball grows until it is the window, with the whole site on it (./great/great.ts,
 *    which is asked for when a hand comes near).
 *
 * It works on the server's plain links (`.site-sidebar`, `.globe-nav`), which stand on the still tree without it, and owns the
 * attributes it writes: `data-open`, `data-live`, `data-held` and `data-swipe` on `.globe-nav`, `inert` and `aria-expanded`
 * on its parts, `data-globe`, `-out` and `-wide` on the root, `data-named` and `data-headed` on a name.
 *
 * COST: this file runs when something is pointed at or pressed, never by the frame. The light has a thread of its own
 * (./globe/worker.ts). On a phone one element holds the light and the names, and the compositor moves that one: they cannot
 * part.
 */
import { orFallback } from '@/lib/errors/settle';
import { lerp as mix } from '@/lib/core/math';
import { motionStill } from '@/lib/core/motion-still';
import { VelocityTracker, classifyDockGesture, pullOpens, swipeStep, type DockGestureKind } from './gesture';
import { ORBIT, ease } from './globe/ease';
import { canDraw, listen, tell } from './globe/engine';
import { BALL, NAMES, PARTS, PER, SIZE, type Pane, type Part, type Pose } from './globe/pose';
import { MOST, TYPE, column, coreOf, crown, limbs, seed, wide, type Row, type Shape, type Stand } from './globe/tree';
import type { Great, Place, Stem } from './great/great';
import { forgetInks, lightInks } from './inks';
import { globeKeyAction } from './keys';
import { setOf, type Set as Look } from './space/sets';

/** How long it takes to open, to close, and to answer a hand, ms. */
const OPEN = 560;
const CLOSE = 420;
const HAND_MS = 340;
/** How long before it sets off a movement is told to the compositor and to the light, ms: two frames, so that both have it. */
const LEAD = 34;
/** How long the light waits for word that the ball is on its way, ms. A page that starts just then may keep it from saying so. */
const WORD = 100;
/** How near the middle of the row it is on a finger is still on that row, px: a target of 44. */
const FINGER = 22;
/** How much coarser, or finer than it need be, a canvas may get while the window is drawn to another size. */
const COARSE = 1.35;
/** How far a finger draws the ball up before it goes on by itself, px, and how much of the way that is. */
const TRAVEL = 84;
const DRAWN = 0.42;
/** The most px a canvas has: a phone at three px to one would draw the ball in 2.6 million. */
const MOST_PX = { rest: 1_500_000, wide: 1_000_000 };

const CURVE = `cubic-bezier(${ORBIT.join()})`;

interface Name {
  id: string;
  el: HTMLElement;
  link: HTMLElement | null;
  label: HTMLElement | null;
  /** The middle of its row, where the server put it. The row stays; what moves is the word. */
  row: number;
  way: Way<Word> | undefined;
  move: Animation | undefined;
  /** Its letters reach higher and lower than ours. */
  tall?: boolean;
  /** It has been put where it belongs: what is on the element may be from an earlier visit to the page. */
  set: boolean;
}
/** From one state to another, on the curve all of it shares: since when, on the page's clock, and for how long, ms. */
type Way<T> = { from: T; to: T; start: number; last: number };
const along = ({ start, last }: Way<unknown>, at: number) => (last ? ease((at - start) / last) : 1);
/** Where a desktop's word stands, in the globe's half heights, and how large. */
type Word = [y: number, size: number];
const wordAt = (way: Way<Word>, at: number): Word => {
  const share = along(way, at);
  return [mix(way.from[0], way.to[0], share), mix(way.from[1], way.to[1], share)];
};
type Point = [number, number];
/** The ball on screen, px: its middle and its half width and height. */
type Ball = { x: number; y: number; rx: number; ry: number };
/** What goes from one page to the next that takes its place in the same document. */
export interface Hand {
  /** The ball was open, and closes over the page that comes. */
  open: boolean;
  pointer: Point | null;
  /** How the ball goes, and every word: the next page's go on from there. */
  fly: Way<number> | undefined;
  words: Map<string, Way<Word>>;
}

const canvases: Partial<Record<Pane, HTMLCanvasElement>> = {};
/** The px each has: it is not asked for them, it belongs to the light. */
const sizes: Partial<Record<Pane, [number, number]>> = {};
/** Whether they were made for a desktop's globe: a phone's is another. */
let sizedFor: boolean | undefined;

/** The globe as large as a desktop's window. It is not a page's: one page after the other has it. */
let great: Great | undefined;
let bringing: Promise<Great> | undefined;

/** Moves an element to the front of `parent`, under all it has, without its picture going out for a frame where the browser can. */
function put(parent: Element, el: Element): void {
  const at = parent as Element & { moveBefore?: (node: Node, child: Node | null) => void };
  if (at.moveBefore && el.isConnected) at.moveBefore(el, at.firstChild);
  else at.prepend(el);
}
/** The clock this thread and the light's have in common. */
const clock = () => performance.timeOrigin + performance.now();

export function mountPlanet(root: HTMLElement, from?: Hand): (over?: boolean) => Hand | undefined {
  const stop = new AbortController();
  const on = <T extends Event>(target: EventTarget, type: string, run: (event: T) => void, options = {}) =>
    target.addEventListener(type, run as EventListener, { signal: stop.signal, ...options });
  const part = <T extends HTMLElement = HTMLElement>(name: string) => root.querySelector<T>(`.globe-nav__${name}`);
  const html = document.documentElement;
  const frame = root.closest<HTMLElement>('.site-shell__frame');
  const aside = frame?.querySelector<HTMLElement>('.site-sidebar') ?? null;
  const [dock, button, moon, globe, pins] = [
    part('dock'),
    part<HTMLButtonElement>('globe'),
    part('moon'),
    part('ball'),
    part('pins'),
  ];
  if (!frame || !dock || !button || !moon || !globe || !pins) return () => undefined;

  const desk = matchMedia('(min-width: 1024px)');
  const still = () => motionStill();
  const live = () => html.hasAttribute('data-globe');
  let open = false;
  let flip = false;
  /** Where it is large (on a desktop, always), and where a phone's is at rest. */
  let big: Ball = { x: 0, y: 0, rx: 1, ry: 1 };
  let home: Ball = { x: 0, y: 0, rx: 1, ry: 1 };
  let names: Name[] = [];
  let rows: Row[] = [];
  let stands: Stand[] = [];
  /** The name a hand or the keyboard is on. */
  let held: Name | undefined;
  /** The place pressed, until its page is here. */
  let headed: string | undefined;
  let ahead: Look | undefined;
  let pointer: Point | null = from?.pointer ?? null;

  /** How the ball of a phone goes, and where it is going: 0 is at rest, 1 is open. */
  let fly = from?.fly;
  let rests = from?.open ? 1 : 0;
  const wayAt = (at: number) => (fly ? mix(fly.from, fly.to, along(fly, at)) : rests);

  root.setAttribute('data-live', '');

  // ── The names ─────────────────────────────────────────────────────────────────────────────────────────────────

  function collect(): void {
    const all = desk.matches
      ? (aside?.querySelectorAll<HTMLElement>('.site-sidebar__list > li') ?? [])
      : pins!.querySelectorAll<HTMLElement>('.globe-nav__pin');
    const had = new Map(names.map((name) => [name.el, name]));
    names = Array.from(all, (el) => {
      const id = el.dataset.place ?? '';
      const row = Number.parseFloat(el.style.getPropertyValue('--y')) || 0;
      const old = had.get(el);
      return {
        ...{ id, el, row, set: old?.row === row, move: old?.move, way: old?.way ?? from?.words.get(id) },
        link: el.matches('a') ? el : el.querySelector<HTMLElement>('.site-sidebar__link'),
        label: el.querySelector<HTMLElement>('.globe-nav__pin-name, .site-sidebar__label'),
      };
    });
    const type = names.length
      ? Number.parseFloat(getComputedStyle(names.at(-1)!.link ?? names.at(-1)!.el).fontSize)
      : 0;
    rows = names.map((name) => {
      const { el, link, label } = name;
      if (!link) return { room: el.firstElementChild ? 0.8 : 0.42 };
      const word = label?.textContent ?? '';
      // Only the page knows how wide another script is: the reader's machine has the letters.
      name.tall = /[^\0-\u024f]/.test(word);
      const real = name.tall && type ? label!.offsetWidth / type / (isHere(name) ? 1.06 : 1) : 0;
      return { room: 1, wide: real || wide(word) };
    });
  }
  const isHere = (name: Name) => name.link?.getAttribute('aria-current') === 'page';
  const here = () => names.findIndex((name) => (headed ? name.id === headed : isHere(name)));

  /** Where they stand. A finger has the names on a desktop make room for it: it hides the one it is on. */
  let finger = false;
  let lens: number | null = null;
  function stand(last = 0, start = 0): void {
    const at = here();
    lens = finger && held ? names.indexOf(held) : null;
    stands = desk.matches
      ? column(rows, at < 0 ? null : at, lens)
      : crown(
          rows.map((row) => row.wide!),
          at < 0 ? null : at,
        );
    stands.forEach(({ at: [, y], size }, i) => {
      const { label, link } = names[i]!;
      if (!label || !link) return;
      const s = size / TYPE[desk.matches ? 'column' : 'crown'];
      if (desk.matches) word(names[i]!, [y, s], last, start);
      else set(label, '--s', s.toFixed(4));
    });
    names.forEach((name, i) => {
      name.el.toggleAttribute('data-named', name === held);
      // The place that is pressed is the one on screen at once.
      if (headed && at >= 0 && (i === at || isHere(name))) name.el.dataset.headed = i === at ? 'to' : 'from';
      else delete name.el.dataset.headed;
    });
    root.toggleAttribute('data-held', Boolean(held) && finger);
  }
  /** Takes a desktop's word to where it belongs, by the same clock as the light at its end: they leave together. */
  function word(name: Name, to: Word, last: number, start: number): void {
    const label = name.label!;
    const look = ([y, s]: Word) => `translateY(${((y - name.row) * big.ry).toFixed(1)}px) scale(${s.toFixed(4)})`;
    const same = name.way?.to.every((v, i) => Math.abs(v - to[i]!) < 1e-4);
    if (last && same && name.set) return;
    name.move?.cancel();
    name.move = undefined;
    name.set = true;
    label.style.transform = look(to);
    const way = (name.way = !last
      ? { from: to, to, start: 0, last: 0 }
      : same
        ? name.way!
        : { from: name.way ? wordAt(name.way, start) : to, to, start, last });
    if (!last || along(way, performance.now()) === 1) return;
    const move = (name.move = label.animate([{ transform: look(way.from) }, { transform: look(to) }], {
      duration: way.last,
      easing: CURVE,
      fill: 'backwards',
    }));
    move.startTime = way.start;
    move.onfinish = () => (name.move = undefined);
  }
  function set(el: HTMLElement, key: string, value: string): void {
    if (el.style.getPropertyValue(key) === value) return;
    if (value) el.style.setProperty(key, value);
    else el.style.removeProperty(key);
  }
  /** The name under a finger steps up over it, where it can be read. */
  function step(): void {
    names.forEach(({ label }, i) => {
      if (!label || desk.matches) return;
      const up = finger && pointer && names[i] === held;
      const [x, y] = stands[i]!.at;
      const reach = Math.max(60, wideOf(i) / 2 + 20);
      set(
        label,
        '--dx',
        up ? `${Math.max(reach, Math.min(html.clientWidth - reach, pointer![0])) - big.x - side(x) * big.rx}px` : '',
      );
      set(label, '--dy', up ? `${Math.min(big.y + y * big.ry, pointer![1] - 58) - big.y - y * big.ry}px` : '');
      if (up) set(label, '--s', '1');
    });
  }
  const side = (x: number) => (flip ? -x : x);
  /** How wide a name is at its largest, px. */
  const wideOf = (i: number) => (rows[i]?.wide ?? 0) * TYPE.crown * Math.min(big.rx, big.ry);

  // ── The light ─────────────────────────────────────────────────────────────────────────────────────────────────

  /** The places that have a limb, in the order of the limbs. */
  const lit = () => names.filter((name) => name.link).slice(0, MOST);
  const limbOf = (name: Name | undefined) => (name ? lit().indexOf(name) : -1);

  function picture(shape: Shape): Pose {
    const pose: Pose = new Float32Array(SIZE);
    const places = lit();
    const [at, over] = [limbOf(names[here()]), limbOf(held)];
    const knots =
      shape === 'seed' ? seed(places.length) : places.map((name) => stands[names.indexOf(name)]?.knot ?? [0, 0]);
    const heat = (i: number) => (i === over ? 1 : i === at ? 0.62 : over < 0 ? 0.12 : 0);
    const [bright, wild] = { column: [0.72, 0.5], crown: [0.7, 0.42], seed: [1, 0.32] }[shape] as [number, number];
    limbs(shape, knots).forEach((limb, n) => {
      const i = n < places.length ? n : MOST + n - places.length;
      const own = n < places.length;
      const there = own ? (over < 0 || i === over ? 1 : bright) : wild;
      pose.set([...limb, 1, !own ? 0 : shape === 'seed' ? (i === at ? 0.45 : 0.25) : heat(i), there], i * PER);
    });
    const [x, y] = coreOf(shape);
    const { rx, ry } = shape === 'seed' ? home : big;
    const thread = Math.min(rx, ry);
    const ball: Record<(typeof PARTS)[number], number> = {
      ...{ rx, ry, x, y },
      // It swells for a hand on the bare glass, which can press it.
      ...{
        core: ready ? 0.18 : 0.16,
        fat: Math.max(1.15, (thread / 340) * 1.55),
        weave: 1,
        twigs: 1,
      },
      ...{ halo: 30, disc: 0, up: 0, grown: 0 },
      pull: over < 0 ? 1 : 0.35,
      ...(shape === 'crown' && { core: 0.155, fat: Math.max(0.9, (thread / 186) * 1.1), halo: 20, up: 1 }),
      ...(shape === 'seed' && { core: 0.24, fat: 0.62, weave: 0.55, twigs: 0, halo: 9, disc: 1 }),
    };
    pose.set(
      PARTS.map((name) => ball[name]),
      BALL,
    );
    for (let i = 0; i < MOST; i++) {
      const n = places[i] ? names.indexOf(places[i]) : -1;
      const { at: name, size } = stands[n] ?? { at: [0, 9], size: 0 };
      const half = ((rows[n]?.wide ?? 0) * size) / 2;
      const square = thread / ry;
      pose.set(
        n < 0 || shape === 'seed'
          ? [0, 9, 0, 0]
          : [
              shape === 'column' ? name[0] + half : name[0],
              name[1],
              (half * thread) / rx,
              size * (names[n]!.tall ? 0.62 : 0.4) * square,
            ],
        NAMES + i * 4,
      );
      // Only the great tree has small ones.
      pose[NAMES + (MOST + i) * 4 + 1] = 9;
    }
    return pose;
  }
  /** How it is `way` of the way out, from 0 to 1. */
  function pose(way: number): Pose {
    if (desk.matches) return picture('column');
    if (way === 1) return picture('crown');
    const [a, b] = [picture('seed'), picture('crown')];
    return way ? a.map((v, i) => mix(v, b[i]!, way)) : a;
  }
  /** Tells the light where all of it goes, `start` on this page's clock. */
  function go(last: number, start: number, guess?: number): void {
    const { timeOrigin } = performance;
    // Its light is the great one's while that is out.
    if (canDraw() && !(desk.matches && great?.out))
      tell({
        to: 'go',
        pose: pose(rests),
        at: timeOrigin + start,
        last,
        guess: guess && timeOrigin + guess,
      });
  }
  /** The names and the light, where a hand has them. */
  let stood = -1;
  function place(last = HAND_MS): void {
    const run = (lead: number) => {
      if (stop.signal.aborted) return;
      const start = performance.now() + lead;
      stood = here();
      stand(last, start);
      step();
      go(last, start);
      colour();
    };
    // Words that move leave with the light at their ends, so both are told in a frame's own time: a page that is busy may
    // not come to a frame for long, and the light would be there alone.
    if (last && desk.matches && (finger || lens !== null || stood !== here())) requestAnimationFrame(() => run(LEAD));
    else run(0);
  }

  let shown = '';
  const lookOf = (name: Name | undefined) =>
    name?.link instanceof HTMLAnchorElement ? setOf(new URL(name.link.href).pathname) : undefined;
  function colour(soft = true): void {
    if (!canDraw()) return;
    const at = limbOf(held);
    const set = lookOf(held);
    const key = [ahead, at, set, names.length].join();
    if (soft && key === shown) return;
    shown = key;
    const ink = lightInks(ahead, lit().length, at < 0 || !set ? undefined : { at, set });
    tell({ to: 'ink', ink, soft });
  }
  const strike = (name: Name | undefined) => {
    const limb = limbOf(name);
    if (limb >= 0 && canDraw() && !still()) tell({ to: 'strike', limb, at: clock() });
  };

  /**
   * The canvas `name`: in this page, as large as the stylesheet has it. How many px it has is said once: a browser shows a
   * canvas that gets another number of them without its picture, or with a wrong one, for a frame or more. `anew` where
   * nobody sees that.
   */
  function pane(name: Pane, anew = false): void {
    if (!canDraw() || (name === 'wide' && desk.matches)) return;
    const old = canvases[name];
    const canvas = old ?? document.createElement('canvas');
    if (!old) {
      canvas.className = `globe-nav__water globe-nav__water--${name}`;
      canvas.setAttribute('aria-hidden', 'true');
      canvases[name] = canvas;
    }
    if (canvas.parentElement !== globe) put(globe!, canvas);
    const { offsetLeft: x, offsetTop: y, offsetWidth: w, offsetHeight: h } = canvas;
    if (!w || !h) return;
    const start = flip ? globe!.offsetWidth - x - w : x;
    const part: Part = [start / big.rx - 1, y / big.ry - 1, (start + w) / big.rx - 1, (y + h) / big.ry - 1];
    // The one of the small ball is as sharp as that ball is, and is seen large only until the other one is there.
    const small = desk.matches || name === 'wide' ? 1 : (home.rx / big.rx) * 1.35;
    const [width, height] = [w * small, small === 1 ? h : h * (home.ry / big.ry) * 1.35];
    const sharp = small === 1 ? Math.min(devicePixelRatio, 3) : Math.min(3, Math.max(devicePixelRatio, 300 / width));
    const ratio = Math.min(sharp, Math.sqrt(MOST_PX[name] / (width * height)));
    const size: [number, number] = [Math.round(width * ratio), Math.round(height * ratio)];
    const had = sizes[name];
    const off = old ? undefined : canvas.transferControlToOffscreen();
    if (had && !anew) {
      const by = size.map((px, i) => px / had[i]!);
      if (Math.max(...by, ...by.map((v) => 1 / v)) > COARSE) renew(300);
      return tell({ to: 'pane', name, part });
    }
    sizes[name] = size;
    sizedFor = desk.matches;
    tell({ to: 'pane', name, canvas: off, part, size }, off ? [off] : []);
  }
  let again: ReturnType<typeof setTimeout> | undefined;
  /** New canvases for a window that is quite another, once it is left alone. The still picture stands in for them. */
  function renew(after: number): void {
    clearTimeout(again);
    const run = () => {
      if (stop.signal.aborted) return;
      dark();
      for (const name of ['wide', 'rest'] as const) pane(name, true);
    };
    if (after) again = setTimeout(run, after);
    else run();
  }

  /** The canvas that has its picture, if the light has said so. */
  let has: Pane | undefined;
  listen((said) => {
    great?.heard(said);
    if (desk.matches && said === 'wide') return;
    if (said === 'none')
      for (const name of ['rest', 'wide'] as const) {
        canvases[name]?.remove();
        delete canvases[name];
      }
    if (said === 'lost' || said === 'none') return dark();
    has = said;
    show();
  });
  /** The still picture is there again, at once. */
  function dark(): void {
    has = undefined;
    for (const name of ['data-globe', 'data-globe-wide']) html.removeAttribute(name);
    draw();
  }
  /** The light takes over from the still picture; not while the ball is on its way, when the eye is on it. */
  function show(): void {
    if ((move && !live()) || has !== (open ? 'wide' : 'rest')) return;
    html.toggleAttribute('data-globe', true);
    swap(open);
  }
  /** One canvas comes over the other, which is emptied once nothing of it is seen. */
  function swap(large: boolean): void {
    if ((large && desk.matches) || html.hasAttribute('data-globe-wide') === large) return;
    html.toggleAttribute('data-globe-wide', large);
    setTimeout(() => {
      if (html.hasAttribute('data-globe-wide') === large) tell({ to: 'clear', name: large ? 'rest' : 'wide' });
    }, 240);
  }
  function box(name: 'still' | 'moon'): Element {
    const el = document.createElement('div');
    el.className = `globe-nav__${name}`;
    el.ariaHidden = 'true';
    pins!.before(el);
    return el;
  }
  /**
   * The still pictures a page came without, where there is no light or not yet: a phone's open ball, with the small one's
   * under it to grow from, and those of a page React drew in the browser.
   */
  function draw(): void {
    if (live()) return;
    const inside = (name: 'still' | 'moon') => globe!.querySelector(`:scope > .globe-nav__${name}`) ?? box(name);
    const want: [Element | null, Shape][] = desk.matches
      ? [[aside!.querySelector('.globe-nav__still'), 'column']]
      : [
          [moon!, 'seed'],
          [inside('moon'), 'seed'],
          [inside('still'), 'crown'],
        ];
    const bare = want.filter(([el, shape]) => el && !el.querySelector(`[data-shape="${shape}"]`));
    if (!bare.length) return;
    void import('./globe/still').then(
      (drawn) => {
        for (const [el, shape] of bare) {
          if (el!.querySelector(`[data-shape="${shape}"]`)) continue;
          const places = lit();
          const knots =
            shape === 'seed' ? seed(places.length) : places.map((name) => stands[names.indexOf(name)]!.knot);
          el!.insertAdjacentHTML('beforeend', drawn.still(shape, knots, limbOf(names[here()])));
          // In the ball it is drawn as tall as that is, as the light is.
          if (el!.parentElement === globe) el!.firstElementChild!.setAttribute('preserveAspectRatio', 'none');
        }
        // One that did not come, or that a document on its way out cut short: the names stand without a picture.
      },
      () => undefined,
    );
  }

  // ── Out and home ──────────────────────────────────────────────────────────────────────────────────────────────

  /**
   * Reads the page: where the stylesheet has put the globe, small and large. And again before a phone's is opened: what is
   * fixed stands lower for a moment while a page slides in from the side, and no event tells when that is over.
   */
  function measure(): void {
    flip = html.dir === 'rtl';
    const { offsetWidth: w, offsetHeight: h } = globe!;
    const box = moon!.getBoundingClientRect();
    if (desk.matches) {
      const at = globe!.getBoundingClientRect();
      big = { x: at.left + at.width / 2, y: at.top + at.height / 2, rx: w / 2, ry: h / 2 };
      globe!.style.removeProperty('transform');
      return;
    }
    // Fixed, and moved by nothing but its own transform: where it is laid out is where it is open.
    big = { x: globe!.offsetLeft + w / 2, y: globe!.offsetTop + h / 2, rx: w / 2, ry: h / 2 };
    home = { x: box.left + box.width / 2, y: box.top + box.height / 2, rx: box.width / 2, ry: box.height / 2 };
    if (!open) globe!.style.transform = at(rests);
  }
  /** The one transform that carries the light and the names. */
  function at(way: number): string {
    const [x, y] = [mix(home.x - big.x, 0, way), mix(home.y - big.y, 0, way)];
    return `matrix(${mix(home.rx / big.rx, 1, way)}, 0, 0, ${mix(home.ry / big.ry, 1, way)}, ${x}, ${y})`;
  }

  /** How far out a finger has it. */
  let drawnUp = 0;
  let small: ReturnType<typeof setTimeout> | undefined;
  let move: Animation | undefined;
  /**
   * Goes to `way` from wherever it is, or is there (`last` 0), and the light with it. What the page has changed is laid out
   * first, so that the start is one the compositor can keep: from then on nothing on this thread holds it up.
   *
   * Nobody knows how long the frame it sets off in takes: a phone's page is slow to be painted, and one that has only just
   * come slower. A ball that was given a time would be seen first half way there. It starts two frames after the browser
   * shows it.
   *
   * On the way out the tree opens at once and quicker than its ball: the small one's white core would be a flash at half the
   * size. On the way home it has to stay as long as the ball does, so it is told when that left, and has a guess on the late
   * side until then.
   */
  function carry(way: number, last: number): void {
    if (last) void getComputedStyle(globe!).opacity;
    const start = performance.now() + LEAD;
    const from = wayAt(start);
    rests = way;
    fly = last ? { from, to: way, start, last } : undefined;
    launch();
    const mine = move;
    if (!mine) return go(last, start);
    const guess = start + WORD;
    if (way) go(HAND_MS, performance.now());
    else go(last, guess);
    mine.ready.then(
      () => {
        if (move !== mine || !fly || mine.startTime === null) return;
        fly.start = Number(mine.startTime) + LEAD;
        if (way) return;
        go(last, fly.start, guess);
        restSoon();
      },
      () => undefined,
    );
  }
  /** Sets it off, or lets it go on from where it was on the page before. */
  function launch(since?: number): void {
    move?.cancel();
    move = undefined;
    globe!.style.transform = at(rests);
    if (!fly) return;
    move = globe!.animate([{ transform: at(fly.from) }, { transform: at(fly.to) }], {
      duration: fly.last,
      delay: since ? 0 : LEAD,
      easing: CURVE,
      fill: 'backwards',
    });
    if (since) move.startTime = since;
    move.onfinish = () => {
      fly = move = undefined;
      root.removeAttribute('data-homing');
      measure();
      show();
    };
  }
  /** The small ball's canvas takes over when it is nearly that small. */
  function restSoon(): void {
    clearTimeout(small);
    const left = fly ? fly.start + fly.last * 0.45 - performance.now() : 0;
    small = setTimeout(() => canDraw() && tell({ to: 'on', name: 'rest' }), Math.max(0, left));
  }

  /**
   * The page behind an open globe. A press lands on the veil and Tab goes round the globe (keys.ts), so what is left is to
   * tell a screen reader. `inert` would say all three, and styles every element of the page again in the frame the ball
   * sets off in: 24 to 36 ms on the home page, against 0.3.
   */
  function behind(value: boolean): void {
    for (const el of frame!.parentElement!.querySelectorAll('.site-main, .site-margin, .lq-bar'))
      el.ariaHidden = value ? 'true' : null;
  }

  function setOpen(value: boolean, last = still() ? 0 : value ? OPEN : CLOSE, focus = true): void {
    if (value === open || (value && desk.matches)) return;
    if (value && !fly && !drawnUp) measure();
    open = value;
    drawnUp = 0;
    held = undefined;
    clearTimeout(small);
    has = undefined;
    root.toggleAttribute('data-open', value);
    root.toggleAttribute('data-homing', !value && last > 0);
    html.toggleAttribute('data-globe-out', value);
    button!.setAttribute('aria-expanded', String(value));
    button!.setAttribute('aria-label', value ? (button!.dataset.close ?? shut) : shut);
    pins!.inert = !value;
    const bar = part('bar');
    if (bar) bar.inert = !value;
    behind(value);
    button!.style.removeProperty('--sign');
    if (value) {
      if (canDraw()) tell({ to: 'on', name: 'wide' });
      draw();
    }
    stand();
    step();
    colour();
    carry(value ? 1 : 0, last);
    if (!value && !last) restSoon();
    if (!focus) return;
    // Someone who opened it by hand is not shown where the keyboard is.
    const how: FocusOptions = { preventScroll: true, ...(byHand && { focusVisible: false }) };
    if (value) names[here()]?.link?.focus(how);
    else if (root.contains(document.activeElement)) button!.focus(how);
  }
  const shut = button.getAttribute('aria-label') ?? '';

  // ── As large as a desktop's window ────────────────────────────────────────────────────────────────────────────

  /** The hand is on the bare glass. */
  let ready = false;
  const stem: Stem = {
    ...{ button, dock, column: aside! },
    places: () =>
      lit().map(({ id, link, label }): Place => ({
        id,
        link: link!,
        label: label!,
      })),
    ball() {
      measure();
      return big;
    },
    pose() {
      ready = false;
      stood = here();
      stand();
      return picture('column');
    },
    hold(at) {
      held = at < 0 ? undefined : lit()[at];
      colour();
    },
    strike: (limb) => canDraw() && !still() && tell({ to: 'strike', limb, at: clock() }),
    head,
    behind,
    back: () => place(0),
  };
  /** Asks for it, on the first sign of a hand. */
  function bring(): Promise<Great> {
    bringing ??= import('./great/great').then(
      (made) => (great = new made.Great(stem)),
      (error) => {
        bringing = undefined;
        throw error;
      },
    );
    return bringing;
  }
  const near = () => void (desk.matches && !great && orFallback(bring, null, { source: 'planet:great' }));
  function grow(): void {
    // It did not come: every place has a page too.
    bring().then(
      (one) => (stop.signal.aborted ? undefined : one.show(byHand)),
      () => location.assign('/sections'),
    );
  }

  // ── Hands ─────────────────────────────────────────────────────────────────────────────────────────────────────

  let byHand = false;
  on(window, 'pointerdown', () => (byHand = true), { capture: true, passive: true });
  on(window, 'keydown', () => (byHand = false), { capture: true, passive: true });

  let press: { id: number; x: number; y: number; kind: DockGestureKind } | null = null;
  const track = new VelocityTracker();
  let dragging = false;

  const inBall = (x: number, y: number): Point => [side((x - big.x) / big.rx), (y - big.y) / big.ry];
  function hold(name: Name | undefined): void {
    if (name === held) return;
    held = name;
    place();
  }
  /** Takes the hand to a point of the window, or away. */
  function point(x: number, y: number, target?: Element | null): void {
    const [bx, by] = inBall(x, y);
    const inside = Math.hypot(bx, by) < 1.02;
    pointer = inside || open ? [x, y] : null;
    let name: Name | undefined;
    if (desk.matches) {
      const row = target?.closest('.site-sidebar__list > li');
      const stays = finger && held && Math.abs(by - stands[names.indexOf(held)]!.y) * big.ry < FINGER;
      name = stays ? held : names.find((n) => n.el === row && n.link);
    } else if (open && inside) {
      // The nearest on its side: between two there is no place that is nobody's.
      let near = 0.2;
      stands.forEach((s, i) => {
        const d = Math.abs(by - s.y);
        if (Math.sign(bx) === Math.sign(s.at[0]) && d < near) [name, near] = [names[i], d];
      });
    }
    const bare = desk.matches && inside && !name;
    if (inside) near();
    if (bare !== ready) {
      ready = bare;
      if (name === held) place();
    }
    hold(name);
    step();
    if (canDraw() && !still()) tell({ to: 'hand', x: bx, y: by, want: inside && !name ? 1 : 0 });
  }
  function away(): void {
    if (!pointer && !held && !ready) return;
    pointer = null;
    finger = false;
    const was = ready;
    ready = false;
    if (was && !held) place();
    hold(undefined);
    if (canDraw()) tell({ to: 'hand', want: 0 });
  }

  let next: PointerEvent | null = null;
  on<PointerEvent>(
    window,
    'pointermove',
    (event) => {
      if (press && event.pointerId === press.id) return dragged(event);
      if (event.pointerType === 'touch' && !finger) return;
      if (desk.matches ? great?.out : !open) return;
      // Once a frame is as often as it is seen.
      if (!next)
        requestAnimationFrame(() => {
          const { clientX, clientY } = next!;
          // What a finger lands on goes on being its target.
          const target = finger ? document.elementFromPoint(clientX, clientY) : (next!.target as Element);
          next = null;
          if (stop.signal.aborted) return;
          const [bx, by] = inBall(clientX, clientY);
          if (Math.hypot(bx, by) < 1.02) point(clientX, clientY, target);
          else away();
        });
      next = event;
    },
    { passive: true },
  );
  on(html, 'pointerleave', () => great?.out || away());
  on(button, 'pointerdown', near);
  on(button, 'focus', near);
  // A finger has no way to point first: the names make room for it as it lands, and it can go on along them and let go on
  // another. The rows are lower than a finger is wide where the window is, and this is what makes up for it.
  if (aside) {
    let first: Name | undefined;
    on<PointerEvent>(aside, 'pointerdown', (event) => {
      if (event.pointerType !== 'touch' || !desk.matches) return;
      finger = true;
      point(event.clientX, event.clientY, event.target as Element);
      first = held;
    });
    const up = ({ type }: PointerEvent) => {
      if (!finger || press) return;
      if (type === 'pointerup' && first && held && held !== first) held.link?.click();
      first = undefined;
      setTimeout(() => headed || stop.signal.aborted || away(), 260);
    };
    on(window, 'pointerup', up);
    on(window, 'pointercancel', up);
  }

  on<PointerEvent>(root, 'pointerdown', (event) => {
    if (event.button !== 0 || desk.matches) return;
    const target = event.target as Element;
    if (open ? !pins.contains(target) : !dock.contains(target)) return;
    press = { id: event.pointerId, x: event.clientX, y: event.clientY, kind: 'pending' };
    finger = event.pointerType !== 'mouse';
    track.reset(event.clientX, event.clientY, event.timeStamp);
    if (open) point(event.clientX, event.clientY);
    else if (!fly) measure();
  });
  const peek = (way: string) => root.querySelector<HTMLElement>(`.globe-nav__peek > [data-side="${way}"]`);
  function dragged(event: PointerEvent): void {
    const [dx, dy] = [event.clientX - press!.x, event.clientY - press!.y];
    track.add(event.clientX, event.clientY, event.timeStamp);
    if (press!.kind === 'pending') press!.kind = open ? 'pull' : classifyDockGesture(dx, dy);
    if (press!.kind === 'pull') {
      if (open) point(event.clientX, event.clientY);
      else if (dy < -TRAVEL) setOpen(true);
      else if (!still()) {
        // It comes along under the finger, both ways.
        drawnUp = Math.max(0, -dy / TRAVEL) * DRAWN;
        root.toggleAttribute('data-homing', true);
        button!.style.setProperty('--sign', `${Math.max(0, 1 - drawnUp * 9).toFixed(2)}`);
        draw();
        carry(drawnUp, 0);
      }
    } else if (press!.kind === 'swipe') {
      const way = dx < 0 === !flip ? 'next' : 'prev';
      if (Math.abs(dx) > 16 && peek(way)) root.dataset.swipe = way;
      else delete root.dataset.swipe;
    }
  }
  const release = (event: PointerEvent) => {
    if (!press || event.pointerId !== press.id) return;
    const { kind, x, y } = press;
    press = null;
    // The click that follows a drag is not a press.
    dragging = kind !== 'pending';
    if (dragging) setTimeout(() => (dragging = false), 0);
    delete root.dataset.swipe;
    const { vx, vy } = track.velocity(event.timeStamp);
    const let_ = event.type === 'pointerup';
    if (kind === 'swipe' && let_) {
      const step = swipeStep(event.clientX - x, vx, flip);
      if (step) peek(step > 0 ? 'next' : 'prev')?.click();
    } else if (kind === 'pull' && !open) {
      if (let_ && pullOpens(event.clientY - y, vy, TRAVEL)) setOpen(true);
      else fall();
    } else if (open && let_ && kind === 'pull' && held) held.link?.click();
    else if (open && (kind === 'pull' || !let_ || !held)) away();
  };
  /** It was drawn up and let go, and falls back. */
  function fall(): void {
    if (!drawnUp) return root.removeAttribute('data-homing');
    drawnUp = 0;
    button!.style.removeProperty('--sign');
    carry(0, CLOSE);
  }
  on(window, 'pointerup', release);
  on(window, 'pointercancel', release);
  on<DragEvent>(root, 'dragstart', (event) => event.preventDefault());

  on<MouseEvent>(
    window,
    'click',
    (event) => {
      if (!(event.target instanceof Element)) return;
      if (dragging && event.isTrusted && root.contains(event.target)) {
        event.preventDefault();
        event.stopPropagation();
      } else if (button.contains(event.target)) {
        if (desk.matches) grow();
        else setOpen(!open);
      } else if (event.target.closest('.globe-nav__veil')) setOpen(false);
    },
    { capture: true },
  );
  on<MouseEvent>(document, 'click', (event) => {
    const target = event.target as Element;
    if (open && target.closest?.('.globe-nav__bar-item')) return setOpen(false);
    const link = target.closest?.<HTMLElement>('.site-sidebar__link, .globe-nav__pin');
    const name = link && names.find((n) => n.link === link);
    if (!name || event.metaKey || event.ctrlKey || event.shiftKey || event.button !== 0) return;
    strike(name);
    if (isHere(name)) return setOpen(false);
    head(name.id, lookOf(name));
  });

  let back: ReturnType<typeof setTimeout> | undefined;
  /** The next page is on its way. Should it not come, the place on screen is again the one that is. */
  function head(id: string | undefined, set?: Look): void {
    headed = id;
    ahead = set ?? ahead;
    clearTimeout(back);
    if (id || set)
      back = setTimeout(() => {
        headed = ahead = undefined;
        if (!stop.signal.aborted) place();
      }, 9000);
    place();
  }
  // Every way to another page, Back too: the ball takes that page's colour while this one leaves.
  on<CustomEvent<{ url: string }>>(document, 'rmh:go', ({ detail }) => {
    const { pathname } = new URL(detail.url);
    const to = names.find((n) => n.link instanceof HTMLAnchorElement && new URL(n.link.href).pathname === pathname);
    ahead = setOf(pathname);
    head(to?.id, ahead);
  });
  // Back on this one before the next was there.
  on(document, 'rmh:page', () => {
    if (!headed && !ahead) return;
    headed = ahead = undefined;
    place();
  });

  // The keyboard's place, as a hand's.
  const focused = (event: FocusEvent) => {
    const link = event.target as HTMLElement;
    if (event.type === 'focusin' && link.matches(':focus-visible')) hold(names.find((n) => n.link === link));
    else if (!pointer) hold(undefined);
  };
  for (const box of [aside, pins])
    if (box) for (const type of ['focusin', 'focusout']) on<FocusEvent>(box, type, focused);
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

  function all(last = 0): void {
    if (open && desk.matches) setOpen(false, 0);
    was = size();
    collect();
    measure();
    if (canDraw()) {
      tell({ to: 'still', on: still() });
      if (canvases.rest && desk.matches !== sizedFor) {
        // The open ball of a phone and the great one have one place with the light, and each its own canvas.
        great?.drop(true);
        canvases.wide?.remove();
        delete canvases.wide;
        delete sizes.wide;
        renew(0);
      } else for (const name of ['wide', 'rest'] as const) pane(name);
      if (!open && !fly) tell({ to: 'on', name: 'rest' });
    }
    const start = performance.now();
    stood = here();
    stand(last, start);
    step();
    go(fly ? Math.max(1, fly.start + fly.last - start) : last, start);
    colour(last > 0 || live());
    if (!live()) idle(draw);
  }
  const idle = (run: () => void) => {
    const later = () => stop.signal.aborted || run();
    if ('requestIdleCallback' in window) requestIdleCallback(later, { timeout: 1500 });
    else setTimeout(later, 300);
  };
  // Not the window's own: a phone's is wider for a moment while a page that slides in is wider.
  const size = () => [html.clientWidth, html.clientHeight, globe.offsetWidth, globe.offsetHeight].join();
  let was = '';
  /** Only a size that is another one counts: pages tell of a new size when they come, and while the ball is on its way. */
  const resized = () => (size() !== was ? all() : undefined);
  const boxes = new ResizeObserver(resized);
  boxes.observe(frame);
  boxes.observe(globe);
  on(window, 'resize', resized);
  const changes = new MutationObserver((records) => {
    // The rows may have another place too: there is more room for the one of the page on screen.
    collect();
    if (records.some((r) => r.type === 'attributes')) {
      headed = ahead = undefined;
      if (open) setOpen(false);
      great?.arrive();
    }
    place();
  });
  for (const box of [aside, pins])
    if (box)
      changes.observe(box, { subtree: true, childList: true, attributes: true, attributeFilter: ['aria-current'] });
  // Other colours are only that, also while the ball is on its way. Another direction, or the Still setting, is more.
  const way = () => html.dir + still();
  let ways = way();
  const looks = new MutationObserver(() => {
    forgetInks();
    shown = '';
    if (way() === ways) return colour();
    ways = way();
    all();
  });
  looks.observe(html, {
    attributes: true,
    attributeFilter: ['class', 'data-theme', 'data-user-theme', 'data-jelly-motion', 'dir'],
  });
  on<PageTransitionEvent>(window, 'pageshow', (event) => {
    if (!event.persisted) return;
    headed = ahead = undefined;
    setOpen(false, 0);
    great?.drop();
    all();
  });
  // Under a page that scrolls the small ball holds its light, and so does a desktop's where frames are dear, and any ball
  // under a dialog: the frames are theirs.
  let holds: ReturnType<typeof setTimeout> | undefined;
  let covered = false;
  const rest = () =>
    canDraw() && tell({ to: 'hold', on: covered || (holds !== undefined && (desk.matches ? 'slow' : true)) });
  const shell = root.closest('.site-shell');
  const covers = new MutationObserver(() => {
    covered = shell!.ariaHidden === 'true' && Boolean(document.querySelector('[role="dialog"][data-state="open"]'));
    rest();
  });
  if (shell) covers.observe(shell, { attributes: true, attributeFilter: ['aria-hidden'] });
  on(
    window,
    'scroll',
    () => {
      if (!canDraw()) return;
      const first = !holds;
      clearTimeout(holds);
      holds = setTimeout(() => {
        holds = undefined;
        rest();
      }, 160);
      if (first) rest();
    },
    { passive: true },
  );
  // Out of the window (a page may put the shell's column away) nothing is drawn.
  const sight = new IntersectionObserver((seen) => {
    if (canDraw()) tell({ to: 'hide', on: document.hidden || !seen.at(-1)!.isIntersecting });
  });

  collect();
  forgetInks();
  if (from?.open && !desk.matches) {
    // The page came while the ball was out: it closes over it.
    measure();
    const way = wayAt(performance.now());
    // Its names and strokes have been out all along, and are asked for as such: then they can go home with it.
    root.setAttribute('data-was', '');
    setOpen(true, 0, false);
    if (way < 1) carry(way, 0);
    all(HAND_MS);
    void getComputedStyle(pins).opacity;
    void getComputedStyle(button, '::before').transform;
    root.removeAttribute('data-was');
    // Once the page is on screen. Before that its first layout would keep the ball waiting, and the light would go alone.
    const home = () => stop.signal.aborted || (open && setOpen(false, undefined, false));
    requestAnimationFrame(() => requestAnimationFrame(home));
  } else {
    // It may be on its way home still.
    if (desk.matches || !fly || along(fly, performance.now()) === 1) fly = undefined;
    all(from ? HAND_MS : 0);
    if (fly) {
      root.setAttribute('data-homing', '');
      launch(fly.start);
      restSoon();
    }
  }
  if (pointer && desk.matches) point(...pointer, document.elementFromPoint(...pointer));
  const watch = () => {
    sight.disconnect();
    sight.observe(desk.matches ? globe : moon);
  };
  watch();
  // A window that was drawn wider or narrower has the other globe.
  desk.addEventListener('change', watch, { signal: stop.signal });
  if (great) great.bind(stem);
  else if (bringing)
    void orFallback(bringing, null, { source: 'planet:great' }).then((one) => stop.signal.aborted || one?.bind(stem));
  // The page came while the great globe was out: it goes home to this one.
  if (great?.out) great.arrive();

  return (over = false) => {
    const words = new Map(names.flatMap(({ id, way }) => (id && way ? [[id, way] as const] : [])));
    const hand: Hand = { open, pointer, fly, words };
    for (const timer of [small, holds, back, again]) clearTimeout(timer);
    if (open && !over) setOpen(false, 0);
    stop.abort();
    for (const one of [move, ...names.map((name) => name.move)]) one?.cancel();
    // This page may be shown again, and is read then as it was sent.
    button.setAttribute('aria-expanded', 'false');
    button.setAttribute('aria-label', shut);
    button.style.removeProperty('--sign');
    for (const box of [pins, part('bar')]) if (box) box.inert = true;
    for (const observer of [boxes, changes, looks, sight, covers]) observer.disconnect();
    for (const name of ['data-live', 'data-open', 'data-swipe', 'data-held', 'data-homing']) root.removeAttribute(name);
    if (!over) great?.drop();
    if (!great?.out) html.removeAttribute('data-globe-out');
    behind(false);
    if (canDraw()) tell({ to: 'hold', on: false });
    // The pictures wait beside the page until the next one has its globe.
    for (const canvas of Object.values(canvases)) put(html, canvas);
    if (over) return hand;
    html.removeAttribute('data-globe-wide');
    for (const canvas of Object.values(canvases)) canvas.remove();
    return undefined;
  };
}
