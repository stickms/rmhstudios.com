/**
 * THE NEBULA (components/explore/nebula/ExploreNebula.tsx): Explore's landing view drawn as a region of space. Every kind
 * of place on the site is a planet (a hub of `lib/explore-index.ts`), the things in it are moons on orbits around it,
 * and filaments of light tie the planets together, over a field of stars and a nebula's gas. Hand-written 2D canvas,
 * no library, loaded off the critical path (`./ref.ts`).
 *
 * The links are the map (one per planet and moon, in reading order, placed by CSS at the layout's seats). The canvas
 * draws under them, and every frame writes each link's offset from its seat (`translate`), so a moon and its link are
 * one thing wherever it has moved to. A link is a real link: the keyboard and a screen reader get the whole map as a
 * list, and with no script the links sit at their seats over a still gradient.
 *
 * What moves it:
 *  - the opening, a SUPERNOVA with weight (owner, 2026-12-14: "make the supernova have 'weight' actually make it
 *    fully immersive"): first the GATHER, the core drawing the sky's light in while the camera trembles and leans in;
 *    then the BLAST, a flash over the whole sky (behind the page's head and the stem too), a camera kick that rings
 *    down, a shock front crossing the sky and shoving the stars it passes, debris thrown from the core and slowed by
 *    the gas as it cools from cream to lilac, the painted sky blown out from the core, and every planet and moon thrown
 *    out as the front reaches its seat, overshooting and settling back on a damped spring; the head and the controls
 *    take the shove too (nebula.css `xn-shove`). 2.6s, times the tempo;
 *  - the closing, a BLACK HOLE: on a navigation away the whole map spirals into the centre, faster as it falls, past
 *    an accretion ring of light, the stars stream in, and a horizon of black grows over it (520ms, times the tempo,
 *    `collapse()`; the page holds the navigation that long, `ExploreNebula`);
 *  - the moons orbit their planets, each at its own speed, and a lit planet's moons stop so they are easy to pick;
 *  - the pointer: the layers part in parallax around it (the stars most, the planets least) and the moons near it
 *    lean away from it;
 *  - the page scrolling: as the stage leaves the top of the window the camera falls into it (zoom) and the stars
 *    stream past.
 *
 * The sky is the frame's full width and runs from its top to the stage's foot, so the first screen of Explore is all
 * sky (owner, 2026-12-14: "more of a full-screen experience, stretching to the far ends of the screen"); the map keeps
 * to the stage, inside it.
 *
 * COST: one 2D canvas the sky's size at most 1.5x DPR (for a 1280x900 window about the pixels the stage alone had at
 * 2x), a nebula pre-drawn once per size at a quarter of it, 260 stars, 8 planets, at most 144 moons and their links. A frame is one image, ~260 rects, ~170 line
 * segments, ~160 arcs for the moons, ~150 `translate` writes (compositor-only, no layout), and the planets: 130 points
 * each plus 64 on a ring, ~1,250 small arcs filled in about 40 paths (four depth bands per planet) over 16 glows;
 * measured against the earlier shaded planets in the same harness (dev build, headless Chromium with software
 * rendering, pointer driving every frame), the two cost the same within noise, about 9ms of script a frame there.
 * The opening adds, for its 2.6s only, 220 debris strokes in four paths, five gradients and one full-sky fill.
 * The loop runs every frame while the opening, the closing or the pointer is moving something (IDLE-AT-REST), and
 * between those the orbits turn on a 30 Hz tick that stops when
 * the stage is off screen, the tab is hidden or unfocused, or motion is Still (IDLE-WHEN-UNSEEN;
 * lib/__tests__/raf-loop-allowlist.test.ts). Under Still, under OS reduced motion and on a low-end device there is no
 * opening, no closing, no orbit and no parallax: one still picture, drawn again only on a resize or when a planet is lit.
 */
import { clamp01 } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';
import { TALL_H, WIDE_H, type ExploreIndexModel, type HubId } from '@/lib/explore-index';

type Rgb = readonly [number, number, number];

/**
 * Each planet's colour: pastels, as if mixed with white on a palette (the owner, 2026-12-14: "more pastel and i want an
 * oil paint feel almost [...] nostalgic"). Fixed colours: the sky is the same in every theme (the stage's text sits on
 * its own dark pill).
 */
const HUE: Record<HubId, Rgb> = {
  games: [244, 176, 160],
  apps: [166, 196, 240],
  people: [244, 218, 150],
  communities: [168, 220, 192],
  tags: [238, 176, 204],
  library: [196, 182, 238],
  writing: [160, 216, 212],
  posts: [240, 228, 210],
};
/** The paint the dusk sky is laid in with: lavender, periwinkle, dusty rose, peach, butter, mint, powder blue, mauve. */
const SKY: readonly Rgb[] = [
  [183, 166, 217],
  [143, 155, 208],
  [217, 163, 184],
  [239, 195, 164],
  [242, 223, 167],
  [169, 214, 195],
  [167, 199, 231],
  [154, 127, 174],
];
/** The ground under the paint, and the shadow side of every body: a dusky plum-indigo, never black. */
const DUSK: Rgb = [58, 52, 96];
/** Cream: the lit side of a body, the stars, a spark. */
const CREAM: Rgb = [255, 244, 226];
const mix = (a: Rgb, b: Rgb, t: number): Rgb => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
/** Planets that wear a ring. */
const RINGED: ReadonlySet<HubId> = new Set(['games', 'library', 'communities']);

/**
 * The unit sphere every planet is drawn from: points spread evenly over it (a Fibonacci lattice), as the chrome globe
 * and the margin's forms are drawn in dots. x, y, z triples.
 */
const CLOUD = (() => {
  const n = 130;
  const out = new Float32Array(n * 3);
  const golden = Math.PI * (3 - Math.sqrt(5));
  for (let i = 0; i < n; i++) {
    const y = 1 - ((i + 0.5) * 2) / n;
    const ring = Math.sqrt(1 - y * y);
    out[i * 3] = Math.cos(golden * i) * ring;
    out[i * 3 + 1] = y;
    out[i * 3 + 2] = Math.sin(golden * i) * ring;
  }
  return out;
})();
/** A planet's points are filled in this many depth bands (one fill each), the far band faintest. */
const DEPTH_BANDS = 4;
/** Points round a ringed planet's ring. */
const RING_POINTS = 64;

/** The opening: the gather (the core drawing the sky in), then the blast, the shock and the bodies' spring to rest. */
const BURST_MS = 2600;
const GATHER_MS = 380;
/** How long the shock front takes to cross the sky, and how the bodies it throws settle (a damped spring). */
const SHOCK_MS = 1100;
const SPRING_W = 9;
const SPRING_Z = 0.6;
/** Debris thrown from the core in the blast. */
const EJECTA = 220;
const EJECTA_INK: readonly Rgb[] = [
  [255, 244, 226],
  [255, 214, 180],
  [246, 180, 200],
  [200, 182, 240],
];
const COLLAPSE_MS = 520;
/** The ambient tick between frames the pointer or an event drives. */
const AMBIENT_MS = 33;
/** The loop keeps running every frame this long after the pointer last moved. */
const POINTER_LINGER = 900;
/** How fast the camera's lean catches the pointer, per second (an exponential ease: ~90% in a quarter second). */
const POINTER_EASE = 9;
/** Strokes per slice of the sky's painting, and the ms of a gather frame given to it. */
const FOG_SLICE = 250;
const FOG_FRAME_MS = 5;
/** Moons within this many CSS pixels of the pointer lean away from it, at most `LEAN` pixels. */
const LEAN_R = 150;
const LEAN = 14;
/** How far a layer moves with the pointer, as a fraction of the pointer's offset from the centre. */
const PARALLAX = { far: 0.035, near: 0.07, planets: 0.018 } as const;
/** The camera's fall into the stage as it scrolls out of the window. */
const SCROLL_ZOOM = 0.45;
const STAR_LAYERS = [
  { n: 140, depth: 0.25, size: 0.9 },
  { n: 85, depth: 0.55, size: 1.3 },
  { n: 35, depth: 1, size: 1.9 },
] as const;

export interface NebulaOptions {
  /** Motion Still, OS reduced motion or a low-end device: one still picture. */
  still: () => boolean;
  /** The reader's tempo (lib/tempo.ts), 1 at rest. */
  tempo: () => number;
}

interface Node {
  el: HTMLElement | null;
  hub: number;
  /** Seat in layout units (both layouts). */
  wide: readonly [number, number];
  tall: readonly [number, number];
  /** A moon's orbit around its hub's seat, in layout units, per layout. */
  rw: number;
  aw: number;
  rt: number;
  at: number;
  /** Radians per second; negative turns the other way. */
  w: number;
  /** Last offset written to the link. */
  dx: number;
  dy: number;
  /** The drawn position this frame, CSS px. */
  x: number;
  y: number;
}

interface Star {
  x: number;
  y: number;
  r: number;
  a: number;
  tw: number;
  ph: number;
  /** Which of `STAR_INK` it is painted in. */
  ink: number;
}

/** The stars' paint. */
const STAR_INK: readonly Rgb[] = [CREAM, [255, 214, 224], [214, 228, 255], [255, 232, 190]];

const easeOutExpo = (t: number) => (t >= 1 ? 1 : 1 - Math.pow(2, -10 * t));
const easeInCubic = (t: number) => t * t * t;
const rgba = (c: Rgb, a: number) => `rgba(${c[0]},${c[1]},${c[2]},${a})`;

export class Nebula {
  private readonly g: CanvasRenderingContext2D;
  private readonly hubs: { id: HubId; n: number; size: number }[];
  private readonly nodes: Node[] = [];
  private readonly ties: Array<[number, number]>;
  private readonly stars: Star[][];
  private fog: HTMLCanvasElement | null = null;
  private w = 0;
  private h = 0;
  private dpr = 1;
  private tall = false;
  private kx = 1;
  private ky = 1;
  private ox = 0;
  private oy = 0;
  private raf = 0;
  private looping = false;
  private lastFrame = 0;
  private orbitT = 0;
  private seen = false;
  private lit = new Set<HubId>();
  /** The pointer, in the window's coordinates, wherever it is on the screen (over the stage, the header or the stem). */
  private cx0 = 0;
  private cy0 = 0;
  private pointerKnown = false;
  private pointerAt = -Infinity;
  /** The camera's lean towards the pointer, eased after it (canvas px from the core), and whether it is still easing. */
  private ex = 0;
  private ey = 0;
  private settling = false;
  /** The smoothed pointer on the canvas, for the moons that lean away from it. */
  private px = 0;
  private py = 0;
  /** The opening is set at its first frame and waits for the navigation to settle (`open(gate)`). */
  private holding = false;
  private gone = false;
  /** The painted sky is painted at the first frame that shows it, not while the page is still arriving. */
  private fogWanted = false;
  private fogJob: Generator<void, HTMLCanvasElement, void> | null = null;
  private fogIdle = 0;
  private scrollP = 0;
  private burstAt = -1;
  private blasted = false;
  private ejecta: Array<{ a: number; v: number; k: number; life: number }> = [];
  private collapseAt = -1;
  /** The stage (the map's box) inside the canvas, which reaches past it to the frame's top and start edges. CSS px. */
  private sx = 0;
  private sy = 0;
  private sw = 0;
  private sh = 0;
  private sky = -1;
  private started = false;
  private collapseDone: (() => void) | null = null;
  private readonly offs: Array<() => void> = [];
  private readonly ro: ResizeObserver;
  private readonly io: IntersectionObserver;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly host: HTMLElement,
    model: ExploreIndexModel,
    private readonly o: NebulaOptions,
  ) {
    this.g = canvas.getContext('2d', { alpha: false })!;
    this.ties = model.ties;
    const links = new Map<string, HTMLElement>();
    for (const el of Array.from(host.querySelectorAll<HTMLElement>('[data-xn-node]'))) {
      links.set(el.dataset.xnNode!, el);
    }
    this.hubs = model.hubs.map((hub, i) => ({ id: hub.id, n: i, size: 15 + Math.min(17, Math.sqrt(hub.count) * 3.4) }));
    model.hubs.forEach((hub, i) => {
      this.nodes.push(this.node(links.get(`h${i}`) ?? null, i, hub.wide, hub.tall, hub.wide, hub.tall, 0));
    });
    model.hubs.forEach((hub, i) => {
      const dir = i % 2 === 0 ? 1 : -1;
      hub.leaves.forEach((leaf, j) => {
        const r = Math.hypot(leaf.wide.x - hub.wide.x, leaf.wide.y - hub.wide.y);
        // Kepler's flavour: the inner moons run faster.
        const w = dir * (0.05 + 0.5 / Math.sqrt(Math.max(30, r)));
        this.nodes.push(this.node(links.get(`h${i}l${j}`) ?? null, i, leaf.wide, leaf.tall, hub.wide, hub.tall, w));
      });
    });
    const rand = mulberry32(0x5eed); // seeded: the sky is the same on every visit
    this.stars = STAR_LAYERS.map((layer) =>
      Array.from({ length: layer.n }, () => ({
        x: rand(),
        y: rand(),
        r: layer.size * (0.5 + rand() * 0.8),
        a: 0.35 + rand() * 0.6,
        tw: 0.6 + rand() * 2.2,
        ph: rand() * Math.PI * 2,
        ink: Math.floor(rand() * 4),
      })),
    );

    this.ro = new ResizeObserver(() => {
      this.measureSky();
      this.resize();
    });
    this.ro.observe(canvas);
    this.ro.observe(host);
    const frame = host.closest<HTMLElement>('.site-shell__frame');
    if (frame) this.ro.observe(frame);
    this.io = new IntersectionObserver(([entry]) => {
      this.seen = Boolean(entry?.isIntersecting);
      this.wake();
    });
    this.io.observe(host);
    const on = <K extends string>(t: EventTarget, type: K, fn: (e: Event) => void, opts?: AddEventListenerOptions) => {
      t.addEventListener(type, fn, opts);
      this.offs.push(() => t.removeEventListener(type, fn, opts));
    };
    // The whole window, not the stage: a pointer crossing the header, the controls or the stem still steers the
    // camera, and the camera eases after it, so nothing snaps back when the pointer passes over the page's UI.
    on(window, 'pointermove', (e) => this.onPointer(e as PointerEvent), { passive: true });
    on(document, 'pointerout', (e) => {
      if ((e as PointerEvent).relatedTarget) return;
      // Out of the window: the camera eases home.
      this.pointerKnown = false;
      this.pointerAt = performance.now();
      this.wake();
    });
    on(host, 'pointerover', () => this.onLit());
    on(host, 'pointerout', () => this.onLit());
    on(host, 'focusin', () => this.onLit());
    on(host, 'focusout', () => this.onLit());
    on(window, 'scroll', () => this.wake(), { passive: true });
    on(document, 'visibilitychange', () => this.wake());
    on(window, 'focus', () => this.wake());
    this.measureSky();
    this.resize();
  }

  /**
   * The sky runs from the top of the shell's frame down to the stage's foot (nebula.css, `--xn-sky`): how tall that is
   * depends on the head above the stage, so it is measured. It sets only the height of the canvas, which is out of flow
   * and whose corner is fixed at the frame's: nothing moves. Until it is written the frame's own background is the same
   * dusk (nebula.css), so nothing flashes either.
   */
  private measureSky(): void {
    const top = this.canvas.getBoundingClientRect().top;
    const r = this.host.getBoundingClientRect();
    const sky = Math.max(0, Math.round(r.bottom - top));
    if (sky !== this.sky) {
      this.sky = sky;
      this.host.style.setProperty('--xn-sky', `${sky}px`);
    }
  }

  private node(
    el: HTMLElement | null,
    hub: number,
    wide: { x: number; y: number },
    tall: { x: number; y: number },
    hw: { x: number; y: number },
    ht: { x: number; y: number },
    w: number,
  ): Node {
    return {
      el,
      hub,
      wide: [wide.x, wide.y],
      tall: [tall.x, tall.y],
      rw: Math.hypot(wide.x - hw.x, wide.y - hw.y),
      aw: Math.atan2(wide.y - hw.y, wide.x - hw.x),
      rt: Math.hypot(tall.x - ht.x, tall.y - ht.y),
      at: Math.atan2(tall.y - ht.y, tall.x - ht.x),
      w,
      dx: 0,
      dy: 0,
      x: 0,
      y: 0,
    };
  }

  /**
   * Play the opening, if motion allows it. With a `gate` (lib/route/arrival.ts `whenArrived()`), the first frame of the
   * gather is drawn now and the rest waits for it, so the opening starts on a quiet main thread once the navigation that
   * brought the page has settled, and is seen whole.
   */
  open(gate?: Promise<void>): void {
    this.started = true;
    if (this.o.still()) {
      this.ensureFog();
      this.draw(performance.now(), 0);
      return;
    }
    this.blasted = false;
    this.host.setAttribute('data-xn-phase', 'burst');
    const rand = mulberry32(0xb1a57);
    this.ejecta = Array.from({ length: EJECTA }, () => ({
      a: rand() * Math.PI * 2,
      v: 0.25 + rand() * rand() * 1.1,
      k: 2 + rand() * 1.8,
      life: 1.1 + rand() * 1.1,
    }));
    // The sky is painted in idle moments while the opening waits, and finished in the gather if it has not been.
    this.startFog();
    if (gate) {
      this.holding = true;
      // Drawn now, in this task, so the first frame on screen is the gather and not a blank canvas.
      this.draw(performance.now(), 0);
      void gate.then(() => this.release());
    } else {
      this.holding = true;
      this.release();
    }
  }

  private release(): void {
    if (this.gone || !this.holding) return;
    this.holding = false;
    this.startFog();
    this.burstAt = performance.now();
    this.draw(this.burstAt, 0);
    this.wake();
  }

  /** Paint the sky now (Still, or a frame that shows it before the slices have finished). */
  private ensureFog(): void {
    this.startFog();
    while (this.fogJob) this.stepFog();
  }

  /** Begin painting the sky in slices, in the browser's idle moments. */
  private startFog(): void {
    this.fogWanted = true;
    if (this.fog || this.fogJob || this.w === 0) return;
    this.fogJob = this.paintFogSteps(this.w, this.h);
    this.idleFog();
  }

  private idleFog(): void {
    const w = window as Window & {
      requestIdleCallback?: (cb: (d: { timeRemaining(): number }) => void) => number;
    };
    if (!this.fogJob || this.gone || this.fogIdle || typeof w.requestIdleCallback !== 'function') return;
    this.fogIdle = w.requestIdleCallback((d) => {
      this.fogIdle = 0;
      while (this.fogJob && d.timeRemaining() > 2) this.stepFog();
      this.idleFog();
    });
  }

  private stepFog(): void {
    const r = this.fogJob!.next();
    if (r.done) {
      this.fog = r.value;
      this.fogJob = null;
    }
  }

  /**
   * Play the closing and resolve when the horizon has closed (or at once when there is nothing to see: Still, or the
   * stage out of sight). The links stay where the reader left them until the page changes.
   */
  collapse(): Promise<void> {
    if (this.o.still() || !this.seen || document.hidden || this.collapseAt >= 0) return Promise.resolve();
    this.collapseAt = performance.now();
    this.host.setAttribute('data-xn-phase', 'collapse');
    this.wake();
    return new Promise((resolve) => {
      this.collapseDone = resolve;
    });
  }

  destroy(): void {
    this.gone = true;
    this.fogJob = null;
    cancelAnimationFrame(this.raf);
    this.raf = 0;
    this.looping = false;
    this.ro.disconnect();
    this.io.disconnect();
    for (const off of this.offs) off();
    this.collapseDone?.();
    for (const n of this.nodes) n.el?.style.removeProperty('translate');
    this.host.removeAttribute('data-xn-drawn');
    this.host.removeAttribute('data-xn-phase');
    this.host.style.removeProperty('--xn-sky');
  }

  private onPointer(e: PointerEvent): void {
    // A finger has no hover: a touch leaves the camera where it is. Off screen, nothing to steer.
    if (e.pointerType === 'touch' || !this.seen) return;
    this.cx0 = e.clientX;
    this.cy0 = e.clientY;
    this.pointerKnown = true;
    this.pointerAt = performance.now();
    this.wake();
  }

  private onLit(): void {
    // After the event has settled the hover and focus states, read which clusters are lit, as the stylesheet does.
    queueMicrotask(() => {
      const next = new Set<HubId>();
      const hovered = this.host.querySelectorAll<HTMLElement>('[data-hub]:hover, [data-hub]:focus-within');
      for (const el of Array.from(hovered)) next.add(el.dataset.hub as HubId);
      const same = next.size === this.lit.size && [...next].every((id) => this.lit.has(id));
      if (!same) {
        this.lit = next;
        this.wake(true);
      }
    });
  }

  private resize(): void {
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    const sw = this.host.clientWidth;
    const sh = this.host.clientHeight;
    if (w === 0 || h === 0 || sw === 0 || sh === 0) return;
    const cr = this.canvas.getBoundingClientRect();
    const hr = this.host.getBoundingClientRect();
    const sx = Math.round(hr.left - cr.left);
    const sy = Math.round(hr.top - cr.top);
    // The sky is soft paint and soft light: 1.5x is as sharp as it gets, and it keeps a full-bleed canvas to about the
    // pixels the stage alone had at 2x.
    const dpr = Math.min(window.devicePixelRatio || 1, 1.5);
    if (w !== this.w || h !== this.h || dpr !== this.dpr || sx !== this.sx || sy !== this.sy || sw !== this.sw || sh !== this.sh) {
      if (w !== this.w || h !== this.h || dpr !== this.dpr) {
        this.canvas.width = Math.round(w * dpr);
        this.canvas.height = Math.round(h * dpr);
      }
      this.w = w;
      this.h = h;
      this.dpr = dpr;
      this.sx = sx;
      this.sy = sy;
      this.sw = sw;
      this.sh = sh;
      this.tall = sw < 720;
      // The same fit as the links' CSS (nebula.css, `--kx`/`--ky`): centred inside the safe area, one scale on both
      // axes on the wide map; a phone's stage is taller than the tall map, so its map stretches down it (up to twice
      // its width's scale) and the moons get the room, their orbits leaning into ellipses.
      const safe = this.tall ? 28 : 56;
      const H = this.tall ? TALL_H : WIDE_H;
      const kw = (sw - 2 * safe) / 1000;
      const kh = (sh - 2 * safe) / H;
      this.kx = Math.min(kw, kh);
      this.ky = this.tall ? Math.min(kh, 2 * kw) : this.kx;
      this.ox = sx + sw / 2 - 500 * this.kx;
      this.oy = sy + sh / 2 - (H / 2) * this.ky;
      this.fogJob = null;
      this.fog = this.fogWanted ? this.paintFog(w, h) : null;
      // Reallocating cleared the canvas: paint it again in this task, so no blank frame shows.
      if (this.started) this.draw(performance.now(), 0);
    }
    this.wake(true);
  }

  /**
   * The sky, painted once per size at half the stage's size as an oil painting of a dusk: a soft underpainting of
   * pastel clouds with a pool of each planet's colour round its seat, then short curved brush strokes laid along a
   * swirling flow (the gas turning round the bodies), each taking the paint under it, nudged towards the palette; a
   * second pass of thinner, paler strokes for the ridges of the paint;
   * then the weave of a canvas and a warm, faded vignette, for the feel of an old painting. Seeded, so it is the same
   * picture on every visit. About 5,000 strokes once per size (one `getImageData` of the half-size underpainting to
   * colour them), nothing per frame but one image.
   */
  private paintFog(w: number, h: number): HTMLCanvasElement {
    const job = this.paintFogSteps(w, h);
    for (;;) {
      const r = job.next();
      if (r.done) return r.value;
    }
  }

  /**
   * `paintFog` in slices (one per `FOG_SLICE` strokes), so the opening can paint it in idle moments while it waits for
   * the navigation, and in a few ms of each gather frame, instead of in one long task as the blast starts.
   */
  private *paintFogSteps(w: number, h: number): Generator<void, HTMLCanvasElement, void> {
    const c = document.createElement('canvas');
    const fw = Math.max(64, Math.round(w / 2));
    const fh = Math.max(64, Math.round(h / 2));
    c.width = fw;
    c.height = fh;
    const g = c.getContext('2d')!;
    const rand = mulberry32(0xc10d);
    // The ground, so no canvas shows between the strokes.
    const ground = g.createLinearGradient(0, 0, 0, fh);
    ground.addColorStop(0, rgba(mix(DUSK, SKY[1]!, 0.25), 1));
    ground.addColorStop(0.6, rgba(mix(DUSK, SKY[7]!, 0.4), 1));
    ground.addColorStop(1, rgba(mix(DUSK, SKY[2]!, 0.45), 1));
    g.fillStyle = ground;
    g.fillRect(0, 0, fw, fh);
    // The planets' seats on the half-size canvas, so the paint near each takes its colour.
    const seats = this.hubs.map((hub) => {
      const n = this.nodes.find((node) => node.w === 0 && node.hub === hub.n)!;
      const seat = this.tall ? n.tall : n.wide;
      return { x: (this.ox + seat[0] * this.kx) / 2, y: (this.oy + seat[1] * this.ky) / 2, c: HUE[hub.id] };
    });
    // The underpainting: soft clouds of the palette, and a pool of each planet's colour round its seat.
    for (let i = 0; i < 7; i++) {
      const x = fw * (0.05 + rand() * 0.9);
      const y = fh * (0.05 + rand() * 0.9);
      const r = Math.max(fw, fh) * (0.2 + rand() * 0.3);
      const cloud = g.createRadialGradient(x, y, 0, x, y, r);
      const col = SKY[Math.floor(rand() * SKY.length)]!;
      cloud.addColorStop(0, rgba(col, 0.42));
      cloud.addColorStop(1, rgba(col, 0));
      g.fillStyle = cloud;
      g.fillRect(0, 0, fw, fh);
    }
    for (const st of seats) {
      const r = Math.min(fw, fh) * 0.26;
      const pool = g.createRadialGradient(st.x, st.y, 0, st.x, st.y, r);
      pool.addColorStop(0, rgba(st.c, 0.5));
      pool.addColorStop(1, rgba(st.c, 0));
      g.fillStyle = pool;
      g.fillRect(st.x - r, st.y - r, r * 2, r * 2);
    }
    // Darker towards the edges, so the bodies stand out of the middle of the sky.
    const fall = g.createRadialGradient(fw / 2, fh / 2, Math.min(fw, fh) * 0.3, fw / 2, fh / 2, Math.max(fw, fh) * 0.7);
    fall.addColorStop(0, rgba(DUSK, 0));
    fall.addColorStop(1, rgba(DUSK, 0.6));
    g.fillStyle = fall;
    g.fillRect(0, 0, fw, fh);
    // The strokes take their paint from what lies under them, so the brushwork is texture, not confetti.
    const under = g.getImageData(0, 0, fw, fh).data;
    // Eddies the strokes turn around: the planets' seats and a few seeded others.
    const eddies = [
      ...seats.map((st) => ({ x: st.x, y: st.y, r: Math.min(fw, fh) * 0.22, turn: rand() < 0.5 ? 1 : -1 })),
      ...Array.from({ length: 3 }, () => ({
        x: fw * rand(),
        y: fh * rand(),
        r: Math.min(fw, fh) * (0.2 + rand() * 0.2),
        turn: rand() < 0.5 ? 1 : -1,
      })),
    ];
    const flow = (x: number, y: number): number => {
      // A broad wind across the sky, bent round each eddy near it.
      let a = Math.sin(x * 0.011 + Math.cos(y * 0.013) * 1.7) * 0.9 + Math.cos(y * 0.009) * 0.5;
      for (const e of eddies) {
        const dx = x - e.x;
        const dy = y - e.y;
        const d = Math.hypot(dx, dy);
        if (d < e.r * 1.6) {
          const k = Math.max(0, 1 - d / (e.r * 1.6));
          a = a * (1 - k) + (Math.atan2(dy, dx) + (Math.PI / 2) * e.turn) * k;
        }
      }
      return a;
    };
    const tint = (x: number, y: number): Rgb => {
      // The paint under the brush, nudged towards a pastel of the palette and jittered, as a loaded brush would.
      const i = (Math.min(fh - 1, Math.max(0, Math.floor(y))) * fw + Math.min(fw - 1, Math.max(0, Math.floor(x)))) * 4;
      const base: Rgb = [under[i]!, under[i + 1]!, under[i + 2]!];
      const col = mix(base, SKY[Math.floor(rand() * SKY.length)]!, 0.22);
      const j = (rand() - 0.5) * 16;
      return [col[0] + j, col[1] + j, col[2] + j];
    };
    const stroke = (x: number, y: number, len: number, width: number, col: Rgb, a: number) => {
      g.strokeStyle = rgba(col, a);
      g.lineWidth = width;
      g.beginPath();
      g.moveTo(x, y);
      let px = x;
      let py = y;
      const steps = 4;
      for (let k = 0; k < steps; k++) {
        const ang = flow(px, py);
        px += (Math.cos(ang) * len) / steps;
        py += (Math.sin(ang) * len) / steps;
        g.lineTo(px, py);
      }
      g.stroke();
    };
    g.lineCap = 'round';
    g.lineJoin = 'round';
    const count = Math.round((fw * fh) / 70);
    yield;
    for (let i = 0; i < count; i++) {
      if (i % FOG_SLICE === FOG_SLICE - 1) yield;
      const x = rand() * fw;
      const y = rand() * fh;
      stroke(x, y, 6 + rand() * 10, 1.8 + rand() * 2.4, tint(x, y), 0.4 + rand() * 0.3);
    }
    // The ridges: thinner, paler strokes where the brush lifted.
    for (let i = 0; i < count / 5; i++) {
      if (i % FOG_SLICE === FOG_SLICE - 1) yield;
      const x = rand() * fw;
      const y = rand() * fh;
      stroke(x, y, 5 + rand() * 8, 0.7 + rand() * 0.9, mix(tint(x, y), CREAM, 0.35), 0.22 + rand() * 0.2);
    }
    // The canvas's weave, and an old painting's warm, faded edges.
    const weave = document.createElement('canvas');
    weave.width = 96;
    weave.height = 96;
    const wg = weave.getContext('2d')!;
    const cells = wg.createImageData(96, 96);
    for (let i = 0; i < cells.data.length; i += 4) {
      const v = 128 + (rand() - 0.5) * 70 + ((i / 4) % 2 === 0 ? 10 : -10);
      cells.data[i] = v;
      cells.data[i + 1] = v;
      cells.data[i + 2] = v;
      cells.data[i + 3] = 255;
    }
    wg.putImageData(cells, 0, 0);
    const pattern = g.createPattern(weave, 'repeat');
    if (pattern) {
      g.globalCompositeOperation = 'overlay';
      g.globalAlpha = 0.1;
      g.fillStyle = pattern;
      g.fillRect(0, 0, fw, fh);
      g.globalAlpha = 1;
    }
    g.globalCompositeOperation = 'soft-light';
    g.fillStyle = 'rgba(255,214,170,0.35)';
    g.fillRect(0, 0, fw, fh);
    g.globalCompositeOperation = 'source-over';
    const vignette = g.createRadialGradient(fw / 2, fh / 2, Math.min(fw, fh) * 0.35, fw / 2, fh / 2, Math.max(fw, fh) * 0.75);
    vignette.addColorStop(0, 'rgba(40,28,52,0)');
    vignette.addColorStop(1, 'rgba(40,28,52,0.55)');
    g.fillStyle = vignette;
    g.fillRect(0, 0, fw, fh);
    return c;
  }

  /** Whether the stage may move by itself now (IDLE-WHEN-UNSEEN). */
  private alive(): boolean {
    return this.seen && !document.hidden && document.hasFocus() && !this.o.still();
  }

  /** Start the loop if anything can move, or draw once (`force`) when only a still picture can change. */
  private wake(force = false): void {
    const run = this.burstAt >= 0 || this.collapseAt >= 0 || this.alive();
    if (this.raf) {
      // A loop is already running, or nothing more than the one draw already asked for is needed.
      if (this.looping || !run) return;
      // A one-off draw is waiting and now the loop must run (the opening began before the page had focus).
      cancelAnimationFrame(this.raf);
      this.raf = 0;
    }
    if (run) {
      this.looping = true;
      this.raf = requestAnimationFrame((t) => this.frame(t));
    } else if (force || !this.host.hasAttribute('data-xn-drawn')) {
      this.raf = requestAnimationFrame((t) => {
        this.raf = 0;
        this.draw(t, 0);
      });
    }
  }

  private frame(now: number): void {
    this.raf = 0;
    const busy =
      this.burstAt >= 0 || this.collapseAt >= 0 || this.settling || now - this.pointerAt < POINTER_LINGER;
    const alive = this.alive();
    if (!busy && !alive) {
      this.looping = false;
      this.draw(now, 0);
      return;
    }
    // Between the frames something drives, the orbits turn on the ambient tick.
    if (busy || now - this.lastFrame >= AMBIENT_MS) {
      const dt = this.lastFrame ? Math.min(0.1, (now - this.lastFrame) / 1000) : 0;
      this.lastFrame = now;
      this.draw(now, dt);
    }
    this.raf = requestAnimationFrame((t) => this.frame(t));
  }

  private draw(now: number, dt: number): void {
    const { g, w, h } = this;
    if (w === 0) return;
    const still = this.o.still();
    const tempo = this.o.tempo();
    // The core: the stage's centre, inside a canvas that reaches past the stage.
    const cx = this.sx + this.sw / 2;
    const cy = this.sy + this.sh / 2;
    const dim = Math.max(this.sw, this.sh);
    const far = Math.hypot(Math.max(cx, w - cx), Math.max(cy, h - cy));

    // The opening, in ms since it began: the gather, then everything after the blast. `burst` is the blast's progress,
    // 0 to 1, and 1 at rest.
    let burst = 1;
    let gather = 1;
    let after = Infinity;
    if (this.holding || this.burstAt >= 0) {
      const t = this.holding ? 0 : (now - this.burstAt) / tempo;
      gather = clamp01(t / GATHER_MS);
      after = t - GATHER_MS;
      burst = after < 0 ? 0 : clamp01(after / (BURST_MS - GATHER_MS));
      if (after >= 0 && !this.blasted) {
        this.blasted = true;
        this.host.setAttribute('data-xn-phase', 'blast');
      }
      if (burst >= 1) {
        this.burstAt = -1;
        after = Infinity;
        this.host.removeAttribute('data-xn-phase');
      }
    }
    const opening = this.holding || this.burstAt >= 0;
    const gathering = opening && after < 0;
    // The sky's slices: a few ms of each frame while the core gathers (the sky is all but hidden then), and the rest at
    // once by the first frame that shows it.
    if (this.fogJob) {
      if (gathering) {
        const until = performance.now() + FOG_FRAME_MS;
        while (this.fogJob && performance.now() < until) this.stepFog();
      } else {
        this.ensureFog();
      }
    }
    let fall = 0;
    if (this.collapseAt >= 0) {
      fall = clamp01((now - this.collapseAt) / (COLLAPSE_MS * tempo));
      if (fall >= 1 && this.collapseDone) {
        const done = this.collapseDone;
        this.collapseDone = null;
        queueMicrotask(done);
      }
    }

    // The blast's weight on the camera: it shudders as the core gathers, kicks back as it goes, and rings down.
    let shake = 0;
    let punch = 1;
    if (gathering) {
      shake = 1.6 * gather * gather;
      punch = 1 - 0.035 * easeInCubic(gather);
    } else if (opening) {
      shake = 13 * Math.exp(-after / 170);
      punch = 1 + 0.07 * Math.exp(-after / 260);
    }
    const shx = shake * (Math.sin(now * 0.091) + 0.5 * Math.sin(now * 0.23 + 1)) / 1.5;
    const shy = shake * (Math.cos(now * 0.107) + 0.5 * Math.sin(now * 0.17 + 2)) / 1.5;
    const cam = (x: number) => cx + (x - cx) * punch + shx;
    const camY = (y: number) => cy + (y - cy) * punch + shy;

    // The camera: parallax around the pointer, and a fall into the stage as it scrolls out of the window.
    const rect = this.host.getBoundingClientRect();
    this.scrollP = still ? 0 : clamp01(-rect.top / Math.max(1, rect.height));
    const zoom = 1 + this.scrollP * SCROLL_ZOOM;
    // The lean follows the pointer anywhere in the window (clamped to the canvas's half-size, so a pointer far off in
    // the margin leans no further than one at the canvas's edge), eased so it never jumps.
    const pIn = !still && this.pointerKnown;
    let tx = 0;
    let ty = 0;
    if (pIn) {
      const cr = this.canvas.getBoundingClientRect();
      tx = Math.max(-w / 2, Math.min(w / 2, this.cx0 - cr.left - cx));
      ty = Math.max(-h / 2, Math.min(h / 2, this.cy0 - cr.top - cy));
    }
    if (still) {
      this.ex = 0;
      this.ey = 0;
    } else if (dt > 0) {
      const ease = 1 - Math.exp(-dt * POINTER_EASE);
      this.ex += (tx - this.ex) * ease;
      this.ey += (ty - this.ey) * ease;
    }
    this.settling = Math.abs(tx - this.ex) + Math.abs(ty - this.ey) > 0.5;
    const pdx = this.ex;
    const pdy = this.ey;
    this.px = cx + pdx;
    this.py = cy + pdy;
    if (!still && this.lit.size === 0) this.orbitT += dt;

    const flat = () => g.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    const shot = () =>
      g.setTransform(
        this.dpr * punch,
        0,
        0,
        this.dpr * punch,
        this.dpr * (cx - cx * punch + shx),
        this.dpr * (cy - cy * punch + shy),
      );
    flat();
    g.globalCompositeOperation = 'source-over';
    g.globalAlpha = 1;

    // The dusk under the paint (only its edges show, while the painted sky drifts).
    g.fillStyle = rgba(DUSK, 1);
    g.fillRect(0, 0, w, h);

    // The painted sky, drifting slowly and parting with the pointer. In the opening it is blown out from the core by
    // the blast: before it there is only the dark the core is drawing in.
    shot();
    if (this.fog) {
      const drift = still ? 0 : now / 1000;
      const fx = Math.sin(drift * 0.05) * 24 - pdx * PARALLAX.far;
      const fy = Math.cos(drift * 0.04) * 18 - pdy * PARALLAX.far - this.scrollP * 60;
      const s = 1.12 + this.scrollP * 0.2;
      // `k`: how far the blast has blown the sky out from the core (1 at rest, centred on the canvas).
      let k = 1;
      let a = 1 - fall * 0.7;
      if (gathering) {
        a *= 0.1 * (1 - gather);
        k = 0.3;
      } else if (opening) {
        k = 0.3 + 0.7 * easeOutExpo(clamp01(after / 1500));
        a *= 0.2 + 0.8 * clamp01(after / 1100);
      }
      if (a > 0.003) {
        const fw = w * s * k;
        const fh = h * s * k;
        g.globalAlpha = a;
        g.drawImage(this.fog, cx + (w / 2 - cx) * k - fw / 2 + fx, cy + (h / 2 - cy) * k - fh / 2 + fy, fw, fh);
        g.globalAlpha = 1;
      }
    }

    // Over the head of the page the sky deepens, so its words read on it (nebula.css sets them in cream).
    if (this.sy > 0) {
      flat();
      const shade = g.createLinearGradient(0, 0, 0, this.sy + 32);
      shade.addColorStop(0, rgba(DUSK, 0.82));
      shade.addColorStop(0.7, rgba(DUSK, 0.6));
      shade.addColorStop(1, rgba(DUSK, 0));
      g.fillStyle = shade;
      g.fillRect(0, 0, w, this.sy + 32);
      shot();
    }

    // The stars: three depths, twinkling; drawn in towards the core as it gathers, streaking out in the blast (pushed
    // again where the shock front passes them), and in towards the hole in the closing.
    const shockR = opening && !gathering ? far * (1 - (1 - clamp01(after / SHOCK_MS)) ** 3) : -1;
    STAR_LAYERS.forEach((layer, li) => {
      const par = li === 2 ? PARALLAX.near : PARALLAX.far * (li + 1);
      for (const st of this.stars[li]!) {
        let x = (st.x * (w + 80) - 40 - pdx * par * (li + 1) + w) % (w + 80);
        let y = (st.y * (h + 80) - 40 - pdy * par * (li + 1) - this.scrollP * 220 * layer.depth + h * 4) % (h + 80);
        x -= 40;
        y -= 40;
        const tw = still ? 1 : 0.7 + 0.3 * Math.sin(now / 1000 * st.tw + st.ph);
        let a = st.a * tw;
        if (gathering) {
          // Drawn in, and dimmed, as the core takes the light.
          const e = easeInCubic(gather) * 0.12 * layer.depth;
          x = cx + (x - cx) * (1 - e);
          y = cy + (y - cy) * (1 - e);
          a *= 1 - 0.6 * gather;
        } else if (burst < 1 || fall > 0) {
          // Pulled along the line to the centre: outwards in the blast, inwards while it closes.
          const e = burst < 1 ? 1 - easeOutExpo(burst) : easeInCubic(fall);
          const sx = cx + (x - cx) * (burst < 1 ? 1 - e * 0.9 : 1 - e);
          const sy = cy + (y - cy) * (burst < 1 ? 1 - e * 0.9 : 1 - e);
          g.strokeStyle = rgba(STAR_INK[st.ink]!, a * (0.4 + e));
          g.lineWidth = st.r;
          g.beginPath();
          g.moveTo(sx, sy);
          g.lineTo(x + (x - sx) * 0.08, y + (y - sy) * 0.08);
          g.stroke();
          x = sx;
          y = sy;
          a *= burst < 1 ? 0.4 + burst * 0.6 : 1 - e;
          if (shockR > 0) {
            const d = Math.hypot(x - cx, y - cy);
            const k = Math.max(0, 1 - Math.abs(d - shockR) / 70) * (1 - burst);
            if (k > 0 && d > 0.01) {
              x += ((x - cx) / d) * k * 22;
              y += ((y - cy) / d) * k * 22;
              a = Math.min(1, a + k * 0.6);
            }
          }
        }
        // A dab of paint: round, in cream, blush or powder blue.
        g.fillStyle = rgba(STAR_INK[st.ink]!, a);
        g.beginPath();
        g.arc(x, y, st.r * 0.62, 0, Math.PI * 2);
        g.fill();
      }
    });
    g.globalCompositeOperation = 'source-over';

    // Where every planet and moon is this frame (CSS px), and the offset its link carries.
    const { kx, ky } = this;
    const hubPos: Array<[number, number]> = [];
    const wd = SPRING_W * Math.sqrt(1 - SPRING_Z * SPRING_Z);
    for (let i = 0; i < this.nodes.length; i++) {
      const n = this.nodes[i]!;
      const seat = this.tall ? n.tall : n.wide;
      let mx = seat[0];
      let my = seat[1];
      if (n.w !== 0) {
        // A moon: around its planet's seat, by its own speed. A lit planet's moons hold still.
        const hubSeat = this.tall ? this.nodes[n.hub]!.tall : this.nodes[n.hub]!.wide;
        const r = this.tall ? n.rt : n.rw;
        const a0 = this.tall ? n.at : n.aw;
        const a = a0 + n.w * this.orbitT;
        mx = hubSeat[0] + Math.cos(a) * r;
        my = hubSeat[1] + Math.sin(a) * r;
      }
      let x = this.ox + mx * kx;
      let y = this.oy + my * ky;
      // The camera.
      x = cx + (x - cx) * zoom - pdx * PARALLAX.planets;
      y = cy + (y - cy) * zoom - pdy * PARALLAX.planets;
      // A moon near the pointer leans away from it.
      if (n.w !== 0 && pIn) {
        const ddx = x - this.px;
        const ddy = y - this.py;
        const d = Math.hypot(ddx, ddy);
        if (d < LEAN_R && d > 0.01) {
          const f = (1 - d / LEAN_R) ** 2 * LEAN;
          x += (ddx / d) * f;
          y += (ddy / d) * f;
        }
      }
      if (opening) {
        // Held in the core while it gathers; thrown when the shock front reaches its seat, overshooting it and
        // settling back on a damped spring, so each body arrives with the weight of what threw it.
        const d = Math.hypot(x - cx, y - cy);
        const reach = (1 - Math.cbrt(Math.max(0, 1 - d / far))) * SHOCK_MS;
        const tau = gathering ? -1 : (after - reach) / 1000;
        const e = tau <= 0 ? 0 : 1 - Math.exp(-SPRING_Z * SPRING_W * tau) * Math.cos(wd * tau);
        x = cx + (x - cx) * e;
        y = cy + (y - cy) * e;
      }
      if (fall > 0) {
        // Spiralling in, faster as it falls.
        const e = easeInCubic(fall);
        const r = Math.hypot(x - cx, y - cy) * (1 - e) ** 1.4;
        const a = Math.atan2(y - cy, x - cx) + e * e * 5;
        x = cx + Math.cos(a) * r;
        y = cy + Math.sin(a) * r;
      }
      n.x = x;
      n.y = y;
      if (n.w === 0) hubPos[n.hub] = [x, y];
      if (n.el) {
        // Where the link goes: the body as the camera shows it, from its seat.
        const dx = cam(x) - (this.ox + seat[0] * kx);
        const dy = camY(y) - (this.oy + seat[1] * ky);
        if (Math.abs(dx - n.dx) > 0.1 || Math.abs(dy - n.dy) > 0.1) {
          n.dx = dx;
          n.dy = dy;
          n.el.style.translate = `${dx.toFixed(1)}px ${dy.toFixed(1)}px`;
        }
      }
    }

    const anyLit = this.lit.size > 0;
    const shown = (hub: number) => !anyLit || this.lit.has(this.hubs[hub]!.id);
    const fade = (gathering ? 0.15 : 0.25 + 0.75 * burst) * (1 - fall);

    // The filaments between the planets, each with a spark of light running along it.
    g.lineCap = 'round';
    this.ties.forEach(([a, b], i) => {
      const pa = hubPos[a];
      const pb = hubPos[b];
      if (!pa || !pb) return;
      const lit = anyLit && (this.lit.has(this.hubs[a]!.id) || this.lit.has(this.hubs[b]!.id));
      const mx = (pa[0] + pb[0]) / 2 - (pb[1] - pa[1]) * 0.12;
      const my = (pa[1] + pb[1]) / 2 + (pb[0] - pa[0]) * 0.12;
      const ca = HUE[this.hubs[a]!.id];
      const grad = g.createLinearGradient(pa[0], pa[1], pb[0], pb[1]);
      const alpha = (lit ? 0.7 : anyLit ? 0.12 : 0.32) * fade;
      grad.addColorStop(0, rgba(ca, alpha));
      grad.addColorStop(1, rgba(HUE[this.hubs[b]!.id], alpha));
      g.strokeStyle = grad;
      g.lineWidth = lit ? 1.6 : 1;
      g.beginPath();
      g.moveTo(pa[0], pa[1]);
      g.quadraticCurveTo(mx, my, pb[0], pb[1]);
      g.stroke();
      if (!still) {
        const u = (now / 1000 * 0.09 + i * 0.37) % 1;
        const sx = (1 - u) * (1 - u) * pa[0] + 2 * (1 - u) * u * mx + u * u * pb[0];
        const sy = (1 - u) * (1 - u) * pa[1] + 2 * (1 - u) * u * my + u * u * pb[1];
        const spark = g.createRadialGradient(sx, sy, 0, sx, sy, 7);
        spark.addColorStop(0, rgba(CREAM, 0.9 * fade));
        spark.addColorStop(1, rgba(CREAM, 0));
        g.fillStyle = spark;
        g.fillRect(sx - 7, sy - 7, 14, 14);
      }
    });

    // Each moon's tether to its planet, then the moons.
    for (const n of this.nodes) {
      if (n.w === 0) continue;
      const hp = hubPos[n.hub];
      if (!hp) continue;
      const c = HUE[this.hubs[n.hub]!.id];
      const on = shown(n.hub);
      g.strokeStyle = rgba(c, (on ? (anyLit ? 0.45 : 0.16) : 0.05) * fade);
      g.lineWidth = 0.8;
      g.beginPath();
      g.moveTo(hp[0], hp[1]);
      g.lineTo(n.x, n.y);
      g.stroke();
    }
    for (const n of this.nodes) {
      if (n.w === 0) continue;
      const c = HUE[this.hubs[n.hub]!.id];
      const on = shown(n.hub);
      const r = on && anyLit ? 3.6 : 2.6;
      const glow = g.createRadialGradient(n.x, n.y, 0, n.x, n.y, r * 3.2);
      glow.addColorStop(0, rgba(c, (on ? 0.55 : 0.12) * fade));
      glow.addColorStop(1, rgba(c, 0));
      g.fillStyle = glow;
      g.fillRect(n.x - r * 3.2, n.y - r * 3.2, r * 6.4, r * 6.4);
      g.fillStyle = `rgba(${Math.min(255, c[0] + 60)},${Math.min(255, c[1] + 60)},${Math.min(255, c[2] + 60)},${(on ? 1 : 0.3) * fade})`;
      g.beginPath();
      g.arc(n.x, n.y, r, 0, Math.PI * 2);
      g.fill();
    }

    // The planets: each a turning cloud of points (the globe's and the margin forms' dots) laid on like dabs of paint, with a
    // band of points for a ring on the ringed ones. No sphere is painted under the dots.
    for (const hub of this.hubs) {
      const p = hubPos[hub.n];
      if (!p) continue;
      const on = shown(hub.n);
      const r = hub.size * (on && anyLit ? 1.12 : 1) * (0.6 + 0.4 * Math.min(1, zoom));
      const a = (on ? 1 : 0.4) * fade;
      const dir = hub.n % 2 === 0 ? 1 : -1;
      const spin = hub.n * 1.7 + dir * this.orbitT * (0.22 + 0.04 * (hub.n % 4));
      this.planet(p[0], p[1], r, HUE[hub.id], a, spin, 0.32 + 0.14 * (hub.n % 3), RINGED.has(hub.id));
    }

    if (gathering) this.drawGather(cx, cy, dim, gather);
    else if (opening) this.drawBlast(cx, cy, dim, far, after, burst);

    // The closing: an accretion ring tightening around a horizon that grows over everything.
    if (fall > 0) {
      const e = easeInCubic(fall);
      const ringR = Math.max(18, (1 - e) * Math.min(this.sw, this.sh) * 0.3 + 22);
      g.globalCompositeOperation = 'lighter';
      const disk = g.createRadialGradient(cx, cy, ringR * 0.7, cx, cy, ringR * 1.6);
      disk.addColorStop(0, 'rgba(255,240,210,0)');
      disk.addColorStop(0.35, `rgba(246,206,170,${0.9 * Math.sin(fall * Math.PI)})`);
      disk.addColorStop(0.6, `rgba(232,160,180,${0.5 * Math.sin(fall * Math.PI)})`);
      disk.addColorStop(1, 'rgba(200,150,200,0)');
      g.fillStyle = disk;
      g.fillRect(cx - ringR * 1.6, cy - ringR * 1.6, ringR * 3.2, ringR * 3.2);
      g.globalCompositeOperation = 'source-over';
      const horizon = ringR * 0.72 + (Math.max(0, fall - 0.55) / 0.45) * far * 1.05;
      g.fillStyle = 'rgb(26,20,40)';
      g.beginPath();
      g.arc(cx, cy, horizon, 0, Math.PI * 2);
      g.fill();
    }

    // The blast's flash: the whole sky, behind the page's head and the stem too, goes to cream and falls back.
    if (opening && !gathering) {
      const flash = 0.82 * Math.exp(-after / 150);
      if (flash > 0.004) {
        flat();
        g.fillStyle = rgba(CREAM, flash);
        g.fillRect(0, 0, w, h);
      }
    }
    flat();

    if (!this.host.hasAttribute('data-xn-drawn')) this.host.setAttribute('data-xn-drawn', '');
  }

  /** The gather: a point of light at the core, trembling and swelling, and a ring of light closing in on it. */
  private drawGather(cx: number, cy: number, dim: number, t: number): void {
    const g = this.g;
    const e = easeInCubic(t);
    g.globalCompositeOperation = 'lighter';
    const r = dim * (0.015 + 0.05 * e);
    const core = g.createRadialGradient(cx, cy, 0, cx, cy, r * 3);
    core.addColorStop(0, rgba(CREAM, 0.35 + 0.65 * t));
    core.addColorStop(0.25, `rgba(246,200,210,${0.5 * t})`);
    core.addColorStop(1, 'rgba(200,182,240,0)');
    g.fillStyle = core;
    g.fillRect(cx - r * 3, cy - r * 3, r * 6, r * 6);
    const ringR = dim * 0.55 * (1 - e) + r;
    g.strokeStyle = rgba(CREAM, 0.35 * t);
    g.lineWidth = 1 + 3 * e;
    g.beginPath();
    g.arc(cx, cy, ringR, 0, Math.PI * 2);
    g.stroke();
    g.globalCompositeOperation = 'source-over';
  }

  /**
   * The blast, `after` ms in: the core's light, the shock front (a bright edge with a rose wake) crossing the sky, the
   * debris thrown from the core and slowed by the gas, cooling from cream through peach and rose to lilac, and the
   * remnant's shell, a wide soft ring that lingers as the rest settles.
   */
  private drawBlast(cx: number, cy: number, dim: number, far: number, after: number, burst: number): void {
    const g = this.g;
    g.globalCompositeOperation = 'lighter';
    // The core.
    const cu = clamp01(after / 1300);
    const cr = dim * (0.06 + 0.5 * easeOutExpo(cu));
    const core = g.createRadialGradient(cx, cy, 0, cx, cy, cr);
    core.addColorStop(0, rgba(CREAM, (1 - cu) ** 1.5));
    core.addColorStop(0.3, `rgba(246,200,210,${0.6 * (1 - cu) ** 2})`);
    core.addColorStop(1, 'rgba(190,170,230,0)');
    g.fillStyle = core;
    g.fillRect(cx - cr, cy - cr, cr * 2, cr * 2);
    // The remnant's shell.
    const ru = clamp01(after / 2200);
    const rr = dim * 0.12 + (1 - (1 - ru) ** 3) * dim * 0.75;
    const shell = g.createRadialGradient(cx, cy, rr * 0.55, cx, cy, rr);
    shell.addColorStop(0, 'rgba(200,182,240,0)');
    shell.addColorStop(0.7, `rgba(200,182,240,${0.2 * (1 - ru)})`);
    shell.addColorStop(0.92, `rgba(246,180,200,${0.28 * (1 - ru)})`);
    shell.addColorStop(1, 'rgba(246,180,200,0)');
    g.fillStyle = shell;
    g.fillRect(cx - rr, cy - rr, rr * 2, rr * 2);
    // The shock front.
    const su = clamp01(after / SHOCK_MS);
    if (su < 1) {
      const sr = Math.max(2, far * (1 - (1 - su) ** 3));
      const a = (1 - su) ** 1.2;
      const front = g.createRadialGradient(cx, cy, sr * 0.78, cx, cy, sr);
      front.addColorStop(0, 'rgba(246,180,200,0)');
      front.addColorStop(0.75, `rgba(246,180,200,${0.35 * a})`);
      front.addColorStop(0.96, rgba(CREAM, 0.9 * a));
      front.addColorStop(1, 'rgba(255,244,226,0)');
      g.fillStyle = front;
      g.fillRect(cx - sr, cy - sr, sr * 2, sr * 2);
    }
    // The debris: four strokes a frame, one per colour it cools through.
    const tau = after / 1000;
    g.lineCap = 'round';
    for (let band = 0; band < EJECTA_INK.length; band++) {
      g.strokeStyle = rgba(EJECTA_INK[band]!, 0.85 * (1 - band / EJECTA_INK.length) * (1 - burst * 0.5));
      g.lineWidth = 1.8 - band * 0.25;
      g.beginPath();
      for (const p of this.ejecta) {
        const age = tau / p.life;
        if (age >= 1 || Math.min(3, Math.floor(age * 4)) !== band) continue;
        const v = p.v * dim;
        const d = (v / p.k) * (1 - Math.exp(-p.k * tau));
        const speed = v * Math.exp(-p.k * tau);
        const len = Math.max(1.5, speed * 0.04);
        const ca = Math.cos(p.a);
        const sa = Math.sin(p.a);
        g.moveTo(cx + ca * d, cy + sa * d);
        g.lineTo(cx + ca * (d - len), cy + sa * (d - len));
      }
      g.stroke();
    }
    g.globalCompositeOperation = 'source-over';
  }

  /**
   * A planet at (x, y), radius r: a soft painted aura, then the points of `CLOUD` turned by `spin` about the planet's
   * axis and tipped by `tilt` towards the viewer, each a dab of paint, cream on the near side and dusk on the far side,
   * so the cloud reads as a lit globe; and, on a ringed planet, a band of dabs round it. The dabs are filled in four
   * depth bands, far to near, so a planet is a handful of fills, not a fill per point.
   */
  private planet(x: number, y: number, r: number, c: Rgb, a: number, spin: number, tilt: number, ringed: boolean): void {
    const g = this.g;
    const glow = g.createRadialGradient(x, y, 0, x, y, r * 2.6);
    glow.addColorStop(0, rgba(c, 0.6 * a));
    glow.addColorStop(0.45, rgba(c, 0.2 * a));
    glow.addColorStop(1, rgba(c, 0));
    g.fillStyle = glow;
    g.fillRect(x - r * 2.6, y - r * 2.6, r * 5.2, r * 5.2);
    const heart = g.createRadialGradient(x, y, 0, x, y, r * 0.8);
    heart.addColorStop(0, rgba(CREAM, 0.3 * a));
    heart.addColorStop(1, rgba(CREAM, 0));
    g.fillStyle = heart;
    g.fillRect(x - r * 0.8, y - r * 0.8, r * 1.6, r * 1.6);
    const cs = Math.cos(spin);
    const sn = Math.sin(spin);
    const ct = Math.cos(tilt);
    const st = Math.sin(tilt);
    const dot = Math.max(0.8, r * 0.068);
    for (let band = 0; band < DEPTH_BANDS; band++) {
      const lo = band / DEPTH_BANDS;
      const hi = (band + 1) / DEPTH_BANDS;
      const f = (lo + hi) / 2;
      g.fillStyle = rgba(f > 0.5 ? mix(c, CREAM, (f - 0.5) * 1.1) : mix(c, DUSK, (0.5 - f) * 1.1), 1);
      g.globalAlpha = Math.min(1, a * (0.45 + 0.55 * f));
      const s = dot * (0.6 + 0.7 * f);
      g.beginPath();
      for (let i = 0; i < CLOUD.length; i += 3) {
        const px = CLOUD[i]!;
        const py = CLOUD[i + 1]!;
        const pz = CLOUD[i + 2]!;
        const x1 = px * cs + pz * sn;
        const z1 = pz * cs - px * sn;
        const y2 = py * ct - z1 * st;
        const near = (py * st + z1 * ct + 1) / 2;
        if (near < lo || near >= hi) continue;
        const dx = x + x1 * r;
        const dy = y + y2 * r;
        g.moveTo(dx + s, dy);
        g.arc(dx, dy, s, 0, Math.PI * 2);
      }
      g.fill();
    }
    if (ringed) {
      // The ring: points round a tipped ellipse, drifting slowly along it, the near half brighter than the far.
      const tip = -0.38;
      const ctp = Math.cos(tip);
      const stp = Math.sin(tip);
      const rs = Math.max(0.6, r * 0.045);
      for (const nearHalf of [false, true]) {
        g.fillStyle = rgba(nearHalf ? mix(c, CREAM, 0.35) : mix(c, DUSK, 0.3), 1);
        g.globalAlpha = Math.min(1, a * (nearHalf ? 0.95 : 0.5));
        g.beginPath();
        for (let k = 0; k < RING_POINTS; k++) {
          const t = (k / RING_POINTS) * Math.PI * 2 + spin * 0.35;
          const sy = Math.sin(t);
          if (sy >= 0 !== nearHalf) continue;
          const ex = Math.cos(t) * r * 1.9;
          const ey = sy * r * 0.5;
          const dx = x + ex * ctp - ey * stp;
          const dy = y + ex * stp + ey * ctp;
          g.moveTo(dx + rs, dy);
          g.arc(dx, dy, rs, 0, Math.PI * 2);
        }
        g.fill();
      }
    }
    g.globalAlpha = 1;
  }
}
