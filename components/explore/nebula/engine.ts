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
 * 2x), a nebula painted once per size at a quarter of it, 260 stars, 8 planets, at most 144 moons and their links.
 * A frame is one full-sky image (the painted sky; the flat dusk under it only where the sky does not cover), ~260 star
 * dabs, the filaments, one tether stroke and one dot fill per planet's moons, a sprite per glow (pre-drawn once per
 * size, not a gradient built per body per frame), the planets (130 points each plus 64 on a ring, ~1,250 small arcs in
 * about 40 paths) and one fill that fades the sky's foot (drawn here, not a CSS mask, which cost a full-sky render
 * surface every frame). The links: the pointer's parallax and the camera's shake move one wrapper on the compositor
 * (`.xn-map__drift`, a layer only while the loop runs, `data-xn-live`); a link's own `translate` is written only when
 * its body has moved from where its link stands by a fifth of a pixel (a third of a link, for a moon with nothing
 * drawn on it, which is only a target), so the orbits write a few dozen a tick and the pointer almost none. No layout
 * read per frame: the stage's place is measured on a resize and the scroll is read in its event. The painted sky is
 * painted in a worker (./fog.worker.ts) and never on a frame; where workers have no OffscreenCanvas, in idle slices.
 * Measured in a harness of this page (headless Chromium, software raster, 1280x900 at 2x, the pointer driving every
 * frame), the frame rate rose from about 26 to 50 and the main thread's busy share fell from 99% to about 60%; the
 * opening's longest frame from 70ms to 25ms. The opening adds, for its 2.6s only, 220 debris strokes in four paths,
 * five gradients and one full-sky fill.
 * The loop runs every frame while the opening, the closing or the pointer is moving something (IDLE-AT-REST), and
 * between those the orbits turn on a 30 Hz tick that stops when
 * the stage is off screen, the tab is hidden or unfocused, or motion is Still (IDLE-WHEN-UNSEEN;
 * lib/__tests__/raf-loop-allowlist.test.ts). Under Still, under OS reduced motion and on a low-end device there is no
 * opening, no closing, no orbit and no parallax: one still picture, drawn again only on a resize or when a planet is lit.
 */
import { clamp01 } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';
import { TALL_H, WIDE_H, type ExploreIndexModel, type HubId } from '@/lib/explore-index';
import {
  CREAM,
  DUSK,
  mix,
  paintFogSteps,
  rgba,
  type FogReply,
  type FogSeat,
  type FogSurface,
  type Rgb,
} from './fog';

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
/** The ms of a gather frame given to the sky's painting, where it is painted on the page. */
const FOG_FRAME_MS = 5;
/** A painted sky that arrives after the sky has been seen without it fades in this long. */
const FOG_IN_MS = 420;
/** How far (CSS px) a body moves from where its link stands before the link is moved: a moon with a picture, a
 *  planet with its name, or any body of a lit cluster; and a moon with nothing drawn on it, a target only. */
const SHOWN_STEP = 0.2;
const TARGET_STEP = 1.5;
/** The glow sprites' radius, CSS px: a moon's at its largest, and a planet's (drawn larger by scaling a soft gradient). */
const MOON_GLOW_R = 3.6 * 3.2;
const PLANET_GLOW_R = 80;
/** The canvas's sharpest DPR, and the one it steps down to on a device that cannot draw it at the display's rate:
 *  two windows of `SLOW_WINDOW` frames in a row whose median is over `SLOW_FRAME_MS` (under ~45 fps). */
const DPR_MAX = 1.5;
const DPR_SLOW = 1;
const SLOW_WINDOW = 48;
const SLOW_FRAME_MS = 22;
/** The sky's foot fades out over this much (nebula.css `--xn-fade`, plus the 220px the mask ran over before it). */
const FADE_PX = 56 + 220;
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

const STAR_FILL = STAR_INK.map((c) => rgba(c, 1));

const easeOutExpo = (t: number) => (t >= 1 ? 1 : 1 - Math.pow(2, -10 * t));
const easeInCubic = (t: number) => t * t * t;

type Sprite = HTMLCanvasElement;
/** A soft round sprite: `stops` (offset, colour, alpha) from the centre out, `r` CSS px at `dpr`. */
function sprite(r: number, dpr: number, stops: ReadonlyArray<readonly [number, Rgb, number]>): Sprite {
  const c = document.createElement('canvas');
  const size = Math.max(2, Math.ceil(2 * r * dpr));
  c.width = size;
  c.height = size;
  const g = c.getContext('2d');
  if (!g) return c;
  const grad = g.createRadialGradient(size / 2, size / 2, 0, size / 2, size / 2, size / 2);
  for (const [at, col, a] of stops) grad.addColorStop(at, rgba(col, a));
  g.fillStyle = grad;
  g.fillRect(0, 0, size, size);
  return c;
}

type FogImage = FogSurface | ImageBitmap;

/**
 * Fill the ring between `r0` and `r1` with the current paint. For a radial gradient clear inside `r0` and outside `r1`
 * (the blast's shell and shock front) this paints exactly what filling its square would, in a third to a half of the
 * pixels: those two cross the whole sky every opening frame.
 */
function ring(g: CanvasRenderingContext2D, x: number, y: number, r0: number, r1: number): void {
  g.beginPath();
  g.arc(x, y, r1, 0, Math.PI * 2);
  g.moveTo(x + r0, y);
  g.arc(x, y, r0, 0, Math.PI * 2, true);
  g.fill();
}

export class Nebula {
  private readonly g: CanvasRenderingContext2D;
  private readonly hubs: { id: HubId; n: number; size: number }[];
  private readonly nodes: Node[] = [];
  private readonly ties: Array<[number, number]>;
  private readonly stars: Star[][];
  /** Each planet's moons are `nodes[moonsFrom[i]]` up to `nodes[moonsTo[i]]` (exclusive). */
  private readonly moonsFrom: number[] = [];
  private readonly moonsTo: number[] = [];
  /** Whether a link has something drawn on it (a planet's name, a moon's picture), so it must track its body closely. */
  private readonly drawnOn: boolean[] = [];
  /** The wrapper of the links that carries the parallax and the shake, and what it was last given. */
  private readonly drift: HTMLElement | null;
  private driftX = 0;
  private driftY = 0;
  private live = false;
  private drawn = false;
  /** The painted sky, and the size and stage it was painted for (a stale one is drawn stretched until the new one). */
  private fog: FogImage | null = null;
  private fogKey = '';
  private wantKey = '';
  private worker: Worker | null = null;
  private workerBroken = false;
  private fogReq = 0;
  private fogPending = false;
  /** The sky was drawn while its painting was still on its way: it fades in when it comes (`fogIn`, a timestamp). */
  private fogLate = false;
  private fogIn = 0;
  /** Pre-drawn per size: the glows, the sky's shade over the page's head and the fade at its foot. */
  private moonGlow: Sprite[] = [];
  private planetGlow: Sprite[] = [];
  private heart: Sprite | null = null;
  private spark: Sprite | null = null;
  private shade: CanvasGradient | null = null;
  private fade: CanvasGradient | null = null;
  /** Where the canvas and the stage are on the page (CSS px, document coordinates), measured on a resize, and the
   *  scroll, read in its event: no layout is read while drawing. */
  private canvasLeft = 0;
  private canvasTop = 0;
  private hostTop = 0;
  private hostH = 1;
  private scrollY = 0;
  /** Frame intervals while the loop runs, for the step down to `DPR_SLOW`. */
  private dprCap = DPR_MAX;
  private lastRaf = 0;
  private intervals: number[] = [];
  private slowWindows = 0;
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
  private fogJob: Generator<void, FogSurface, void> | null = null;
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
    // Not opaque: the sky's foot fades into the page (`fadeFoot`); everything above it is painted opaque every frame.
    this.g = canvas.getContext('2d')!;
    this.drift = host.querySelector<HTMLElement>('.xn-map__drift');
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
      this.moonsFrom[i] = this.nodes.length;
      hub.leaves.forEach((leaf, j) => {
        const r = Math.hypot(leaf.wide.x - hub.wide.x, leaf.wide.y - hub.wide.y);
        // Kepler's flavour: the inner moons run faster.
        const w = dir * (0.05 + 0.5 / Math.sqrt(Math.max(30, r)));
        this.nodes.push(this.node(links.get(`h${i}l${j}`) ?? null, i, leaf.wide, leaf.tall, hub.wide, hub.tall, w));
      });
      this.moonsTo[i] = this.nodes.length;
    });
    for (const n of this.nodes) this.drawnOn.push(n.w === 0 || Boolean(n.el?.querySelector('img')));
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
    // Painted ink by ink, so a layer changes its paint four times, not once a star (the order only decides which of two
    // touching dabs is on top).
    for (const layer of this.stars) layer.sort((a, b) => a.ink - b.ink);

    this.scrollY = window.scrollY;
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
    on(
      window,
      'scroll',
      () => {
        this.scrollY = window.scrollY;
        // Drawn on the scroll even when the loop is not running (an unfocused window scrolled by the wheel).
        this.wake(!this.o.still());
      },
      { passive: true },
    );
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
    const cr = this.canvas.getBoundingClientRect();
    const r = this.host.getBoundingClientRect();
    this.scrollY = window.scrollY;
    this.canvasLeft = cr.left;
    this.canvasTop = cr.top + this.scrollY;
    this.hostTop = r.top + this.scrollY;
    this.hostH = Math.max(1, r.height);
    const sky = Math.max(0, Math.round(r.bottom - cr.top));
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
      // One picture: drawn when its painting is ready (the stage's CSS dusk shows until then, so nothing flashes).
      this.startFog();
      if (!this.fogPending) this.ensureFog();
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
    // The sky is painted (in the worker, or in idle moments) while the opening waits.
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

  /** Finish painting the sky on the page now (no worker: Still, or a frame that shows the sky before the slices end). */
  private ensureFog(): void {
    this.startFog();
    while (this.fogJob) this.stepFog();
  }

  /** The size and stage a painting is for: the planets' pools sit at their seats. */
  private sizeKey(): string {
    return `${this.w}x${this.h}@${this.sx},${this.sy},${this.sw},${this.sh}`;
  }

  /** The planets' seats on the half-size painting. */
  private fogSeats(): FogSeat[] {
    return this.hubs.map((hub) => {
      const n = this.nodes[hub.n]!;
      const seat = this.tall ? n.tall : n.wide;
      return { x: (this.ox + seat[0] * this.kx) / 2, y: (this.oy + seat[1] * this.ky) / 2, c: HUE[hub.id] };
    });
  }

  /**
   * Begin painting the sky for this size, unless it is painted or on its way: in the worker where it can be, else on the
   * page in slices in idle moments. A painting for an older size stays on screen, stretched, until the new one is in.
   */
  private startFog(): void {
    this.fogWanted = true;
    if (this.w === 0) return;
    const key = this.sizeKey();
    if (this.fogKey === key || this.wantKey === key) return;
    this.wantKey = key;
    this.fogJob = null;
    const id = ++this.fogReq;
    if (this.fogWorker()) {
      this.fogPending = true;
      this.worker!.postMessage({ id, w: this.w, h: this.h, seats: this.fogSeats() });
      return;
    }
    this.fogPending = false;
    this.fogJob = paintFogSteps((w, h) => this.surface(w, h), this.w, this.h, this.fogSeats());
    this.idleFog();
  }

  private surface(w: number, h: number): HTMLCanvasElement {
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    return c;
  }

  /** The painter's worker, started on the first painting and ended when it answers; null where there is none. */
  private fogWorker(): boolean {
    if (this.worker) return true;
    if (this.workerBroken || typeof Worker === 'undefined' || typeof OffscreenCanvas === 'undefined') return false;
    try {
      const worker = new Worker(new URL('./fog.worker.ts', import.meta.url), { type: 'module', name: 'nebula-fog' });
      worker.onmessage = (e: MessageEvent<FogReply>) => this.onFog(e.data);
      worker.onerror = () => this.fogFailed();
      this.worker = worker;
      return true;
    } catch {
      this.workerBroken = true;
      return false;
    }
  }

  private onFog({ id, image }: FogReply): void {
    if (this.gone || id !== this.fogReq) {
      image?.close();
      return;
    }
    if (!image) {
      this.fogFailed();
      return;
    }
    this.worker?.terminate();
    this.worker = null;
    this.fogPending = false;
    this.setFog(image);
  }

  /** The worker could not paint: paint on the page instead. */
  private fogFailed(): void {
    this.worker?.terminate();
    this.worker = null;
    this.workerBroken = true;
    this.fogPending = false;
    this.wantKey = '';
    if (!this.gone) this.startFog();
  }

  private setFog(image: FogImage): void {
    if (this.fog && 'close' in this.fog && this.fog !== image) (this.fog as ImageBitmap).close();
    this.fog = image;
    this.fogKey = this.wantKey;
    this.wantKey = '';
    // Seen without it: it fades in, unless the picture is still.
    if (this.fogLate && !this.o.still()) this.fogIn = performance.now();
    this.fogLate = false;
    this.wake(true);
  }

  private idleFog(): void {
    if (!this.fogJob || this.gone || this.fogIdle) return;
    const w = window as Window & {
      requestIdleCallback?: (cb: (d: { timeRemaining(): number }) => void, o?: { timeout: number }) => number;
    };
    const step = (left: () => number) => {
      this.fogIdle = 0;
      while (this.fogJob && left() > 2) this.stepFog();
      this.idleFog();
    };
    if (typeof w.requestIdleCallback === 'function') {
      this.fogIdle = w.requestIdleCallback((d) => step(() => d.timeRemaining()));
    } else {
      // No idle callbacks (Safari): a slice of about 8ms a task.
      this.fogIdle = window.setTimeout(() => {
        const until = performance.now() + 8;
        step(() => until - performance.now() + 2);
      }, 16);
    }
  }

  private stepFog(): void {
    const r = this.fogJob!.next();
    if (r.done) {
      this.fogJob = null;
      this.setFog(r.value);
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
    this.worker?.terminate();
    this.worker = null;
    if (this.fog && 'close' in this.fog) (this.fog as ImageBitmap).close();
    this.fog = null;
    cancelAnimationFrame(this.raf);
    this.raf = 0;
    this.looping = false;
    this.ro.disconnect();
    this.io.disconnect();
    for (const off of this.offs) off();
    this.collapseDone?.();
    for (const n of this.nodes) n.el?.style.removeProperty('translate');
    this.drift?.style.removeProperty('transform');
    this.host.removeAttribute('data-xn-drawn');
    this.host.removeAttribute('data-xn-phase');
    this.host.removeAttribute('data-xn-live');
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
    // pixels the stage alone had at 2x (1x on a device that could not keep up, `pace`).
    const dpr = Math.min(window.devicePixelRatio || 1, this.dprCap);
    if (w !== this.w || h !== this.h || dpr !== this.dpr || sx !== this.sx || sy !== this.sy || sw !== this.sw || sh !== this.sh) {
      const dprChanged = dpr !== this.dpr || this.moonGlow.length === 0;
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
      if (dprChanged) this.paintSprites();
      this.shade = null;
      this.fade = null;
      // The painting for the new size comes from the worker or idle slices; the old one is drawn stretched meanwhile.
      if (this.fogWanted) this.startFog();
      // Reallocating cleared the canvas: paint it again in this task, so no blank frame shows.
      if (this.started) this.draw(performance.now(), 0);
    }
    this.wake(true);
  }

  /** The glows, pre-drawn once per DPR: each planet's colour for its moons and for itself, a cream heart, a spark. */
  private paintSprites(): void {
    const d = this.dpr;
    this.moonGlow = this.hubs.map((hub) => sprite(MOON_GLOW_R, d, [[0, HUE[hub.id], 1], [1, HUE[hub.id], 0]]));
    this.planetGlow = this.hubs.map((hub) =>
      sprite(PLANET_GLOW_R, d, [[0, HUE[hub.id], 0.6], [0.45, HUE[hub.id], 0.2], [1, HUE[hub.id], 0]]),
    );
    this.heart = sprite(PLANET_GLOW_R * 0.4, d, [[0, CREAM, 0.3], [1, CREAM, 0]]);
    this.spark = sprite(7, d, [[0, CREAM, 0.9], [1, CREAM, 0]]);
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
      this.setLive(true);
      this.raf = requestAnimationFrame((t) => this.frame(t));
    } else if (force || !this.drawn) {
      this.raf = requestAnimationFrame((t) => {
        this.raf = 0;
        this.draw(t, 0);
      });
    }
  }

  /**
   * A device that cannot keep up (the median frame of two windows in a row slower than ~45 fps) draws the sky at
   * `DPR_SLOW` from then on: under half the pixels to fill per frame of 1.5x, once, never back up (no flicker
   * between sizes). The weak-device fallback design.md section 1 asks of a canvas, measured rather than guessed.
   */
  private pace(now: number): void {
    if (this.lastRaf) this.intervals.push(now - this.lastRaf);
    this.lastRaf = now;
    if (this.intervals.length < SLOW_WINDOW || this.dprCap <= DPR_SLOW) return;
    const sorted = this.intervals.sort((a, b) => a - b);
    const slow = sorted[sorted.length >> 1]! > SLOW_FRAME_MS;
    this.intervals = [];
    this.slowWindows = slow ? this.slowWindows + 1 : 0;
    if (this.slowWindows >= 2 && (window.devicePixelRatio || 1) > DPR_SLOW) {
      this.dprCap = DPR_SLOW;
      this.resize();
    }
  }

  /** While the loop runs the links' wrapper is its own layer, so the parallax and the shake move it on the compositor. */
  private setLive(on: boolean): void {
    if (on === this.live) return;
    this.live = on;
    this.host.toggleAttribute('data-xn-live', on);
  }

  private frame(now: number): void {
    this.raf = 0;
    const busy =
      this.burstAt >= 0 ||
      this.collapseAt >= 0 ||
      this.settling ||
      this.fogIn > 0 ||
      now - this.pointerAt < POINTER_LINGER;
    const alive = this.alive();
    if (!busy && !alive) {
      this.looping = false;
      this.lastRaf = 0;
      this.setLive(false);
      this.draw(now, 0);
      return;
    }
    this.pace(now);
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
    // A still picture waits for its painting (the stage's CSS dusk shows meanwhile), rather than flashing a flat one.
    if (still && !this.fog && this.fogPending) return;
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
    // Painted on the page (no worker): a few ms of each frame while the core gathers (the sky is all but hidden then),
    // and the rest at once by the first frame that shows it, unless an older painting can stand in until the slices end.
    if (this.fogJob) {
      if (gathering) {
        const until = performance.now() + FOG_FRAME_MS;
        while (this.fogJob && performance.now() < until) this.stepFog();
      } else if (!this.fog) {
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

    // The camera: parallax around the pointer, and a fall into the stage as it scrolls out of the window. The stage's
    // place is the one measured on the last resize, less the scroll since (no layout read in a frame).
    this.scrollP = still ? 0 : clamp01((this.scrollY - this.hostTop) / this.hostH);
    const zoom = 1 + this.scrollP * SCROLL_ZOOM;
    // The lean follows the pointer anywhere in the window (clamped to the canvas's half-size, so a pointer far off in
    // the margin leans no further than one at the canvas's edge), eased so it never jumps.
    const pIn = !still && this.pointerKnown;
    let tx = 0;
    let ty = 0;
    if (pIn) {
      tx = Math.max(-w / 2, Math.min(w / 2, this.cx0 - this.canvasLeft - cx));
      ty = Math.max(-h / 2, Math.min(h / 2, this.cy0 - (this.canvasTop - this.scrollY) - cy));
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

    // The painted sky, drifting slowly and parting with the pointer. In the opening it is blown out from the core by
    // the blast: before it there is only the dark the core is drawing in. Under it the dusk, filled only where the
    // painting does not cover the canvas (its edges as it drifts, the opening, the closing): a full-sky fill saved.
    let fogA = 0;
    let fogRect: [number, number, number, number] | null = null;
    if (this.fog) {
      const drift = still ? 0 : now / 1000;
      const fx = Math.sin(drift * 0.05) * 24 - pdx * PARALLAX.far;
      const fy = Math.cos(drift * 0.04) * 18 - pdy * PARALLAX.far - this.scrollP * 60;
      const s = 1.12 + this.scrollP * 0.2;
      // `k`: how far the blast has blown the sky out from the core (1 at rest, centred on the canvas).
      let k = 1;
      fogA = 1 - fall * 0.7;
      if (gathering) {
        fogA *= 0.1 * (1 - gather);
        k = 0.3;
      } else if (opening) {
        k = 0.3 + 0.7 * easeOutExpo(clamp01(after / 1500));
        fogA *= 0.2 + 0.8 * clamp01(after / 1100);
      }
      if (this.fogIn > 0) {
        const t = clamp01((now - this.fogIn) / FOG_IN_MS);
        fogA *= t;
        if (t >= 1) this.fogIn = 0;
      }
      const fw = w * s * k;
      const fh = h * s * k;
      fogRect = [cx + (w / 2 - cx) * k - fw / 2 + fx, cy + (h / 2 - cy) * k - fh / 2 + fy, fw, fh];
    } else if (!still) {
      // Seen before its painting has come: it fades in when it does.
      this.fogLate = true;
    }
    // Does the painting, through the camera (`shot`), cover the whole canvas with a pixel to spare?
    const covered =
      fogRect !== null &&
      fogA >= 0.999 &&
      cx + (fogRect[0] - cx) * punch + shx <= -1 &&
      cy + (fogRect[1] - cy) * punch + shy <= -1 &&
      cx + (fogRect[0] + fogRect[2] - cx) * punch + shx >= w + 1 &&
      cy + (fogRect[1] + fogRect[3] - cy) * punch + shy >= h + 1;
    if (!covered) {
      g.fillStyle = rgba(DUSK, 1);
      g.fillRect(0, 0, w, h);
    }
    shot();
    if (this.fog && fogRect && fogA > 0.003) {
      g.globalAlpha = Math.min(1, fogA);
      g.drawImage(this.fog, fogRect[0], fogRect[1], fogRect[2], fogRect[3]);
      g.globalAlpha = 1;
    }

    // Over the head of the page the sky deepens, so its words read on it (nebula.css sets them in cream).
    if (this.sy > 0) {
      flat();
      if (!this.shade) {
        this.shade = g.createLinearGradient(0, 0, 0, this.sy + 32);
        this.shade.addColorStop(0, rgba(DUSK, 0.82));
        this.shade.addColorStop(0.7, rgba(DUSK, 0.6));
        this.shade.addColorStop(1, rgba(DUSK, 0));
      }
      g.fillStyle = this.shade;
      g.fillRect(0, 0, w, this.sy + 32);
      shot();
    }

    // The stars: three depths, twinkling; drawn in towards the core as it gathers, streaking out in the blast (pushed
    // again where the shock front passes them), and in towards the hole in the closing.
    const shockR = opening && !gathering ? far * (1 - (1 - clamp01(after / SHOCK_MS)) ** 3) : -1;
    // Painted ink by ink (the stars are sorted by it), the dab's alpha as the context's: the paint is set four times a
    // layer, not parsed again for every star.
    let ink = -1;
    STAR_LAYERS.forEach((layer, li) => {
      const par = li === 2 ? PARALLAX.near : PARALLAX.far * (li + 1);
      ink = -1;
      for (const st of this.stars[li]!) {
        if (st.ink !== ink) {
          ink = st.ink;
          g.fillStyle = STAR_FILL[ink]!;
          g.strokeStyle = STAR_FILL[ink]!;
        }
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
          g.globalAlpha = Math.min(1, a * (0.4 + e));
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
        g.globalAlpha = Math.min(1, a);
        g.beginPath();
        g.arc(x, y, st.r * 0.62, 0, Math.PI * 2);
        g.fill();
      }
    });
    g.globalAlpha = 1;
    g.globalCompositeOperation = 'source-over';

    // Where every planet and moon is this frame (CSS px), and the offset its link carries. The camera's parallax and
    // shake, the same for every link, move their wrapper on the compositor; a link's own offset is the rest of it (its
    // orbit, the scroll's zoom, its lean, the opening and the closing), written only when its body has moved a step from
    // where the link stands.
    const { kx, ky } = this;
    const wx = shx - pdx * PARALLAX.planets * punch;
    const wy = shy - pdy * PARALLAX.planets * punch;
    if (this.drift && (Math.abs(wx - this.driftX) > 0.05 || Math.abs(wy - this.driftY) > 0.05)) {
      this.driftX = wx;
      this.driftY = wy;
      this.drift.style.transform = `translate3d(${wx.toFixed(2)}px,${wy.toFixed(2)}px,0)`;
    }
    const ox0 = this.drift ? wx : 0;
    const oy0 = this.drift ? wy : 0;
    const anyLit = this.lit.size > 0;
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
        // Where the link goes: the body as the camera shows it, from its seat, less what the wrapper carries.
        const dx = cam(x) - (this.ox + seat[0] * kx) - ox0;
        const dy = camY(y) - (this.oy + seat[1] * ky) - oy0;
        const step = this.drawnOn[i] || (anyLit && this.lit.has(this.hubs[n.hub]!.id)) ? SHOWN_STEP : TARGET_STEP;
        if (Math.abs(dx - n.dx) > step || Math.abs(dy - n.dy) > step) {
          n.dx = dx;
          n.dy = dy;
          n.el.style.translate = `${dx.toFixed(1)}px ${dy.toFixed(1)}px`;
        }
      }
    }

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
        if (this.spark) {
          g.globalAlpha = Math.min(1, fade);
          g.drawImage(this.spark, sx - 7, sy - 7, 14, 14);
          g.globalAlpha = 1;
        }
      }
    });

    // Each planet's moons: their tethers in one stroke, their glows (a sprite each), then their dots in one fill.
    g.lineWidth = 0.8;
    for (const hub of this.hubs) {
      const hp = hubPos[hub.n];
      const from = this.moonsFrom[hub.n]!;
      const to = this.moonsTo[hub.n]!;
      if (!hp || from === to) continue;
      const c = HUE[hub.id];
      const on = shown(hub.n);
      g.strokeStyle = rgba(c, (on ? (anyLit ? 0.45 : 0.16) : 0.05) * fade);
      g.beginPath();
      for (let i = from; i < to; i++) {
        const n = this.nodes[i]!;
        g.moveTo(hp[0], hp[1]);
        g.lineTo(n.x, n.y);
      }
      g.stroke();
    }
    for (const hub of this.hubs) {
      const from = this.moonsFrom[hub.n]!;
      const to = this.moonsTo[hub.n]!;
      if (from === to) continue;
      const c = HUE[hub.id];
      const on = shown(hub.n);
      const r = on && anyLit ? 3.6 : 2.6;
      const glow = this.moonGlow[hub.n];
      const gr = r * 3.2;
      if (glow) {
        g.globalAlpha = Math.min(1, (on ? 0.55 : 0.12) * fade);
        for (let i = from; i < to; i++) {
          const n = this.nodes[i]!;
          g.drawImage(glow, n.x - gr, n.y - gr, gr * 2, gr * 2);
        }
        g.globalAlpha = 1;
      }
      g.fillStyle = `rgba(${Math.min(255, c[0] + 60)},${Math.min(255, c[1] + 60)},${Math.min(255, c[2] + 60)},${(on ? 1 : 0.3) * fade})`;
      g.beginPath();
      for (let i = from; i < to; i++) {
        const n = this.nodes[i]!;
        g.moveTo(n.x + r, n.y);
        g.arc(n.x, n.y, r, 0, Math.PI * 2);
      }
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
      this.planet(hub.n, p[0], p[1], r, HUE[hub.id], a, spin, 0.32 + 0.14 * (hub.n % 3), RINGED.has(hub.id));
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
    this.fadeFoot();

    if (!this.drawn) {
      this.drawn = true;
      this.host.setAttribute('data-xn-drawn', '');
    }
  }

  /**
   * The sky's foot thins out into the page over its last `FADE_PX` (owner, 2026-12-14: "fade instead of being cut off
   * as you go down"). Drawn here, one fill of that band, rather than a CSS mask on the canvas, which made the whole
   * sky a separate render surface every frame. The same ramp the mask had: opaque until `FADE_PX` from the foot, then
   * linearly to clear at it.
   */
  private fadeFoot(): void {
    const { g, w, h } = this;
    const top = h - FADE_PX;
    if (!this.fade) {
      this.fade = g.createLinearGradient(0, top, 0, h);
      this.fade.addColorStop(0, 'rgba(0,0,0,0)');
      this.fade.addColorStop(1, 'rgba(0,0,0,1)');
    }
    g.globalCompositeOperation = 'destination-out';
    g.fillStyle = this.fade;
    g.fillRect(0, Math.max(0, top), w, h - Math.max(0, top));
    g.globalCompositeOperation = 'source-over';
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
    ring(g, cx, cy, rr * 0.55, rr);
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
      ring(g, cx, cy, sr * 0.78, sr);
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
  private planet(
    n: number,
    x: number,
    y: number,
    r: number,
    c: Rgb,
    a: number,
    spin: number,
    tilt: number,
    ringed: boolean,
  ): void {
    const g = this.g;
    // The aura and the heart: pre-drawn sprites, scaled (a soft gradient scales without a seam).
    const glow = this.planetGlow[n];
    g.globalAlpha = Math.min(1, a);
    if (glow) g.drawImage(glow, x - r * 2.6, y - r * 2.6, r * 5.2, r * 5.2);
    if (this.heart) g.drawImage(this.heart, x - r * 0.8, y - r * 0.8, r * 1.6, r * 1.6);
    g.globalAlpha = 1;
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
