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
 *  - the opening, a SUPERNOVA: a white core flares at the centre, a shock ring runs out, the stars streak away from it
 *    and every planet and moon is thrown out from the core to its seat, the nearest first (1.4s, times the tempo);
 *  - the closing, a BLACK HOLE: on a navigation away the whole map spirals into the centre, faster as it falls, past
 *    an accretion ring of light, the stars stream in, and a horizon of black grows over it (520ms, times the tempo,
 *    `collapse()`; the page holds the navigation that long, `ExploreNebula`);
 *  - the moons orbit their planets, each at its own speed, and a lit planet's moons stop so they are easy to pick;
 *  - the pointer: the layers part in parallax around it (the stars most, the planets least) and the moons near it
 *    lean away from it;
 *  - the page scrolling: as the stage leaves the top of the window the camera falls into it (zoom) and the stars
 *    stream past.
 *
 * COST: one 2D canvas the stage's size at most 2x DPR (1.5x on a phone), a nebula pre-drawn once per size at a quarter
 * of it, 260 stars, 8 planets, at most 144 moons and their links. A frame is one image, ~260 rects, ~170 line
 * segments, ~160 arcs for the moons, ~150 `translate` writes (compositor-only, no layout), and the planets: 130 points
 * each plus 64 on a ring, ~1,250 small arcs filled in about 40 paths (four depth bands per planet) over 16 glows;
 * measured against the earlier shaded planets in the same harness (dev build, headless Chromium with software
 * rendering, pointer driving every frame), the two cost the same within noise, about 9ms of script a frame there.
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

/** Each planet's light. Fixed colours: space is the same in every theme (the stage's text sits on its own dark pill). */
const HUE: Record<HubId, Rgb> = {
  games: [255, 128, 96],
  apps: [96, 170, 255],
  people: [255, 196, 64],
  communities: [64, 220, 160],
  tags: [255, 110, 190],
  library: [170, 140, 255],
  writing: [56, 214, 214],
  posts: [220, 232, 255],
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

const BURST_MS = 1400;
const COLLAPSE_MS = 520;
/** The ambient tick between frames the pointer or an event drives. */
const AMBIENT_MS = 33;
/** The loop keeps running every frame this long after the pointer last moved. */
const POINTER_LINGER = 900;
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
}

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
  private lastFrame = 0;
  private orbitT = 0;
  private seen = false;
  private lit = new Set<HubId>();
  private px = 0;
  private py = 0;
  private pointerAt = -Infinity;
  private pointerIn = false;
  private scrollP = 0;
  private burstAt = -1;
  private collapseAt = -1;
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
      })),
    );

    this.ro = new ResizeObserver(() => this.resize());
    this.ro.observe(canvas);
    this.io = new IntersectionObserver(([entry]) => {
      this.seen = Boolean(entry?.isIntersecting);
      this.wake();
    });
    this.io.observe(host);
    const on = <K extends string>(t: EventTarget, type: K, fn: (e: Event) => void, opts?: AddEventListenerOptions) => {
      t.addEventListener(type, fn, opts);
      this.offs.push(() => t.removeEventListener(type, fn, opts));
    };
    on(host, 'pointermove', (e) => this.onPointer(e as PointerEvent), { passive: true });
    on(host, 'pointerleave', () => {
      this.pointerIn = false;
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
    this.resize();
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

  /** Play the opening, if motion allows it and the stage is where the reader is looking. */
  open(): void {
    if (this.o.still()) return;
    this.burstAt = performance.now();
    this.host.setAttribute('data-xn-phase', 'burst');
    this.wake();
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
    cancelAnimationFrame(this.raf);
    this.raf = 0;
    this.ro.disconnect();
    this.io.disconnect();
    for (const off of this.offs) off();
    this.collapseDone?.();
    for (const n of this.nodes) n.el?.style.removeProperty('translate');
    this.host.removeAttribute('data-xn-drawn');
    this.host.removeAttribute('data-xn-phase');
  }

  private onPointer(e: PointerEvent): void {
    const r = this.canvas.getBoundingClientRect();
    this.px = e.clientX - r.left;
    this.py = e.clientY - r.top;
    this.pointerIn = true;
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
    if (w === 0 || h === 0) return;
    const phone = Math.min(w, h) < 560;
    const dpr = Math.min(window.devicePixelRatio || 1, phone ? 1.5 : 2);
    if (w !== this.w || h !== this.h || dpr !== this.dpr) {
      this.w = w;
      this.h = h;
      this.dpr = dpr;
      this.canvas.width = Math.round(w * dpr);
      this.canvas.height = Math.round(h * dpr);
      this.tall = w < 720;
      // The same fit as the links' CSS (nebula.css, `--kx`/`--ky`): centred inside the safe area, one scale on both
      // axes on the wide map; a phone's stage is taller than the tall map, so its map stretches down it (up to twice
      // its width's scale) and the moons get the room, their orbits leaning into ellipses.
      const safe = this.tall ? 28 : 56;
      const H = this.tall ? TALL_H : WIDE_H;
      const kw = (w - 2 * safe) / 1000;
      const kh = (h - 2 * safe) / H;
      this.kx = Math.min(kw, kh);
      this.ky = this.tall ? Math.min(kh, 2 * kw) : this.kx;
      this.ox = w / 2 - 500 * this.kx;
      this.oy = h / 2 - (H / 2) * this.ky;
      this.fog = this.paintFog(w, h);
    }
    this.wake(true);
  }

  /** The nebula's gas, painted once per size at a quarter of the stage: soft clouds in each planet's light. */
  private paintFog(w: number, h: number): HTMLCanvasElement {
    const c = document.createElement('canvas');
    const fw = Math.max(64, Math.round(w / 4));
    const fh = Math.max(64, Math.round(h / 4));
    c.width = fw;
    c.height = fh;
    const g = c.getContext('2d')!;
    g.globalCompositeOperation = 'lighter';
    const rand = mulberry32(0xc10d);
    const clouds: Array<[Rgb, number]> = [
      [[110, 60, 255], 0.34],
      [[255, 70, 160], 0.22],
      [[30, 200, 230], 0.2],
      [[255, 150, 70], 0.12],
      [[90, 110, 255], 0.26],
      [[200, 80, 255], 0.18],
      [[40, 160, 255], 0.16],
    ];
    for (const [c0, a] of clouds) {
      const x = fw * (0.1 + rand() * 0.8);
      const y = fh * (0.1 + rand() * 0.8);
      const r = Math.max(fw, fh) * (0.25 + rand() * 0.35);
      const grad = g.createRadialGradient(x, y, 0, x, y, r);
      grad.addColorStop(0, rgba(c0, a));
      grad.addColorStop(0.45, rgba(c0, a * 0.45));
      grad.addColorStop(1, rgba(c0, 0));
      g.fillStyle = grad;
      g.fillRect(0, 0, fw, fh);
    }
    return c;
  }

  /** Whether the stage may move by itself now (IDLE-WHEN-UNSEEN). */
  private alive(): boolean {
    return this.seen && !document.hidden && document.hasFocus() && !this.o.still();
  }

  /** Start the loop if anything can move, or draw once (`force`) when only a still picture can change. */
  private wake(force = false): void {
    if (this.raf) return;
    if (this.burstAt >= 0 || this.collapseAt >= 0 || this.alive()) {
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
      this.burstAt >= 0 || this.collapseAt >= 0 || this.pointerIn || now - this.pointerAt < POINTER_LINGER;
    const alive = this.alive();
    if (!busy && !alive) {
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
    const cx = w / 2;
    const cy = h / 2;
    const dim = Math.max(w, h);

    // The opening and the closing, as 0 to 1.
    let burst = 1;
    if (this.burstAt >= 0) {
      burst = clamp01((now - this.burstAt) / (BURST_MS * tempo));
      if (burst >= 1) {
        this.burstAt = -1;
        this.host.removeAttribute('data-xn-phase');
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

    // The camera: parallax around the pointer, and a fall into the stage as it scrolls out of the window.
    const rect = this.host.getBoundingClientRect();
    this.scrollP = still ? 0 : clamp01(-rect.top / Math.max(1, rect.height));
    const zoom = 1 + this.scrollP * SCROLL_ZOOM;
    const pIn = !still && this.pointerIn;
    const pdx = pIn ? this.px - cx : 0;
    const pdy = pIn ? this.py - cy : 0;
    if (!still && this.lit.size === 0) this.orbitT += dt;

    g.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    g.globalCompositeOperation = 'source-over';
    g.globalAlpha = 1;

    // Deep space.
    const ground = g.createRadialGradient(cx, cy * 0.8, 0, cx, cy, dim * 0.75);
    ground.addColorStop(0, '#120c33');
    ground.addColorStop(0.55, '#090722');
    ground.addColorStop(1, '#03020c');
    g.fillStyle = ground;
    g.fillRect(0, 0, w, h);

    // The gas, drifting slowly and parting with the pointer.
    if (this.fog) {
      const drift = still ? 0 : now / 1000;
      const fx = Math.sin(drift * 0.05) * 24 - pdx * PARALLAX.far;
      const fy = Math.cos(drift * 0.04) * 18 - pdy * PARALLAX.far - this.scrollP * 60;
      const s = 1.12 + this.scrollP * 0.2;
      g.globalAlpha = (0.85 + Math.sin(drift * 0.3) * 0.08) * (1 - fall * 0.7) * (0.35 + 0.65 * burst);
      g.drawImage(this.fog, cx - (w * s) / 2 + fx, cy - (h * s) / 2 + fy, w * s, h * s);
      g.globalAlpha = 1;
    }

    // The stars: three depths, twinkling; streaking out in the opening and in towards the hole in the closing.
    g.globalCompositeOperation = 'lighter';
    STAR_LAYERS.forEach((layer, li) => {
      const par = li === 2 ? PARALLAX.near : PARALLAX.far * (li + 1);
      for (const st of this.stars[li]!) {
        let x = (st.x * (w + 80) - 40 - pdx * par * (li + 1) + w) % (w + 80);
        let y = (st.y * (h + 80) - 40 - pdy * par * (li + 1) - this.scrollP * 220 * layer.depth + h * 4) % (h + 80);
        x -= 40;
        y -= 40;
        const tw = still ? 1 : 0.7 + 0.3 * Math.sin(now / 1000 * st.tw + st.ph);
        let a = st.a * tw;
        if (burst < 1 || fall > 0) {
          // Pulled along the line to the centre: outwards while it opens, inwards while it closes.
          const e = burst < 1 ? 1 - easeOutExpo(burst) : easeInCubic(fall);
          const sx = cx + (x - cx) * (burst < 1 ? 1 - e * 0.9 : 1 - e);
          const sy = cy + (y - cy) * (burst < 1 ? 1 - e * 0.9 : 1 - e);
          g.strokeStyle = `rgba(220,230,255,${a * (0.4 + e)})`;
          g.lineWidth = st.r;
          g.beginPath();
          g.moveTo(sx, sy);
          g.lineTo(x + (x - sx) * 0.08, y + (y - sy) * 0.08);
          g.stroke();
          x = sx;
          y = sy;
          a *= burst < 1 ? 0.4 + burst * 0.6 : 1 - e;
        }
        g.fillStyle = `rgba(235,240,255,${a})`;
        g.fillRect(x - st.r / 2, y - st.r / 2, st.r, st.r);
      }
    });
    g.globalCompositeOperation = 'source-over';

    // Where every planet and moon is this frame (CSS px), and the offset its link carries.
    const { kx, ky } = this;
    const hubPos: Array<[number, number]> = [];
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
      if (burst < 1) {
        // Thrown out from the core, the nearest first.
        const dist = Math.hypot(x - cx, y - cy) / dim;
        const e = easeOutExpo(clamp01((burst - dist * 0.35) / 0.65));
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
        const dx = x - (this.ox + seat[0] * kx);
        const dy = y - (this.oy + seat[1] * ky);
        if (Math.abs(dx - n.dx) > 0.1 || Math.abs(dy - n.dy) > 0.1) {
          n.dx = dx;
          n.dy = dy;
          n.el.style.translate = `${dx.toFixed(1)}px ${dy.toFixed(1)}px`;
        }
      }
    }

    const anyLit = this.lit.size > 0;
    const shown = (hub: number) => !anyLit || this.lit.has(this.hubs[hub]!.id);
    const fade = (0.25 + 0.75 * burst) * (1 - fall);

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
        spark.addColorStop(0, `rgba(255,255,255,${0.85 * fade})`);
        spark.addColorStop(1, 'rgba(255,255,255,0)');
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

    // The planets: bodies of pure light, each a turning cloud of points (the globe's and the margin forms' dots), with a
    // band of points for a ring on the ringed ones. Light is added, never shaded: no sphere is painted under the dots.
    g.globalCompositeOperation = 'lighter';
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
    g.globalCompositeOperation = 'source-over';

    // The opening's light: a white core and a shock ring running out from it.
    if (burst < 1) {
      const e = easeOutExpo(burst);
      const core = g.createRadialGradient(cx, cy, 0, cx, cy, dim * (0.08 + e * 0.6));
      core.addColorStop(0, `rgba(255,255,255,${(1 - burst) ** 1.5})`);
      core.addColorStop(0.3, `rgba(200,180,255,${0.6 * (1 - burst) ** 2})`);
      core.addColorStop(1, 'rgba(120,80,255,0)');
      g.globalCompositeOperation = 'lighter';
      g.fillStyle = core;
      g.fillRect(0, 0, w, h);
      g.strokeStyle = `rgba(210,220,255,${0.8 * (1 - burst)})`;
      g.lineWidth = 2 + 10 * (1 - burst);
      g.beginPath();
      g.arc(cx, cy, e * dim * 0.75, 0, Math.PI * 2);
      g.stroke();
      g.globalCompositeOperation = 'source-over';
    }

    // The closing: an accretion ring tightening around a horizon that grows over everything.
    if (fall > 0) {
      const e = easeInCubic(fall);
      const ringR = Math.max(18, (1 - e) * Math.min(w, h) * 0.3 + 22);
      g.globalCompositeOperation = 'lighter';
      const disk = g.createRadialGradient(cx, cy, ringR * 0.7, cx, cy, ringR * 1.6);
      disk.addColorStop(0, 'rgba(255,240,210,0)');
      disk.addColorStop(0.35, `rgba(255,200,120,${0.9 * Math.sin(fall * Math.PI)})`);
      disk.addColorStop(0.6, `rgba(255,120,60,${0.5 * Math.sin(fall * Math.PI)})`);
      disk.addColorStop(1, 'rgba(255,80,40,0)');
      g.fillStyle = disk;
      g.fillRect(cx - ringR * 1.6, cy - ringR * 1.6, ringR * 3.2, ringR * 3.2);
      g.globalCompositeOperation = 'source-over';
      const horizon = ringR * 0.72 + Math.max(0, fall - 0.55) / 0.45 * dim;
      g.fillStyle = '#000';
      g.beginPath();
      g.arc(cx, cy, horizon, 0, Math.PI * 2);
      g.fill();
    }

    if (!this.host.hasAttribute('data-xn-drawn')) this.host.setAttribute('data-xn-drawn', '');
  }

  /**
   * A planet of light at (x, y), radius r: a soft glow, then the points of `CLOUD` turned by `spin` about the planet's
   * axis and tipped by `tilt` towards the viewer, each brighter and larger the nearer it is, so the cloud reads as a
   * globe; and, on a ringed planet, a band of points round it. Drawn with additive light (the caller sets `lighter`), in
   * four depth bands so a planet is a handful of fills, not a fill per point.
   */
  private planet(x: number, y: number, r: number, c: Rgb, a: number, spin: number, tilt: number, ringed: boolean): void {
    const g = this.g;
    const glow = g.createRadialGradient(x, y, 0, x, y, r * 2.8);
    glow.addColorStop(0, rgba(c, 0.3 * a));
    glow.addColorStop(0.4, rgba(c, 0.1 * a));
    glow.addColorStop(1, rgba(c, 0));
    g.fillStyle = glow;
    g.fillRect(x - r * 2.8, y - r * 2.8, r * 5.6, r * 5.6);
    // A faint white heart, so the cloud reads as a body of light rather than a cage of dots.
    const heart = g.createRadialGradient(x, y, 0, x, y, r * 0.8);
    heart.addColorStop(0, `rgba(255,255,255,${0.22 * a})`);
    heart.addColorStop(1, 'rgba(255,255,255,0)');
    g.fillStyle = heart;
    g.fillRect(x - r * 0.8, y - r * 0.8, r * 1.6, r * 1.6);
    // The points take the planet's light, lifted towards white so the dense limb burns brightest.
    g.fillStyle = `rgb(${c[0] + (255 - c[0]) * 0.45},${c[1] + (255 - c[1]) * 0.45},${c[2] + (255 - c[2]) * 0.45})`;
    const cs = Math.cos(spin);
    const sn = Math.sin(spin);
    const ct = Math.cos(tilt);
    const st = Math.sin(tilt);
    const dot = Math.max(0.7, r * 0.055);
    for (let band = 0; band < DEPTH_BANDS; band++) {
      const lo = band / DEPTH_BANDS;
      const hi = (band + 1) / DEPTH_BANDS;
      const f = (lo + hi) / 2;
      g.globalAlpha = Math.min(1, a * (0.1 + 0.9 * f * f));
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
        g.globalAlpha = Math.min(1, a * (nearHalf ? 0.9 : 0.35));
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
