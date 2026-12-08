/**
 * Explore's web, drawn in the edition's colours (docs/superpowers/specs/2026-12-05-explore-edition-and-feed-world-design.md,
 * "Goals"): blue hairline spokes from each hub to its leaves and its dust, the lit cluster's spokes running green out of
 * the hub, small dots for the dust and for leaves with no picture, a round droplet for each hub (Meniscus: the
 * same circle as `.xi-hub__mark`, not the edition's square), and faint long ties between hubs. Labels and thumbnails are
 * the page's links (`ExploreIndex`), never drawn here, so the canvas draws no text and no picture.
 *
 * Pure: it reads the model and writes to the context it is given, nothing else. Its points are the model's seats while
 * the web is at rest and the simulation's live positions (`./sim`) while a dragged node is moving it. The stage
 * (`./stage`) sizes the canvas and sets the context's transform to CSS pixels.
 */
import { TALL_H, WIDE_H, type ExploreIndexModel, type HubId } from '@/lib/explore-index';
import { homeNodes, type Layout, type WebNodes } from './nodes';

export type { Layout };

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

/** The node indices `start` to `start + count - 1`. */
const range = (start: number, count: number): number[] => Array.from({ length: count }, (_, i) => start + i);

/** Spokes at rest, dust spokes, the hub-to-hub ties and the cross lines, as alpha over `--xw-spoke`. */
const ALPHA = { spoke: 0.62, dust: 0.42, tie: 0.32, cross: 0.2 } as const;
/** The other clusters while one is lit: the stylesheet's dim (`.xi-cluster` at 0.3). */
const DIM = 0.3;

/**
 * Draws the web. The context's transform must be CSS pixels; the box is cleared first. `lit` holds the hubs the reader
 * is pointing at or focused on, on the map or in the index (their clusters run green and the rest dim); empty, none.
 * Every point comes from `nodes`: the model's own seats by default, or the simulation's live positions (`./sim`).
 */
export function drawWeb(
  g: CanvasRenderingContext2D,
  model: ExploreIndexModel,
  camera: Camera,
  lit: ReadonlySet<HubId>,
  palette: Palette,
  view: View,
  nodes: WebNodes = homeNodes(model, view.layout),
): void {
  const { k, ox, oy } = projection(view, camera);
  const X = (n: number) => ox + nodes.x[n]! * k;
  const Y = (n: number) => oy + nodes.y[n]! * k;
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
    g.moveTo(X(i), Y(i));
    g.lineTo(X(j), Y(j));
  }
  g.stroke();
  g.globalAlpha = ALPHA.cross * (lit.size > 0 ? DIM : 1);
  g.beginPath();
  for (const [a, b] of nodes.cross) {
    g.moveTo(X(a), Y(a));
    g.lineTo(X(b), Y(b));
  }
  g.stroke();

  // Marks are sized as the links' own marks are (`.xi-hub__mark`, `.xi-leaf__dot`: clamps on the map's width).
  // The hub droplet: `.xi-hub__mark` is clamp(7px, 0.8cqi, 10px) of the map's width.
  const hubR = (Math.min(10, Math.max(7, view.width * 0.008)) * Math.sqrt(camera.scale)) / 2;
  const dot = Math.min(6, Math.max(4, view.width * 0.0045)) * Math.sqrt(camera.scale);
  const grain = Math.min(2.2, Math.max(1.5, view.width * 0.0022)) * Math.sqrt(camera.scale);

  // The lit clusters last, over the rest.
  const order = model.hubs.map((hub, i) => i);
  order.sort((a, b) => Number(lit.has(model.hubs[a]!.id)) - Number(lit.has(model.hubs[b]!.id)));
  for (const i of order) {
    const hub = model.hubs[i]!;
    const dust = range(nodes.dustStart[i]!, nodes.dustCount[i]!);
    const leaves = range(nodes.leafStart[i]!, nodes.leafCount[i]!);
    const on = lit.has(hub.id);
    const a = lit.size > 0 && !on ? DIM : 1;
    const hx = X(i);
    const hy = Y(i);
    if (on) {
      // Green out of the hub, blue at the far end, as the edition's lit cluster.
      for (const p of [...dust, ...leaves]) {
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
      for (const p of leaves) {
        g.moveTo(hx, hy);
        g.lineTo(X(p), Y(p));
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
    hub.leaves.forEach((leaf, j) => {
      if (leaf.image) return;
      const p = leaves[j]!;
      g.moveTo(X(p) + dot / 2, Y(p));
      g.arc(X(p), Y(p), dot / 2, 0, Math.PI * 2);
    });
    g.fill();
    g.beginPath();
    g.arc(hx, hy, hubR, 0, Math.PI * 2);
    g.fill();
  }
  g.globalAlpha = 1;
}
