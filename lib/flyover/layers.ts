/**
 * The host, its drawing layers and the tail (FR-6; plan §Layers, validation V-2, V-3).
 *
 * `SiteShell` renders two empty `hidden` markers: the host directly before the frame and the tail after the floating
 * actions. Activating the flyover un-hides both and puts the four drawing layers (`floor`, `under`, `margin`, `over`:
 * each `aria-hidden` and `inert`, never positioned against anything but the initial containing block, never fixed or
 * sticky) in the host, and the `hud` layer and the one polite live region in the tail. The host and the tail are NOT
 * hidden or inert themselves: an `aria-hidden` or `inert` ancestor cannot be undone by a descendant, so a hidden host
 * would silence the live region and disable the game's buttons (V-2).
 *
 * A drawing plane is a node a family asks for with `plane({...})`: an `svg`, a `canvas` whose backing store follows
 * `devicePixelRatio` (REF-N12) or a `div`, anchored at a document rectangle and posed by `geometry.planeMatrix` like
 * any content plane (P-5). Everything made here is removed on `deactivate()`.
 *
 * Styles (position, z-order, overflow, the visually hidden live region) are in the lazy `components/flyover/flyover.css`
 * under `fly-*` class names; only geometry (numbers and the matrix) is written inline, on nodes the flyover made.
 */
import type { Camera, DrawingPlane, DrawingPlaneSpec, Geometry, LayerId, Pose, Viewport } from './types';
import type { StyleSaver } from './styles';

const SVG_NS = 'http://www.w3.org/2000/svg';
const DRAWING_LAYERS = ['floor', 'under', 'margin', 'over'] as const;
/** How long an announcement stays in the tail after the engine has stopped, ms (a screen reader needs the node). */
export const ANNOUNCE_LINGER_MS = 4000;
const ANNOUNCE_DELAY_MS = 60;

export interface LayersOptions {
  win: Window;
  doc: Document;
  saver: StyleSaver;
}

interface DrawingRec extends DrawingPlane {
  layer: LayerId;
  owner: string;
  pose: Pose;
  lastMatrix: string;
  dpr: number;
  billboard: boolean;
}

export interface Layers {
  /** Un-hide the host and the tail, create the layers. False when the shell markers are missing. */
  activate(): boolean;
  /** Remove every node and write made here. `keepLive` leaves the tail and its live region for a closing announcement. */
  deactivate(keepLive: boolean): void;
  readonly active: boolean;
  layer(id: LayerId): HTMLElement | null;
  host(): HTMLElement | null;
  plane(spec: DrawingPlaneSpec, owner: string): DrawingPlane;
  removeOwner(owner: string): void;
  /** Write the layer boxes (document height) and follow a devicePixelRatio change. */
  layout(vp: Viewport, docHeight: number): void;
  /** Write every drawing plane's matrix. */
  pose(geometry: Geometry, cam: Camera, vp: Viewport): void;
  announce(text: string): void;
  /** End a lingering announcement: remove the live region and hide the tail again. */
  dropLive(): void;
  planeCount(): number;
}

export function createLayers(opts: LayersOptions): Layers {
  const { win, doc } = opts;
  let host: HTMLElement | null = null;
  let tail: HTMLElement | null = null;
  let hostHidden: string | null = null;
  let tailHidden: string | null = null;
  let live: HTMLElement | null = null;
  let hud: HTMLElement | null = null;
  let announceTimer: number | null = null;
  let lingerTimer: number | null = null;
  let active = false;
  let docHeight = 0;
  let dpr = 1;
  const layers = new Map<LayerId, HTMLElement>();
  const planes = new Set<DrawingRec>();

  const full = (p: Partial<Pose> | undefined): Pose => ({ lift: 0, stand: 0, yaw: 0, raise: 0, ...p });

  function sizeCanvas(rec: DrawingRec): void {
    const canvas = rec.el as HTMLCanvasElement;
    const w = Math.max(1, Math.round(rec.rect.w * dpr));
    const h = Math.max(1, Math.round(rec.rect.h * dpr));
    if (canvas.width !== w) canvas.width = w;
    if (canvas.height !== h) canvas.height = h;
    rec.dpr = dpr;
    rec.ctx2d?.setTransform(dpr, 0, 0, dpr, 0, 0);
  }

  function writeRect(rec: DrawingRec): void {
    const s = (rec.el as HTMLElement).style;
    s.left = `${rec.rect.x}px`;
    s.top = `${rec.rect.y}px`;
    s.width = `${rec.rect.w}px`;
    s.height = `${rec.rect.h}px`;
    if (rec.el.tagName.toLowerCase() === 'canvas') sizeCanvas(rec);
  }

  function ensureLive(): HTMLElement | null {
    if (!tail) return null;
    if (!live) {
      live = doc.createElement('output');
      live.className = 'fly-live';
      live.setAttribute('data-fly-live', '');
      live.setAttribute('aria-live', 'polite');
      tail.appendChild(live);
    }
    return live;
  }

  const api: Layers = {
    get active() {
      return active;
    },

    activate() {
      host = doc.querySelector('[data-flyover-host]');
      const adopted = tail !== null;
      if (!adopted) tail = doc.querySelector('[data-flyover-tail]');
      if (!host || !tail) return false;
      hostHidden = host.getAttribute('hidden');
      host.removeAttribute('hidden');
      if (!adopted) {
        // A tail still lingering from the last announcement keeps the `hidden` value it was first given.
        tailHidden = tail.getAttribute('hidden');
        tail.removeAttribute('hidden');
      }
      for (const id of DRAWING_LAYERS) {
        const el = doc.createElement('div');
        el.className = 'fly-layer';
        el.setAttribute('data-fly-layer', id);
        el.setAttribute('aria-hidden', 'true');
        el.setAttribute('inert', '');
        host.appendChild(el);
        layers.set(id, el);
      }
      hud = doc.createElement('div');
      hud.className = 'fly-layer fly-hud';
      hud.setAttribute('data-fly-layer', 'hud');
      tail.appendChild(hud);
      layers.set('hud', hud);
      if (lingerTimer !== null) {
        win.clearTimeout(lingerTimer);
        lingerTimer = null;
      }
      ensureLive();
      doc.documentElement.setAttribute('data-flyover-active', '');
      active = true;
      return true;
    },

    deactivate(keepLive) {
      for (const rec of [...planes]) rec.remove();
      for (const el of layers.values()) el.remove();
      layers.clear();
      hud = null;
      // The next activation makes new layer nodes: their height must be written on its first layout.
      docHeight = 0;
      doc.documentElement.removeAttribute('data-flyover-active');
      if (host) {
        if (hostHidden !== null) host.setAttribute('hidden', hostHidden);
        host = null;
      }
      active = false;
      if (keepLive && live && tail) {
        // The tail stays visible for the announcement, then api.dropLive() puts it back.
        if (lingerTimer !== null) win.clearTimeout(lingerTimer);
        lingerTimer = win.setTimeout(() => api.dropLive(), ANNOUNCE_LINGER_MS);
      } else api.dropLive();
    },

    layer: (id) => layers.get(id) ?? null,
    host: () => host,

    plane(spec, owner) {
      const parent = layers.get(spec.layer);
      if (!parent) throw new Error(`flyover: no layer ${spec.layer}`);
      const el: HTMLElement | SVGSVGElement | HTMLCanvasElement =
        spec.kind === 'svg'
          ? (doc.createElementNS(SVG_NS, 'svg') as SVGSVGElement)
          : spec.kind === 'canvas'
            ? doc.createElement('canvas')
            : doc.createElement('div');
      el.setAttribute('class', 'fly-plane');
      if (spec.kind === 'svg') el.setAttribute('aria-hidden', 'true');
      const rec: DrawingRec = {
        el,
        ctx2d: spec.kind === 'canvas' ? (el as HTMLCanvasElement).getContext('2d') : null,
        rect: { ...spec.rect },
        layer: spec.layer,
        owner,
        pose: full(spec.pose),
        lastMatrix: '',
        dpr,
        billboard: spec.billboard === true,
        setPose(p) {
          rec.pose = { ...rec.pose, ...p };
          rec.lastMatrix = '';
        },
        setRect(r) {
          rec.rect = { ...r };
          rec.lastMatrix = '';
          writeRect(rec);
        },
        remove() {
          planes.delete(rec);
          el.remove();
        },
      };
      writeRect(rec);
      parent.appendChild(el);
      planes.add(rec);
      return rec;
    },

    removeOwner(owner) {
      for (const rec of [...planes]) if (rec.owner === owner) rec.remove();
    },

    layout(vp, height) {
      dpr = vp.dpr;
      if (height !== docHeight) {
        docHeight = height;
        for (const el of layers.values()) el.style.height = `${height}px`;
      }
      for (const rec of planes) {
        if (rec.dpr !== dpr && rec.el.tagName.toLowerCase() === 'canvas') sizeCanvas(rec);
      }
    },

    pose(geometry, cam, vp) {
      for (const rec of planes) {
        const m = geometry.planeMatrix(rec.rect, rec.pose, cam, vp);
        if (m !== rec.lastMatrix) {
          (rec.el as HTMLElement).style.transform = m;
          rec.lastMatrix = m;
        }
      }
    },

    announce(text) {
      const region = ensureLive();
      if (!region) return;
      if (announceTimer !== null) win.clearTimeout(announceTimer);
      region.textContent = '';
      announceTimer = win.setTimeout(() => {
        announceTimer = null;
        region.textContent = text;
      }, ANNOUNCE_DELAY_MS);
      if (!active) {
        // Stopped: the announcement outlives the engine for a few seconds, then the tail goes back to how it was.
        if (lingerTimer !== null) win.clearTimeout(lingerTimer);
        lingerTimer = win.setTimeout(() => api.dropLive(), ANNOUNCE_LINGER_MS);
      }
    },

    dropLive() {
      if (announceTimer !== null) {
        win.clearTimeout(announceTimer);
        announceTimer = null;
      }
      if (lingerTimer !== null) {
        win.clearTimeout(lingerTimer);
        lingerTimer = null;
      }
      live?.remove();
      live = null;
      if (tail) {
        if (tailHidden !== null) tail.setAttribute('hidden', tailHidden);
        tail = null;
      }
    },

    planeCount: () => planes.size,
  };
  return api;
}
