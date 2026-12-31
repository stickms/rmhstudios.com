/**
 * The nebula's page side (./ref.ts mounts it on the stage's canvas). The engine (./engine.ts) draws in a worker that
 * owns the canvas; this measures the stage, forwards what the reader does, and moves the links the engine says have
 * moved. Nothing here draws, and nothing here runs every frame: the engine's frame messages arrive at most once a frame,
 * and each writes only the links that moved.
 *
 * Where a browser cannot hand a canvas to a worker (or the worker fails to start, a stale chunk after a deploy), the
 * engine runs on the page instead, loaded off the critical path, and the same messages are plain calls.
 *
 * COST on the page: one ResizeObserver, one IntersectionObserver, a MutationObserver on <html> for the motion setting
 * and the tempo, passive pointer and scroll listeners that post one small message each, and per engine frame a
 * `translate` on each link that moved (a few dozen a tick from the orbits, almost none from the pointer). No layout is
 * read but in the ResizeObserver's callback, after layout.
 */
import type { ExploreIndexModel, HubId } from '@/lib/explore-index';
import { motionStill } from '@/lib/appearance/prefs';
import { orFallback } from '@/lib/errors/settle';
import { isLowEndCapability } from '@/lib/low-end';
import { painted, raiseDusk, SWAP_AT } from '@/lib/orbit-dusk';
import { appRoute } from '@/lib/orbit-transition';
import { tempoScale } from '@/lib/tempo';
import { paintFogSteps, type FogReply, type FogSeat, type FogSurface } from './fog';
import type { Nebula } from './engine';
import { COLLAPSE_MS, FLOOD_AT } from './protocol';
import type { FogImage, NebulaEnv, NebulaIn, NebulaLayout, NebulaOut, NebulaPhase } from './protocol';
import { startFog, type WarmWorker } from './warm';

/** The words' arrival, the last cluster's included (nebula.css: 0.6s after up to eight 45ms steps). */
const WORDS_MS = 1000;

/** The page's own work waits for the opening no longer than this, if the engine never says it is over. */
const REST_MS = 4000;

/** No opening, closing, orbit or parallax: Globe motion Still, or a device that should keep it small. */
function still(): boolean {
  return motionStill() || isLowEndCapability();
}

/**
 * The links in the engine's order (./engine.ts, the constructor): every planet, then each planet's moons. The page
 * names them `h<i>` and `h<i>l<j>` (ExploreNebula `Body`).
 */
function linkOrder(host: HTMLElement, model: ExploreIndexModel): Array<HTMLElement | null> {
  const links = new Map<string, HTMLElement>();
  for (const el of Array.from(host.querySelectorAll<HTMLElement>('[data-xn-node]'))) links.set(el.dataset.xnNode!, el);
  const out: Array<HTMLElement | null> = model.hubs.map((_, i) => links.get(`h${i}`) ?? null);
  model.hubs.forEach((hub, i) => hub.leaves.forEach((_, j) => out.push(links.get(`h${i}l${j}`) ?? null)));
  return out;
}

export class NebulaHost {
  private readonly links: Array<HTMLElement | null>;
  private readonly drift: HTMLElement | null;
  private readonly queue: Array<{ m: NebulaIn; transfer?: Transferable[] }> = [];
  private worker: Worker | null = null;
  private local: Nebula | null = null;
  private attached = false;
  private gone = false;
  private seen = false;
  private env: NebulaEnv;
  private sky = -1;
  private litKey = '';
  private collapsing: Promise<void> | null = null;
  private collapseDone: (() => void) | null = null;
  /** The opening is over, or the reader is on the way past it: the rest of the page may be built (./ref.ts). */
  readonly rested: Promise<void>;
  private rest: () => void = () => {};
  /** The sky's painter: a worker per painting (./fog.worker.ts), or idle slices on the page where it cannot run. */
  private fogWorker: Worker | null = null;
  private fogBroken = false;
  private fogReq = 0;
  private fogKey = '';
  private fogAsk: { key: string; w: number; h: number; seats: FogSeat[] } | null = null;
  private fogJob: Generator<void, FogSurface, void> | null = null;
  private fogIdle = 0;
  private readonly offs: Array<() => void> = [];
  private readonly ro: ResizeObserver;
  private readonly io: IntersectionObserver;
  private readonly mo: MutationObserver;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly host: HTMLElement,
    model: ExploreIndexModel,
    render: WarmWorker | null,
    private readonly takeFogWorker: () => Worker | null,
  ) {
    this.links = linkOrder(host, model);
    this.rested = new Promise((resolve) => (this.rest = resolve));
    this.drift = host.querySelector<HTMLElement>('.xn-map__drift');
    this.env = this.readEnv();
    // Per body: no link (0), a target only (1), or a link with its name or picture on it (2), which tracks closely.
    const links = this.links.map((el, i) => (!el ? 0 : i < model.hubs.length || el.querySelector('img') ? 2 : 1));
    // The first message: the map, and (for the worker) the canvas. The opening is asked for at once (./ref.ts) and plays
    // from the page's first frame (`open`); nothing waits for the page to go quiet.
    const init: NebulaIn = { type: 'init', model, links, env: this.env };
    if (render) {
      void render.ready.then((ok) => {
        if (this.gone) {
          render.worker.terminate();
          return;
        }
        if (ok) this.attachWorker(render.worker, init);
        else {
          render.worker.terminate();
          void this.attachLocal(init);
        }
      });
    } else {
      void this.attachLocal(init);
    }

    // Measured once now, in the commit that mounts the stage (the layout the browser is about to do anyway), so the
    // engine can draw its first frame from the worker whatever the page does next; after that, only in the observer.
    this.measure();
    this.ro = new ResizeObserver(() => this.measure());
    this.ro.observe(canvas);
    this.ro.observe(host);
    const frame = host.closest<HTMLElement>('.site-shell__frame');
    if (frame) this.ro.observe(frame);
    this.io = new IntersectionObserver(([entry]) => {
      this.seen = Boolean(entry?.isIntersecting);
      this.host.toggleAttribute('data-xn-past', !this.seen);
      // Scrolls are not posted while the stage is out of sight (below); back in sight, the engine hears where the page
      // is before it draws.
      if (this.seen) this.send({ type: 'scroll', scrollY: window.scrollY });
      this.sendEnv();
    });
    this.io.observe(host);
    // The motion setting is an attribute on <html> (lib/appearance/prefs.ts).
    this.mo = new MutationObserver(() => this.sendEnv());
    this.mo.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
    const on = <K extends string>(t: EventTarget, type: K, fn: (e: Event) => void, opts?: AddEventListenerOptions) => {
      t.addEventListener(type, fn, opts);
      this.offs.push(() => t.removeEventListener(type, fn, opts));
    };
    // The whole window, not the stage: a pointer crossing the header, the controls or the stem still steers the
    // camera, and the camera eases after it, so nothing snaps back when the pointer passes over the page's UI.
    on(
      window,
      'pointermove',
      (e) => {
        const p = e as PointerEvent;
        // A finger has no hover: a touch leaves the camera where it is. Off screen, nothing to steer.
        if (p.pointerType === 'touch' || !this.seen) return;
        this.send({ type: 'pointer', known: true, x: p.clientX, y: p.clientY });
      },
      { passive: true },
    );
    on(document, 'pointerout', (e) => {
      if ((e as PointerEvent).relatedTarget) return;
      // Out of the window: the camera eases home.
      this.send({ type: 'pointer', known: false, x: 0, y: 0 });
    });
    on(host, 'pointerover', () => this.onLit());
    on(host, 'pointerout', () => this.onLit());
    on(host, 'focusin', () => this.onLit());
    on(host, 'focusout', () => this.onLit());
    // Only while the stage is in sight: scrolled past it, the sky has nothing to draw for a scroll.
    on(
      window,
      'scroll',
      () => {
        if (this.seen) this.send({ type: 'scroll', scrollY: window.scrollY });
      },
      { passive: true },
    );
    for (const type of ['wheel', 'touchmove', 'keydown', 'scroll'])
      on(window, type, () => this.rest(), { passive: true, once: true });
    on(document, 'visibilitychange', () => this.sendEnv());
    on(window, 'focus', () => this.sendEnv());
    on(window, 'blur', () => this.sendEnv());
  }

  /**
   * Play the opening, its clock starting once the page's first frame is on the screen (`go`). The engine is not on this
   * thread, so it needs no quiet moment, but the commit that mounts the stage takes a while to reach the screen (a third
   * of a second in Firefox, recorded frame by frame), and a clock started at the mount had spent the whole gather by
   * then: the first thing seen was the middle of the blast, out of nowhere. The burst's
   * phase is set here too, in the same task as `data-xn-up`, so the words and pictures the first paint kept back
   * (nebula.css) stay back until the bodies are thrown out, instead of showing at their seats for the worker's first
   * frames. The engine sends the same phase when it starts.
   */
  open(): void {
    if (still()) this.rest();
    else this.setPhase('burst');
    window.setTimeout(() => this.rest(), REST_MS);
    this.host.setAttribute('data-xn-up', '');
    this.send({ type: 'open' });
    void painted().then(() => this.send({ type: 'go' }));
  }

  /**
   * Play the closing. As the horizon floods the sky the page's own layer of the same dark rises with it
   * (lib/orbit-dusk.ts), over the head, the controls and anything below the stage, and stays up until the page at `to` is
   * there to be shown. Resolves when that layer is far enough up for the page to be swapped (`SWAP_AT`), by the clock, so
   * a stalled engine cannot hold the navigation; at once when there is nothing to see (Still, the stage out of sight, the
   * tab hidden). The links stay where the reader left them until the page changes.
   */
  collapse(to: string): Promise<void> {
    if (this.collapsing) return this.collapsing;
    const env = this.readEnv();
    if (env.still || !this.seen || document.hidden || !this.attached) return Promise.resolve();
    this.collapsing = new Promise<void>((resolve) => {
      const at = FLOOD_AT + (1 - FLOOD_AT) * SWAP_AT;
      const timer = window.setTimeout(() => this.finishCollapse(), COLLAPSE_MS * env.tempo * at);
      this.collapseDone = () => {
        window.clearTimeout(timer);
        resolve();
      };
    });
    this.send({ type: 'collapse' });
    const ms = COLLAPSE_MS * env.tempo;
    raiseDusk('hole', ms * (1 - FLOOD_AT), ms * FLOOD_AT, appRoute(to));
    return this.collapsing;
  }

  destroy(): void {
    this.gone = true;
    this.rest();
    this.send({ type: 'destroy' });
    this.worker?.terminate();
    this.worker = null;
    this.local = null;
    this.fogWorker?.terminate();
    this.fogWorker = null;
    this.fogJob = null;
    if (this.fogIdle) {
      const w = window as Window & { cancelIdleCallback?: (id: number) => void };
      if (typeof w.cancelIdleCallback === 'function') w.cancelIdleCallback(this.fogIdle);
      window.clearTimeout(this.fogIdle);
      this.fogIdle = 0;
    }
    this.ro.disconnect();
    this.io.disconnect();
    this.mo.disconnect();
    for (const off of this.offs) off();
    this.finishCollapse();
    for (const el of this.links) el?.style.removeProperty('translate');
    this.drift?.style.removeProperty('transform');
    this.host.removeAttribute('data-xn-drawn');
    this.host.removeAttribute('data-xn-phase');
    this.host.removeAttribute('data-xn-live');
    this.host.style.removeProperty('--xn-sky');
  }

  private attachWorker(worker: Worker, init: NebulaIn): void {
    this.worker = worker;
    worker.onmessage = (e: MessageEvent<NebulaOut>) => this.onOut(e.data);
    worker.onerror = (e) => {
      // The canvas is the worker's now and cannot be handed back: the stage stays its CSS dusk with the links at their
      // seats, as it is without script. Reported, so a broken renderer is heard about.
      void orFallback(Promise.reject(new Error(e.message || 'nebula renderer failed')), undefined, {
        source: 'explore-nebula',
      });
      this.finishCollapse();
    };
    const offscreen = this.canvas.transferControlToOffscreen();
    worker.postMessage({ ...init, canvas: offscreen }, [offscreen]);
    this.flushQueue();
  }

  /** No worker can own the canvas: the engine runs here, on the page, as it did before the worker. */
  private async attachLocal(init: NebulaIn): Promise<void> {
    const m = await orFallback(import('./engine'), undefined, { source: 'explore-nebula' });
    if (!m || this.gone || init.type !== 'init') return;
    this.local = new m.Nebula(this.canvas, init.model, init.links, init.env, (message) => this.onOut(message));
    this.flushQueue();
  }

  private flushQueue(): void {
    this.attached = true;
    const queued = this.queue.splice(0);
    for (const { m, transfer } of queued) this.send(m, transfer);
  }

  private send(m: NebulaIn, transfer?: Transferable[]): void {
    if (!this.attached) {
      if (this.gone) return;
      // Only the latest measurement, scroll and pointer matter; everything else is kept in order.
      const replace = m.type === 'layout' || m.type === 'scroll' || m.type === 'pointer' || m.type === 'env';
      const at = replace ? this.queue.findIndex((q) => q.m.type === m.type) : -1;
      if (at >= 0) this.queue[at] = { m, transfer };
      else this.queue.push({ m, transfer });
      return;
    }
    if (this.worker) this.worker.postMessage(m, transfer ?? []);
    else this.local?.receive(m);
  }

  private onOut(m: NebulaOut): void {
    if (this.gone) return;
    switch (m.type) {
      case 'frame':
        this.applyFrame(m.links, m.drift);
        break;
      case 'phase':
        this.setPhase(m.phase);
        break;
      case 'live':
        this.host.toggleAttribute('data-xn-live', m.on);
        break;
      case 'drawn':
        this.host.setAttribute('data-xn-drawn', '');
        break;
      case 'collapsed':
        this.finishCollapse();
        break;
      case 'fog':
        this.paintFog(m.key, m.w, m.h, m.seats);
        break;
      case 'ready':
        break;
    }
  }

  private applyFrame(links: Float32Array | null, drift: [number, number] | null): void {
    if (drift) {
      this.drift?.style.setProperty('transform', `translate3d(${drift[0].toFixed(2)}px,${drift[1].toFixed(2)}px,0)`);
    }
    if (!links) return;
    for (let k = 0; k + 2 < links.length; k += 3) {
      const el = this.links[links[k]!];
      if (el) el.style.translate = `${links[k + 1]!.toFixed(1)}px ${links[k + 2]!.toFixed(1)}px`;
    }
  }

  private setPhase(phase: NebulaPhase): void {
    if (phase) this.host.setAttribute('data-xn-phase', phase);
    else {
      this.host.removeAttribute('data-xn-phase');
      // The words come in cluster by cluster (nebula.css); once they all have, they answer the pointer at once.
      window.setTimeout(() => {
        this.host.setAttribute('data-xn-settled', '');
        this.rest();
      }, WORDS_MS);
    }
  }

  private finishCollapse(): void {
    const done = this.collapseDone;
    this.collapseDone = null;
    done?.();
  }

  private readEnv(): NebulaEnv {
    return {
      seen: this.seen,
      hidden: document.hidden,
      focused: document.hasFocus(),
      still: still(),
      tempo: tempoScale(),
    };
  }

  private sendEnv(): void {
    const env = this.readEnv();
    const e = this.env;
    if (
      env.seen === e.seen &&
      env.hidden === e.hidden &&
      env.focused === e.focused &&
      env.still === e.still &&
      env.tempo === e.tempo
    ) {
      return;
    }
    this.env = env;
    this.send({ type: 'env', env });
  }

  /**
   * Measure the canvas and the stage, inside the ResizeObserver's callback (after layout, so nothing is forced). The sky
   * runs from the top of the shell's frame down to the stage's foot (nebula.css, `--xn-sky`): how tall that is depends
   * on the head above the stage, so it is measured. It sets only the height of the canvas, which is out of flow and
   * whose corner is fixed at the frame's: nothing moves. Until it is written the frame's own background is the same dusk
   * (nebula.css), so nothing flashes either.
   */
  private measure(): void {
    if (this.gone) return;
    const cr = this.canvas.getBoundingClientRect();
    const hr = this.host.getBoundingClientRect();
    const scrollY = window.scrollY;
    const sky = Math.max(0, Math.round(hr.bottom - cr.top));
    if (sky !== this.sky) {
      this.sky = sky;
      // The canvas grows to it (its height is the only thing that changes, out of flow), so its size is read after.
      this.host.style.setProperty('--xn-sky', `${sky}px`);
    }
    const layout: NebulaLayout = {
      w: this.canvas.clientWidth,
      h: this.canvas.clientHeight,
      dpr: window.devicePixelRatio || 1,
      sx: Math.round(hr.left - cr.left),
      sy: Math.round(hr.top - cr.top),
      sw: this.host.clientWidth,
      sh: this.host.clientHeight,
      canvasLeft: cr.left,
      canvasTop: cr.top + scrollY,
      hostTop: hr.top + scrollY,
      hostH: Math.max(1, hr.height),
      scrollY,
    };
    this.send({ type: 'layout', layout });
  }

  private onLit(): void {
    // After the event has settled the hover and focus states, read which clusters are lit, as the stylesheet does.
    queueMicrotask(() => {
      if (this.gone) return;
      const next = new Set<HubId>();
      const hovered = this.host.querySelectorAll<HTMLElement>('[data-hub]:hover, [data-hub]:focus-within');
      for (const el of Array.from(hovered)) next.add(el.dataset.hub as HubId);
      const hubs = [...next].sort();
      const key = hubs.join(',');
      if (key === this.litKey) return;
      this.litKey = key;
      this.send({ type: 'lit', hubs });
    });
  }

  // ── The sky's painting ───────────────────────────────────────────────────────────────────────────────────────────

  /** The engine asked for the sky at this size: paint it in the painter's worker, or in idle slices on the page. */
  private paintFog(key: string, w: number, h: number, seats: FogSeat[]): void {
    this.fogKey = key;
    this.fogAsk = { key, w, h, seats };
    this.fogJob = null;
    const id = ++this.fogReq;
    const worker = this.startFogWorker();
    if (worker) {
      worker.postMessage({ id, w, h, seats });
      return;
    }
    this.fogJob = paintFogSteps((fw, fh) => this.surface(fw, fh), w, h, seats);
    this.idleFog();
  }

  /** The painter's worker: the one kept warm from the link's intent, or a new one; ended when it answers. */
  private startFogWorker(): Worker | null {
    if (this.fogWorker) return this.fogWorker;
    if (this.fogBroken || typeof Worker === 'undefined' || typeof OffscreenCanvas === 'undefined') return null;
    try {
      const worker = this.takeFogWorker() ?? startFog();
      if (!worker) {
        this.fogBroken = true;
        return null;
      }
      worker.onmessage = (e: MessageEvent<FogReply>) => this.onFogReply(e.data);
      worker.onerror = () => this.fogFailed();
      this.fogWorker = worker;
      return worker;
    } catch {
      this.fogBroken = true;
      return null;
    }
  }

  private onFogReply({ id, image }: FogReply): void {
    if (this.gone || id !== this.fogReq) {
      image?.close();
      return;
    }
    if (!image) {
      this.fogFailed();
      return;
    }
    this.fogWorker?.terminate();
    this.fogWorker = null;
    this.deliverFog(this.fogKey, image);
  }

  /** The worker could not paint: paint the same request on the page instead. */
  private fogFailed(): void {
    this.fogWorker?.terminate();
    this.fogWorker = null;
    this.fogBroken = true;
    const ask = this.fogAsk;
    if (!this.gone && ask) this.paintFog(ask.key, ask.w, ask.h, ask.seats);
  }

  private surface(w: number, h: number): HTMLCanvasElement {
    const c = document.createElement('canvas');
    c.width = w;
    c.height = h;
    return c;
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
    if (!r.done) return;
    this.fogJob = null;
    const key = this.fogKey;
    const painted = r.value;
    if (this.worker && !(painted instanceof OffscreenCanvas)) {
      // Painted on the page for a worker's engine: handed over as a bitmap, transferred, not copied.
      void createImageBitmap(painted).then((image) => {
        if (this.gone || key !== this.fogKey) image.close();
        else this.deliverFog(key, image);
      });
      return;
    }
    this.deliverFog(key, painted);
  }

  private deliverFog(key: string, image: FogImage): void {
    this.send({ type: 'fog', key, image }, image instanceof ImageBitmap && this.worker ? [image] : undefined);
  }
}
