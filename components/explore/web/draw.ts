/**
 * Explore's web, drawn in the edition's colours (docs/superpowers/specs/2026-12-05-explore-edition-and-feed-world-design.md,
 * "Goals"): blue hairline spokes from each hub to its leaves and its dust, the lit cluster's spokes running green out of
 * the hub, small blue dots for the dust and for leaves with no picture, a blue square for each hub, and faint long ties
 * between hubs. Labels and thumbnails are the page's links (`ExploreIndex`), never drawn here, so the canvas draws no
 * text and no picture. Behind Explore's sections, where no link sits over the canvas, a leaf with a picture is drawn as
 * its small outlined box, empty (`View.boxes`).
 *
 * Pure: it reads the model and writes to the context it is given, nothing else. The stage (`./stage`) sizes the canvas
 * and sets the context's transform to CSS pixels.
 */
import {
  SECTION_ZOOM,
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
  /** The labels' white: the outline of a picture's box. */
  label: string;
}

/** The box being drawn, in CSS pixels, and which of the model's two layouts it shows. */
export interface View {
  width: number;
  height: number;
  layout: Layout;
  /** Draw each leaf with a picture as its outlined box: there is no link over the canvas to show it (the sections). */
  boxes?: boolean;
}

export const spaceHeight = (layout: Layout): number => (layout === 'wide' ? WIDE_H : TALL_H);

/** The whole space in the box: what the hero shows. */
export function wholeCamera(layout: Layout): Camera {
  return { x: 500, y: spaceHeight(layout) / 2, scale: 1 };
}

/**
 * Model units to CSS pixels, as `px = ox + x * k`, `py = oy + y * k`: one scale on both axes, so a burst stays round
 * on a box of any shape, with the camera's point at the box's centre. With the whole camera the space spans the box's
 * width and is centred from top to bottom (`k = W / 1000`), exactly as the links (`left: calc(50% + (var(--x) - 500) *
 * var(--k))`, `--k` the width over 1000) and the SVG (a box of the space's shape, centred) place it, so a drawn point
 * sits under its link. The map is never wider than its space (explore-index.css, `.xi-node`), so this is the fit
 * `xMidYMid meet` makes.
 */
export function projection(view: View, camera: Camera): { k: number; ox: number; oy: number } {
  const k = (view.width / 1000) * camera.scale;
  return { k, ox: view.width / 2 - camera.x * k, oy: view.height / 2 - camera.y * k };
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
    label: css.getPropertyValue('--xw-label').trim(),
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
 * Draws the web. The context's transform must be CSS pixels; the box is cleared first. `lit` holds the hubs the reader
 * is pointing at or focused on, on the map or in the index (their clusters run green and the rest dim); empty, none.
 */
export function drawWeb(
  g: CanvasRenderingContext2D,
  model: ExploreIndexModel,
  camera: Camera,
  lit: ReadonlySet<HubId>,
  palette: Palette,
  view: View,
): void {
  const { k, ox, oy } = projection(view, camera);
  const X = (p: Point) => ox + p.x * k;
  const Y = (p: Point) => oy + p.y * k;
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
  g.globalAlpha = ALPHA.cross * (lit.size > 0 ? DIM : 1);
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
  const box = Math.min(17, Math.max(11, view.width * 0.014)) * Math.sqrt(camera.scale);

  // The lit clusters last, over the rest.
  const order = model.hubs.map((hub, i) => i);
  order.sort((a, b) => Number(lit.has(model.hubs[a]!.id)) - Number(lit.has(model.hubs[b]!.id)));
  for (const i of order) {
    const hub = model.hubs[i]!;
    const dust = geo.dust[i]!;
    const on = lit.has(hub.id);
    const a = lit.size > 0 && !on ? DIM : 1;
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
    if (view.boxes) {
      // A picture's box (`.xi-leaf__box`: 1px white around a 2px inset), as the hero's links draw it, with no picture.
      g.strokeStyle = palette.label;
      g.beginPath();
      for (const leaf of hub.leaves) {
        if (!leaf.image) continue;
        g.rect(X(leaf[L]) - box / 2, Y(leaf[L]) - box / 2, box, box);
      }
      g.stroke();
    }
  }
  g.globalAlpha = 1;
}

/** How far each section has arrived, 0 to 1, and the camera and lit hub that follow from it (`sectionCamera`). */
export interface SectionView {
  camera: Camera;
  lit: HubId | null;
}

/**
 * The camera behind Explore's sections (the stage's `'sections'` mode), from where each section's top is (`tops`, in
 * CSS pixels from the top of the canvas's box, in `model.hubs` order) and the box's height. A section arrives over one
 * box height: 0 while its top is at or below the box's foot, 1 once it reaches the box's top, so it is halfway as its
 * top crosses the middle. Meanwhile the camera eases from where the section before it left it (the whole web, for the
 * first) to its hub at `SECTION_ZOOM`, centred, pulling back toward the whole web midway between two hubs so the move
 * reads as a flight across the map rather than a pan at full zoom. The section's hub is lit from the middle on, and the
 * section before it until then. Pure: the same positions always give the same camera.
 */
export function sectionCamera(model: ExploreIndexModel, tops: readonly number[], height: number): SectionView {
  const whole = wholeCamera('wide');
  let i = -1;
  let p = 0;
  for (let j = 0; j < Math.min(tops.length, model.hubs.length); j++) {
    const q = height > 0 ? Math.min(1, Math.max(0, (height - tops[j]!) / height)) : 0;
    if (q <= 0) break;
    i = j;
    p = q;
  }
  if (i < 0) return { camera: whole, lit: null };
  const at = (j: number): Camera => {
    const hub = model.hubs[j];
    return hub ? { x: hub.wide.x, y: hub.wide.y, scale: SECTION_ZOOM } : whole;
  };
  const a = at(i - 1);
  const b = at(i);
  const e = p * p * (3 - 2 * p);
  const dip = Math.max(0, Math.min(a.scale, b.scale) - 1.3) * Math.sin(Math.PI * e);
  return {
    camera: { x: a.x + (b.x - a.x) * e, y: a.y + (b.y - a.y) * e, scale: a.scale + (b.scale - a.scale) * e - dip },
    lit: p >= 0.5 ? model.hubs[i]!.id : i > 0 ? model.hubs[i - 1]!.id : null,
  };
}
