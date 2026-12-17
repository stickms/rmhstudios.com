/**
 * Rebar & Rutabaga on /services, in its maximalist scheme (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md):
 * the display ad's collage and the two picture cards of its panel. Every outline is a torn or organic path from the
 * restaurant's own shape helpers (lib/rebar-rutabaga/organic.ts), every picture one of the restaurant's own cut-outs
 * (public/rebar-rutabaga/collage/index, credited in the CREDITS.md beside them), every colour the restaurant's palette
 * as the hubs' scoped group holds it (app/styles/hub-chips.css, `--rrh-*`).
 *
 * Markup only, so it works in the static document /services is: the drawing and the drift are CSS (services.css for the
 * ad, hub-menu.css for the panel). Everything here is decoration (`aria-hidden`, `alt=""`): the entry's text and the
 * panel's links carry the meaning. The pieces that move have `rrh-m`, which Still stops.
 */
import { blobPath, jitterPolygonCss, polygonCss, ribbonPath, splatPath, starburstPath, tornRectPath } from '@/lib/rebar-rutabaga/organic';

const DIR = '/rebar-rutabaga/collage/index';

/** The nine courses' sphere diameters in millimetres, in running order (lib/rebar-rutabaga/menu.ts; a test compares). */
export const REBAR_DIAMETERS_MM = [2, 26, 22, 38, 30, 6, 34, 28, 8] as const;

/**
 * The nine spheres at true relative size (1 unit = 1 mm), each a lumpy pearl, strung along a sagging line in running
 * order: the ad's one fact. Pearl four, the 38 mm sphere, is the largest and the only filled one in a second colour.
 */
function pearls(): { d: string; big: boolean }[] {
  let x = 4;
  return REBAR_DIAMETERS_MM.map((mm, i) => {
    const r = mm / 2;
    const cx = x + r;
    x += mm + 5;
    const cy = 30 + Math.sin((cx / 230) * Math.PI) * 8 - r * 0.2;
    return { d: blobPath({ seed: 900 + i, cx, cy, r: Math.max(r, 1.6), points: 96, roughness: 0.12, spikes: 0.03 }), big: mm === 38 };
  });
}

interface CutSpec {
  /** File stem in the collage folder. */
  name: string;
  /** The two widths on disk (one for a picture shipped at a single width). */
  widths: readonly [number] | readonly [number, number];
  /** Height over width of the file. */
  ratio: number;
  /** The piece's class: its place, size and motion. */
  cls: string;
  /** Laid out at about this many CSS pixels across, for `sizes`. */
  shown: number;
  /** A torn or blob clip, for a rectangular picture. */
  clip?: string;
}

function Cut({ name, widths, ratio, cls, shown, clip }: CutSpec) {
  const file = (w: number) => (widths.length === 1 ? `${DIR}/${name}.webp` : `${DIR}/${name}-${w}.webp`);
  const w0 = widths[0];
  return (
    <img
      src={file(w0)}
      srcSet={widths.length === 2 ? `${file(widths[0])} ${widths[0]}w, ${file(widths[1])} ${widths[1]}w` : undefined}
      sizes={widths.length === 2 ? `${shown}px` : undefined}
      width={w0}
      height={Math.round(w0 * ratio)}
      alt=""
      loading="lazy"
      decoding="async"
      className={`rrh-cut ${cls}`}
      style={clip ? { clipPath: clip } : undefined}
    />
  );
}

/** One coloured shape as its own small SVG, so its drift is a composited transform and never a repaint. */
function Shape({ d, box, cls }: { d: string; box: string; cls: string }) {
  return (
    <svg className={`rrh-shape ${cls}`} viewBox={box} preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <path d={d} />
    </svg>
  );
}

// Drawn once at module load: the same seeds give the same outlines on the server and in a test.
const AD = {
  sheet: tornRectPath({ seed: 401, w: 100, h: 100, tear: 7, perSide: 40 }),
  splat: splatPath({ seed: 77, cx: 50, cy: 50, r: 24, fingers: 8 }),
  burst: starburstPath({ seed: 12, cx: 50, cy: 50, r: 48, rays: 13, inner: 0.5, jitter: 0.3 }),
  blob: blobPath({ seed: 9, cx: 50, cy: 50, r: 40, roughness: 0.3, spikes: 0.06 }),
  ribbon: ribbonPath({ seed: 31, x1: 4, y1: 20, x2: 196, y2: 14, w: 12, amp: 9 }),
  slag: polygonCss({ seed: 54, roughness: 0.2, spikes: 0.05 }),
  pearls: pearls(),
};

/**
 * The display ad's collage: a torn cobalt sheet, a hot splat, a lumpy orange starburst, a cyan lump and a lilac ribbon
 * behind three of the house's cut-outs (the rutabaga itself, Io as one of the nine spheres' cousins, a lump of the
 * Bessemer works' slag fire). Each drifts on its own clock (services.css).
 */
export function RebarAdArt() {
  return (
    <div className="rrh-ad" aria-hidden="true">
      <Shape d={AD.sheet} box="0 0 100 100" cls="rrh-ad-sheet rrh-m" />
      <Shape d={AD.blob} box="0 0 100 100" cls="rrh-ad-blob rrh-m" />
      <Shape d={AD.splat} box="0 0 100 100" cls="rrh-ad-splat rrh-m" />
      <Shape d={AD.ribbon} box="0 0 200 34" cls="rrh-ad-ribbon rrh-m" />
      <Cut name="slag" widths={[320, 640]} ratio={354 / 320} cls="rrh-ad-slag rrh-m" shown={90} clip={AD.slag} />
      <Shape d={AD.burst} box="0 0 100 100" cls="rrh-ad-burst rrh-m" />
      <Cut name="io" widths={[180, 360]} ratio={1} cls="rrh-ad-io rrh-m" shown={70} />
      <Cut name="navet-jaune" widths={[260]} ratio={456 / 260} cls="rrh-ad-navet rrh-m" shown={60} />
      <svg className="rrh-shape rrh-ad-pearls rrh-m" viewBox="0 0 240 56" aria-hidden="true" focusable="false">
        {AD.pearls.map((p, i) => (
          <path key={i} d={p.d} className={p.big ? 'rrh-pearl rrh-pearl--big' : 'rrh-pearl'} />
        ))}
      </svg>
    </div>
  );
}

const PANEL = {
  a: jitterPolygonCss({ seed: 611, tear: 4, perSide: 18 }),
  b: jitterPolygonCss({ seed: 733, tear: 5, perSide: 18 }),
  splat: splatPath({ seed: 5, cx: 50, cy: 50, r: 22, fingers: 9 }),
  burst: starburstPath({ seed: 88, cx: 50, cy: 50, r: 48, rays: 17, inner: 0.6, jitter: 0.25 }),
  blob: blobPath({ seed: 141, cx: 50, cy: 50, r: 40, roughness: 0.32, spikes: 0.05 }),
  sheet: tornRectPath({ seed: 302, w: 100, h: 100, tear: 8, perSide: 40 }),
};

/**
 * A picture card's collage in the panel, in place of a photo: a torn tritone picture from the house's walls, coloured
 * shapes thrown under and over it, and cut-outs that drift. `a` is the wave, the rutabaga, Io, the miniature eye and
 * the nautilus cup; `b` is the Bessemer works, Mimas, a spoon and the Earth.
 */
export function RebarCollage({ shot }: { shot: 'a' | 'b' }) {
  if (shot === 'a') {
    return (
      <span className="hm-pic mp-card__media rrh-collage rrh-collage--a" aria-hidden="true">
        <Shape d={PANEL.sheet} box="0 0 100 100" cls="rrh-p-sheet rrh-m" />
        <Cut name="wave" widths={[640, 960]} ratio={479 / 640} cls="rrh-p-ground" shown={480} clip={PANEL.a} />
        <Shape d={PANEL.splat} box="0 0 100 100" cls="rrh-p-splat rrh-m" />
        <Cut name="nautilus" widths={[220, 440]} ratio={300 / 220} cls="rrh-p-nautilus rrh-m" shown={130} />
        <Cut name="io" widths={[180, 360]} ratio={1} cls="rrh-p-io rrh-m" shown={150} />
        <Shape d={PANEL.burst} box="0 0 100 100" cls="rrh-p-burst rrh-m" />
        <Cut name="eye-miniature" widths={[200, 400]} ratio={220 / 200} cls="rrh-p-eye rrh-m" shown={110} />
        <Cut name="navet-jaune" widths={[260]} ratio={456 / 260} cls="rrh-p-navet rrh-m" shown={140} />
      </span>
    );
  }
  return (
    <span className="hm-pic mp-card__media rrh-collage rrh-collage--b" aria-hidden="true">
      <Shape d={PANEL.blob} box="0 0 100 100" cls="rrh-p-blob rrh-m" />
      <Cut name="bessemer" widths={[400, 800]} ratio={507 / 400} cls="rrh-p-ground rrh-p-ground--b" shown={420} clip={PANEL.b} />
      <Cut name="mimas" widths={[180, 360]} ratio={1} cls="rrh-p-mimas rrh-m" shown={140} />
      <Shape d={PANEL.burst} box="0 0 100 100" cls="rrh-p-burst rrh-p-burst--b rrh-m" />
      <Cut name="spoon" widths={[180, 360]} ratio={240 / 180} cls="rrh-p-spoon rrh-m" shown={90} />
      <Cut name="earth" widths={[180, 360]} ratio={1} cls="rrh-p-earth rrh-m" shown={80} />
    </span>
  );
}

/** The torn edges of the panel's cards and of each page's colour patch, by seed. */
export const RRH_CARD_CLIP = {
  a: jitterPolygonCss({ seed: 1201, tear: 2.4, perSide: 18 }),
  info: jitterPolygonCss({ seed: 1301, tear: 1.8, perSide: 20 }),
  b: jitterPolygonCss({ seed: 1401, tear: 2.6, perSide: 18 }),
} as const;
export const rrhPatchClip = (i: number) => jitterPolygonCss({ seed: 1500 + i * 37, tear: 4, perSide: 16 });

const GROUND = {
  slab1: tornRectPath({ seed: 2101, w: 100, h: 100, tear: 9, perSide: 40 }),
  slab2: splatPath({ seed: 2203, cx: 50, cy: 50, r: 26, fingers: 7 }),
  slab3: blobPath({ seed: 2305, cx: 50, cy: 50, r: 42, roughness: 0.34, spikes: 0.07 }),
  slab4: starburstPath({ seed: 2407, cx: 50, cy: 50, r: 48, rays: 11, inner: 0.45, jitter: 0.32 }),
  ribbon: ribbonPath({ seed: 2509, x1: 4, y1: 20, x2: 196, y2: 12, w: 10, amp: 10 }),
};

/** The panel's own ground: clashing torn slabs that drift behind the cards (under them in the panel's stacking). */
export function RebarPanelGround() {
  return (
    <span className="rrh-ground" aria-hidden="true">
      <Shape d={GROUND.slab1} box="0 0 100 100" cls="rrh-g1 rrh-m" />
      <Shape d={GROUND.slab2} box="0 0 100 100" cls="rrh-g2 rrh-m" />
      <Shape d={GROUND.slab3} box="0 0 100 100" cls="rrh-g3 rrh-m" />
      <Shape d={GROUND.slab4} box="0 0 100 100" cls="rrh-g4 rrh-m" />
      <Shape d={GROUND.ribbon} box="0 0 200 34" cls="rrh-g5 rrh-m" />
    </span>
  );
}
