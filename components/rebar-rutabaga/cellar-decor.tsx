/**
 * The cellar's second layer of collage (owner, 2026-12-17: "way more assets ... background images, foreground images"):
 * big toned grounds under each depth's strata, a crowd of undecorated pictures beside and over the text fields, the
 * shapes between them (lumpy stars, splats, bolts, ribbons, scribbles, arrows, cut-paper confetti, tape), words along
 * a wobbling path and a ticker of the ground's layers. Everything here is decorative (`aria-hidden`), except the path
 * text, which carries a real sentence and stays selectable. Positions are per cent of the section on wide screens
 * and on phones (`--x/--y/--w`, `--xm/--ym/--wm`), so one sheet places them all. Credits:
 * public/rebar-rutabaga/collage/cellar/CREDITS.md.
 */
import { useMemo } from 'react';
import type { CSSProperties } from 'react';
import { arrowPath, boltPath, jitterPolygonCss, polygonCss, ribbonPath, scribblePath, splatPath, starburstPath, tapeCss, wobbleLine } from '@/lib/rebar-rutabaga/organic';

const DIR = '/rebar-rutabaga/collage/cellar';

/** The second-pass pictures: their two widths, the larger one's height, and whether the file is a clean cut-out. */
export const DECO = {
  'bg-arch': { w: [640, 1280], h: 845, cut: false },
  'bg-pier': { w: [640, 1280], h: 925, cut: false },
  'bg-well': { w: [640, 1280], h: 908, cut: false },
  'bg-racks': { w: [640, 1280], h: 917, cut: false },
  'bg-vault': { w: [640, 1280], h: 996, cut: false },
  'bg-sea': { w: [640, 1280], h: 870, cut: false },
  'bg-harbor': { w: [500, 1000], h: 916, cut: false },
  'bg-milky': { w: [640, 1280], h: 1138, cut: false },
  'bg-night': { w: [640, 1280], h: 832, cut: false },
  'bg-galaxy': { w: [500, 1000], h: 1000, cut: false },
  'bg-fire': { w: [500, 1000], h: 1363, cut: false },
  'bg-wheel': { w: [500, 1000], h: 1251, cut: false },
  'bg-market': { w: [500, 1000], h: 840, cut: false },
  joseon: { w: [180, 360], h: 636, cut: false },
  romanbottle: { w: [180, 360], h: 498, cut: false },
  amphora: { w: [180, 360], h: 458, cut: true },
  amphora2: { w: [180, 360], h: 454, cut: true },
  scarab: { w: [180, 360], h: 351, cut: true },
  achira: { w: [180, 360], h: 373, cut: false },
  fishlamp: { w: [180, 360], h: 277, cut: true },
  romanlamp: { w: [180, 360], h: 229, cut: true },
  hanlamp: { w: [180, 360], h: 229, cut: true },
  octopus: { w: [280, 560], h: 532, cut: false },
  rockvase: { w: [180, 360], h: 545, cut: false },
  shell: { w: [280, 560], h: 334, cut: false },
  grapevines: { w: [150, 300], h: 604, cut: true },
  cooler: { w: [180, 360], h: 266, cut: true },
  kantharos: { w: [180, 360], h: 360, cut: true },
  snuff: { w: [180, 360], h: 454, cut: true },
  treeroot: { w: [180, 360], h: 457, cut: true },
  insects: { w: [280, 560], h: 362, cut: true },
  cabbage: { w: [180, 360], h: 408, cut: false },
  pharmacy: { w: [180, 360], h: 442, cut: true },
  fishplate: { w: [280, 560], h: 524, cut: false },
  ladybird: { w: [180, 360], h: 269, cut: true },
  lingzhi: { w: [180, 360], h: 268, cut: true },
  glassbottle: { w: [180, 360], h: 540, cut: true },
  mercury: { w: [180, 360], h: 699, cut: true },
  corkscrew: { w: [280, 560], h: 263, cut: false },
  bizen: { w: [280, 560], h: 626, cut: false },
  nautiluscup: { w: [180, 360], h: 501, cut: true },
} as const;
export type DecoName = keyof typeof DECO;

/** A spot on the section: per cent across and down, width in per cent of the section; `m` values for phones. */
export interface Spot {
  n: DecoName;
  x: number;
  y: number;
  w: number;
  xm?: number;
  ym?: number;
  wm?: number;
  /** Rotation, degrees. */
  r?: number;
  /** A rest motion (the sheet's `rc-drift`, `rc-pulse`... classes). */
  mo?: 'drift' | 'pulse' | 'spin' | 'sway' | 'crawl' | 'swim';
  /** Parallax depth on scroll, 1 to 3. */
  d?: 1 | 2 | 3;
  /** A strip of tape across its top. */
  tape?: boolean;
  /** Hidden on phones, where the column is too narrow for it. */
  wide?: boolean;
}

const pos = (s: Spot): CSSProperties =>
  ({
    '--x': `${s.x}%`,
    '--y': `${s.y}%`,
    '--w': `${s.w}%`,
    '--xm': `${s.xm ?? s.x}%`,
    '--ym': `${s.ym ?? s.y}%`,
    '--wm': `${s.wm ?? s.w * 1.7}%`,
    '--r': `${s.r ?? 0}deg`,
  }) as CSSProperties;

function DecoImg({ s, seed }: { s: Spot; seed: number }) {
  const p = DECO[s.n];
  const mask = p.cut ? undefined : polygonCss({ seed, roughness: 0.18, spikes: 0.07 });
  return (
    <span
      className={`rc-deco rc-pic ${s.mo ? `rc-${s.mo}` : ''} ${s.d ? `rc-d${s.d}` : ''} ${s.wide ? 'rc-wide' : ''}`}
      style={pos(s)}
    >
      <span className="rc-pic-move">
        <img
          src={`${DIR}/${s.n}-${p.w[0]}.webp`}
          srcSet={`${DIR}/${s.n}-${p.w[0]}.webp ${p.w[0]}w, ${DIR}/${s.n}-${p.w[1]}.webp ${p.w[1]}w`}
          sizes={`(max-width: 900px) ${Math.round((s.wm ?? s.w * 1.7) * 0.9)}vw, ${Math.round(s.w * 0.95)}vw`}
          width={p.w[1]}
          height={p.h}
          alt=""
          loading="lazy"
          decoding="async"
          style={mask ? { clipPath: mask } : undefined}
        />
        {s.tape ? <span className="rc-tape" style={{ clipPath: tapeCss({ seed: seed + 3 }) }} /> : null}
      </span>
    </span>
  );
}

/** Pictures between the ground and the text fields (`fore` = above the fields' edges, still under every word). */
export function Decos({ spots, seed, fore = false }: { spots: readonly Spot[]; seed: number; fore?: boolean }) {
  return (
    <div className={fore ? 'rc-fore' : 'rc-mid'} aria-hidden="true">
      {spots.map((s, i) => (
        <DecoImg key={`${s.n}-${i}`} s={s} seed={seed + i * 7} />
      ))}
    </div>
  );
}

/** The big toned grounds under a section's strata: torn sheets, stacked down the section. */
export function Grounds({ spots, seed, eager = false }: { spots: readonly (Spot & { h: number; hm?: number })[]; seed: number; eager?: boolean }) {
  return (
    <>
      {spots.map((s, i) => {
        const p = DECO[s.n];
        return (
          <img
            key={`${s.n}-${i}`}
            className="rc-ground"
            src={`${DIR}/${s.n}-${p.w[0]}.webp`}
            srcSet={`${DIR}/${s.n}-${p.w[0]}.webp ${p.w[0]}w, ${DIR}/${s.n}-${p.w[1]}.webp ${p.w[1]}w`}
            sizes={`(max-width: 900px) 100vw, ${Math.round(s.w)}vw`}
            width={p.w[1]}
            height={p.h}
            alt=""
            loading={eager && i === 0 ? 'eager' : 'lazy'}
            decoding="async"
            style={{ ...pos(s), '--h': `${s.h}%`, '--hm': `${s.hm ?? s.h}%`, clipPath: jitterPolygonCss({ seed: seed + i * 11, tear: 3.4, perSide: 22 }) } as CSSProperties}
          />
        );
      })}
    </>
  );
}

export interface MarkSpot {
  k: 'star' | 'splat' | 'bolt' | 'ribbon' | 'scribble' | 'arrow' | 'confetti';
  x: number;
  y: number;
  /** Width, per cent of the section. */
  w: number;
  /** A colour name from the sheet's palette (`--c-<name>`). */
  c: string;
  r?: number;
  wide?: boolean;
}

function markPath(k: MarkSpot['k'], seed: number): { d: string; stroke: boolean } {
  switch (k) {
    case 'star':
      return { d: starburstPath({ seed, cx: 50, cy: 50, r: 46, rays: 9 + (seed % 7), inner: 0.48, jitter: 0.3 }), stroke: false };
    case 'splat':
      return { d: splatPath({ seed, cx: 50, cy: 50, r: 24, fingers: 6 + (seed % 4) }), stroke: false };
    case 'bolt':
      return { d: boltPath({ seed, x1: 18, y1: 4, x2: 80, y2: 96, w: 7, teeth: 5 }), stroke: false };
    case 'ribbon':
      return { d: ribbonPath({ seed, x1: 2, y1: 50, x2: 98, y2: 50, w: 18, amp: 12 }), stroke: false };
    case 'scribble':
      return { d: scribblePath({ seed, x: 4, y: 20, w: 92, h: 60, loops: 8 }), stroke: true };
    case 'arrow':
      return { d: arrowPath({ seed, x1: 6, y1: 70, x2: 92, y2: 30, w: 5, head: 3 }), stroke: false };
    case 'confetti': {
      // cut-paper confetti: a dozen small torn scraps in one path
      let d = '';
      for (let i = 0; i < 12; i++) {
        const cx = 8 + ((i * 37 + seed * 13) % 84);
        const cy = 8 + ((i * 53 + seed * 7) % 84);
        const s = 3 + ((i * 7 + seed) % 5);
        const a = ((i * 41 + seed) % 360) * (Math.PI / 180);
        const pts: [number, number][] = [];
        for (let k2 = 0; k2 < 7; k2++) {
          const t = a + (k2 / 7) * Math.PI * 2;
          const rr = s * (0.6 + (((i + k2) * 29 + seed) % 10) / 14);
          pts.push([cx + Math.cos(t) * rr * 1.5, cy + Math.sin(t) * rr * 0.7]);
        }
        d += pts.map(([x, y], j) => `${j ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('') + 'Z';
      }
      return { d, stroke: false };
    }
  }
}

/** The shapes between the pictures. Each its own small drawing, so a starburst is never stretched into an oval. */
export function Marks({ marks, seed }: { marks: readonly MarkSpot[]; seed: number }) {
  const paths = useMemo(() => marks.map((m, i) => markPath(m.k, seed + i * 17)), [marks, seed]);
  return (
    <div className="rc-marks" aria-hidden="true">
      {marks.map((m, i) => (
        // The loop runs on the HTML span and the page's rest walk on the svg inside: Chrome cannot run a walk on an
        // svg whose own transform is already animated, and ticked the main thread every frame for it.
        <span
          key={i}
          className={`rc-mark rc-mark-${m.k} ${m.wide ? 'rc-wide' : ''}`}
          style={
            {
              '--x': `${m.x}%`,
              '--y': `${m.y}%`,
              '--w': `${m.w}%`,
              '--r': `${m.r ?? 0}deg`,
              '--mc': `var(--c-${m.c})`,
            } as CSSProperties
          }
        >
          <svg viewBox="0 0 100 100" focusable="false">
            <path d={paths[i]!.d} className={paths[i]!.stroke ? 'rc-mark-stroke' : undefined} />
          </svg>
        </span>
      ))}
    </div>
  );
}

/** A short line set along a wobbling path (a heading here). `textLength` fits it to the path in every language. */
export function PathText({ text, seed, className, as: Tag = 'p' }: { text: string; seed: number; className?: string; as?: 'p' | 'h3' }) {
  const d = useMemo(() => wobbleLine({ seed, x1: 10, y1: 78, x2: 990, y2: 78, amp: 26, step: 60 }), [seed]);
  const id = `rc-path-${seed}`;
  return (
    <Tag className={`rc-pathtext ${className ?? ''}`}>
      <svg viewBox="0 0 1000 130" focusable="false">
        <path id={id} d={d} fill="none" />
        <text>
          <textPath href={`#${id}`} textLength="960" lengthAdjust="spacingAndGlyphs">
            {text}
          </textPath>
        </text>
      </svg>
    </Tag>
  );
}

/** A ticker of the ground's layers. It repeats words the layer cards carry, so it is hidden from readers. */
export function Ticker({ items }: { items: readonly string[] }) {
  const run = items.join('  ✶  ');
  return (
    <div className="rc-ticker" aria-hidden="true">
      <span className="rc-ticker-field" style={{ clipPath: jitterPolygonCss({ seed: 905, tear: 1.2, perSide: 40 }) }} />
      <span className="rc-ticker-run">
        <span>{run}  ✶  </span>
        <span>{run}  ✶  </span>
      </span>
    </div>
  );
}
