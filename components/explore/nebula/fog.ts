/**
 * The nebula's painted sky (./engine.ts): the palette it shares with the engine, and the painter. It is painted once per
 * size, in `./fog.worker.ts` where the browser has `OffscreenCanvas` in workers, so its ~6,600 brush strokes never hold
 * up a frame; elsewhere on the main thread in slices (`FOG_SLICE` strokes each) in idle moments. Pure: no DOM but the
 * surfaces it is handed, so the worker and the page paint the same picture.
 */
import { mulberry32 } from '@/lib/core/rng';

export type Rgb = readonly [number, number, number];

/** The paint the dusk sky is laid in with: lavender, periwinkle, dusty rose, peach, butter, mint, powder blue, mauve. */
export const SKY: readonly Rgb[] = [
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
export const DUSK: Rgb = [58, 52, 96];
/** The black hole's horizon (`--nebula-hole`, tokens-themes.css): the dark the closing leaves the page in. */
export const HOLE: Rgb = [26, 20, 40];
/** Cream: the lit side of a body, the stars, a spark. */
export const CREAM: Rgb = [255, 244, 226];
export const mix = (a: Rgb, b: Rgb, t: number): Rgb => [
  a[0] + (b[0] - a[0]) * t,
  a[1] + (b[1] - a[1]) * t,
  a[2] + (b[2] - a[2]) * t,
];
export const rgba = (c: Rgb, a: number) => `rgba(${c[0]},${c[1]},${c[2]},${a})`;

/** Strokes per slice of the sky's painting. */
export const FOG_SLICE = 250;

/** A planet's seat on the half-size painting, and its colour. */
export interface FogSeat {
  x: number;
  y: number;
  c: Rgb;
}

type Ctx2D = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
/** A canvas the painter can draw on: an element on the page, an `OffscreenCanvas` in the worker. */
export type FogSurface = HTMLCanvasElement | OffscreenCanvas;
export type MakeSurface = (w: number, h: number) => FogSurface;

/** The painting's size for a sky `w` by `h` CSS pixels: half of it, and never under 64. */
export const fogSize = (w: number, h: number) => ({
  fw: Math.max(64, Math.round(w / 2)),
  fh: Math.max(64, Math.round(h / 2)),
});

/**
 * The sky, painted at half the sky's size as an oil painting of a dusk: a soft underpainting of pastel clouds with a
 * pool of each planet's colour round its seat, then short curved brush strokes laid along a swirling flow (the gas
 * turning round the bodies), each taking the paint under it, nudged towards the palette; a second pass of thinner,
 * paler strokes for the ridges of the paint; then the weave of a canvas and a warm, faded vignette, for the feel of an
 * old painting. Seeded, so it is the same picture on every visit. About 5,000 strokes per size (one `getImageData` of
 * the underpainting, on a surface the browser keeps in memory for it, to colour them). Yields every `FOG_SLICE` strokes.
 */
export function* paintFogSteps(
  make: MakeSurface,
  w: number,
  h: number,
  seats: readonly FogSeat[],
): Generator<void, FogSurface, void> {
  const { fw, fh } = fogSize(w, h);
  const c = make(fw, fh);
  // `willReadFrequently`: the one readback below stays in memory instead of stalling a GPU canvas to copy it back.
  const g = c.getContext('2d', { willReadFrequently: true }) as Ctx2D;
  const rand = mulberry32(0xc10d);
  // The ground, so no canvas shows between the strokes.
  const ground = g.createLinearGradient(0, 0, 0, fh);
  ground.addColorStop(0, rgba(mix(DUSK, SKY[1]!, 0.25), 1));
  ground.addColorStop(0.6, rgba(mix(DUSK, SKY[7]!, 0.4), 1));
  ground.addColorStop(1, rgba(mix(DUSK, SKY[2]!, 0.45), 1));
  g.fillStyle = ground;
  g.fillRect(0, 0, fw, fh);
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
  const weave = make(96, 96);
  const wg = weave.getContext('2d') as Ctx2D;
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
  const vignette = g.createRadialGradient(
    fw / 2,
    fh / 2,
    Math.min(fw, fh) * 0.35,
    fw / 2,
    fh / 2,
    Math.max(fw, fh) * 0.75,
  );
  vignette.addColorStop(0, 'rgba(40,28,52,0)');
  vignette.addColorStop(1, 'rgba(40,28,52,0.55)');
  g.fillStyle = vignette;
  g.fillRect(0, 0, fw, fh);
  return c;
}

/** The worker's protocol: one painting asked for, one returned (`id` drops a stale answer after a resize). */
export interface FogRequest {
  id: number;
  w: number;
  h: number;
  seats: FogSeat[];
}
export interface FogReply {
  id: number;
  image: ImageBitmap | null;
}
