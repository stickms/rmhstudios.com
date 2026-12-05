/**
 * Explore's web, drawn in the edition's colours (docs/superpowers/specs/2026-12-05-explore-edition-and-feed-world-design.md,
 * "Goals"): blue hairline spokes from each hub to its leaves and its dust, the lit cluster's spokes running green out of
 * the hub, small blue dots for the dust and for leaves with no picture, a blue square for each hub, and faint long ties
 * between hubs. Labels and thumbnails are the page's links (`ExploreIndex`), never drawn here, so the canvas draws no
 * text and no picture.
 *
 * Pure: it reads the model and writes to the context it is given, nothing else. The stage (`./stage`) sizes the canvas
 * and sets the context's transform to CSS pixels.
 */
import {
  TALL_H,
  WIDE_H,
  dustPoints,
  hash,
  type ExploreIndexModel,
  type HubId,
  type IndexHub,
  type Point,
} from '@/lib/explore-index';

export type Layout = 'wide' | 'tall';

/** Where the view looks, in model units (1000 by `WIDE_H` or `TALL_H`): the point at the box's centre, and a zoom. */
export type Camera = { x: number; y: number; scale: number };

/** The `--xw-*` palette, read once from the canvas's computed style. */
export interface Palette {
  hub: string;
  spoke: string;
  lit: string;
}

/** The box being drawn, in CSS pixels, and which of the model's two layouts it shows. */
export interface View {
  width: number;
  height: number;
  layout: Layout;
}

export const spaceHeight = (layout: Layout): number => (layout === 'wide' ? WIDE_H : TALL_H);

/** The whole space in the box: what the hero shows. */
export function wholeCamera(layout: Layout): Camera {
  return { x: 500, y: spaceHeight(layout) / 2, scale: 1 };
}

/**
 * Model units to CSS pixels, as `px = ox + x * kx`, `py = oy + y * ky`. With the whole camera this is `x / 1000` of
 * the box's width and `y / H` of its height: the links' percentages (`left: calc(var(--x) / 1000 * 100%)`) and the
 * SVG's viewBox under `preserveAspectRatio="none"`, so a drawn point sits exactly under its link.
 */
export function projection(view: View, camera: Camera): { kx: number; ky: number; ox: number; oy: number } {
  const kx = (view.width / 1000) * camera.scale;
  const ky = (view.height / spaceHeight(view.layout)) * camera.scale;
  return { kx, ky, ox: view.width / 2 - camera.x * kx, oy: view.height / 2 - camera.y * ky };
}

/**
 * Reads the palette from the canvas's computed `--xw-*` values. Null when this engine's canvas does not take the
 * palette's colour syntax (oklch; every engine that draws the panel's oklch in CSS takes it in canvas too): the stage
 * then leaves the SVG as the web.
 */
export function readPalette(canvas: HTMLCanvasElement, g: CanvasRenderingContext2D): Palette | null {
  const css = getComputedStyle(canvas);
  const palette: Palette = {
    hub: css.getPropertyValue('--xw-hub').trim(),
    spoke: css.getPropertyValue('--xw-spoke').trim(),
    lit: css.getPropertyValue('--xw-lit').trim(),
  };
  for (const colour of Object.values(palette)) {
    g.fillStyle = 'transparent';
    const before = g.fillStyle;
    g.fillStyle = colour;
    if (!colour || g.fillStyle === before) return null;
  }
  return palette;
}

/** Per hub, in one layout: its dust, and the leaves that throw a faint line to the nearest other hub. */
interface Geometry {
  dust: Point[][];
  cross: Array<[Point, Point]>;
}

const geometry = new WeakMap<ExploreIndexModel, Partial<Record<Layout, Geometry>>>();

/**
 * The edition's web is crossed by faint lines from a node to a hub that is not its own. One leaf in three (fixed by its
 * key) throws one to the hub nearest it.
 */
function geometryOf(model: ExploreIndexModel, layout: Layout): Geometry {
  const byLayout = geometry.get(model) ?? {};
  geometry.set(model, byLayout);
  return (byLayout[layout] ??= {
    dust: model.hubs.map((hub) => dustPoints(hub, layout)),
    cross: model.hubs.flatMap((hub) =>
      hub.leaves.flatMap((leaf): Array<[Point, Point]> => {
        if (hash(`${hub.id}:${leaf.key}:cross`) % 3 !== 0) return [];
        let best: IndexHub | undefined;
        let d = Infinity;
        for (const other of model.hubs) {
          if (other === hub) continue;
          const e = Math.hypot(other[layout].x - leaf[layout].x, other[layout].y - leaf[layout].y);
          if (e < d) {
            d = e;
            best = other;
          }
        }
        return best ? [[leaf[layout], best[layout]]] : [];
      }),
    ),
  });
}

/** Spokes at rest, dust spokes, the hub-to-hub ties and the cross lines, as alpha over `--xw-spoke`. */
const ALPHA = { spoke: 0.62, dust: 0.42, tie: 0.32, cross: 0.2 } as const;
/** The other clusters while one is lit: the stylesheet's dim (`.xi-cluster` at 0.3). */
const DIM = 0.3;

/**
 * Draws the web. The context's transform must be CSS pixels; the box is cleared first. `lit` is the hub the reader is
 * pointing at or focused on (its cluster runs green and the rest dim), or null.
 */
export function drawWeb(
  g: CanvasRenderingContext2D,
  model: ExploreIndexModel,
  camera: Camera,
  lit: HubId | null,
  palette: Palette,
  view: View,
): void {
  const { kx, ky, ox, oy } = projection(view, camera);
  const X = (p: Point) => ox + p.x * kx;
  const Y = (p: Point) => oy + p.y * ky;
  const geo = geometryOf(model, view.layout);
  const L = view.layout;
  g.clearRect(0, 0, view.width, view.height);
  // A hairline: one pixel on a 1x screen, and finer than one CSS pixel where the screen has the pixels for it (the
  // context's scale is the clamped DPR).
  g.lineWidth = Math.max(0.75, 1 / g.getTransform().a);
  g.lineCap = 'round';

  // The faint lines first, under everything: hub to hub, and the odd leaf to a neighbouring hub.
  g.strokeStyle = palette.spoke;
  g.globalAlpha = ALPHA.tie;
  g.beginPath();
  for (const [i, j] of model.ties) {
    const a = model.hubs[i]![L];
    const b = model.hubs[j]![L];
    g.moveTo(X(a), Y(a));
    g.lineTo(X(b), Y(b));
  }
  g.stroke();
  g.globalAlpha = ALPHA.cross * (lit ? DIM : 1);
  g.beginPath();
  for (const [a, b] of geo.cross) {
    g.moveTo(X(a), Y(a));
    g.lineTo(X(b), Y(b));
  }
  g.stroke();

  // Marks are sized as the links' own marks are (`.xi-hub__mark`, `.xi-leaf__dot`: clamps on the map's width).
  const square = Math.min(9, Math.max(6, view.width * 0.0075)) * Math.sqrt(camera.scale);
  const dot = Math.min(6, Math.max(4, view.width * 0.0045)) * Math.sqrt(camera.scale);
  const grain = Math.min(2.2, Math.max(1.5, view.width * 0.0022)) * Math.sqrt(camera.scale);

  // The lit cluster last, over the rest.
  const order = model.hubs.map((hub, i) => i);
  if (lit) order.sort((a, b) => Number(model.hubs[a]!.id === lit) - Number(model.hubs[b]!.id === lit));
  for (const i of order) {
    const hub = model.hubs[i]!;
    const dust = geo.dust[i]!;
    const on = hub.id === lit;
    const a = lit && !on ? DIM : 1;
    const hx = X(hub[L]);
    const hy = Y(hub[L]);
    if (on) {
      // Green out of the hub, blue at the far end, as the edition's lit cluster.
      for (const p of [...dust, ...hub.leaves.map((leaf) => leaf[L])]) {
        const px = X(p);
        const py = Y(p);
        const ramp = g.createLinearGradient(hx, hy, px, py);
        ramp.addColorStop(0, palette.lit);
        ramp.addColorStop(1, palette.spoke);
        g.strokeStyle = ramp;
        g.globalAlpha = 0.95;
        g.beginPath();
        g.moveTo(hx, hy);
        g.lineTo(px, py);
        g.stroke();
      }
    } else {
      g.strokeStyle = palette.spoke;
      g.globalAlpha = ALPHA.dust * a;
      g.beginPath();
      for (const p of dust) {
        g.moveTo(hx, hy);
        g.lineTo(X(p), Y(p));
      }
      g.stroke();
      g.globalAlpha = ALPHA.spoke * a;
      g.beginPath();
      for (const leaf of hub.leaves) {
        g.moveTo(hx, hy);
        g.lineTo(X(leaf[L]), Y(leaf[L]));
      }
      g.stroke();
    }

    // The dust's grains, then the dots of leaves with no picture (a picture's box is the link's), then the hub.
    g.globalAlpha = a;
    g.fillStyle = palette.spoke;
    g.beginPath();
    for (const p of dust) {
      g.moveTo(X(p) + grain, Y(p));
      g.arc(X(p), Y(p), grain, 0, Math.PI * 2);
    }
    g.fill();
    g.fillStyle = palette.hub;
    g.beginPath();
    for (const leaf of hub.leaves) {
      if (leaf.image) continue;
      g.moveTo(X(leaf[L]) + dot / 2, Y(leaf[L]));
      g.arc(X(leaf[L]), Y(leaf[L]), dot / 2, 0, Math.PI * 2);
    }
    g.fill();
    g.fillRect(hx - square / 2, hy - square / 2, square, square);
  }
  g.globalAlpha = 1;
}
