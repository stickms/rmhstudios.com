/**
 * The menu, maximalist (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Menu"): a seed
 * catalogue crashes into a chemistry lab, an apothecary's shelf, a mineral cabinet, the deep sea, orbit, a fishmonger's
 * cigarette cards, Hokusai's sea, a Flemish market stall and a cabinet of glass paperweights. Sixteen colours fight
 * across torn fields; every picture is cut out or masked by a blob; nothing is a straight rule or a circle.
 *
 * It keeps everything the plain menu had: the calibration plate (Plate.tsx, true size), the ledger of courses (a real
 * table, its rows now torn strips), the three bath drawings (redrawn by hand, bubbling at rest), the prices with the
 * pairings (leaders are a trail of seeds) and every course link. It adds, for each course, a specimen label (the
 * ingredients' binomials, a true "the size of…", the bath as chemistry in one sentence), a glossary on typed index
 * cards and a caption on most pictures. Sources: `sources/menu.md`; pictures: the folder's CREDITS.md.
 *
 * Second pass (owner, 2026-12-17: "way more assets … never a wall of text … fill all available space"): three layers
 * of pictures (a toned scan under every section, pictures beside the text, cut-outs on the seams), every text field a
 * paper, newsprint or lace scan multiplied into its colour, and the text set thirteen ways: a fragmented lede, a
 * picture-filled nine, ransom-note words, vertical specimen numbers, rubber stamps, tickers, outlined numerals, a speech
 * balloon, typed index cards, margin notes with drawn arrows, words wrapped round cut-outs, a kicker on a wobbling
 * path and luggage tags for the prices.
 *
 * Motion: CSS only at rest (jars bob, radiolaria turn, bubbles rise, the binomial strip crawls), CSS scroll-driven
 * animations for the scroll (the title's words break away, pictures sit at four parallax depths, labels peel in,
 * ledger rows slide in from alternating sides, the plate's ground swings), with an `@supports` fallback that leaves the
 * finished pose. One `useLiveLoop` reads scroll speed and leans the three specimen boards by it (three style writes a
 * frame, full tier only), and the plate boils its strokes (Plate.tsx). The section grounds never move. Under Still
 * nothing moves and nothing is hidden.
 */
import { useMemo, useRef, useState } from 'react';
import type { CSSProperties, ReactNode, RefObject } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { COURSES, JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/menu';
import {
  arrowPath,
  blobPath,
  blobPoints,
  boltPath,
  jitterPolygonCss,
  polygonCss,
  ribbonPath,
  rng,
  scribblePath,
  splatCss,
  starburstCss,
  tornRectPath,
  wobbleLine,
} from '@/lib/rebar-rutabaga/organic';
import type { Pt } from '@/lib/rebar-rutabaga/organic';
import { groundQuad, groundTilt } from '@/lib/rebar-rutabaga/kitchen-shapes';
import { courseText, juicePairing, techniqueText } from './copy';
import { glossary, menuCaptions, specimenText } from './menu-copy';
import { M } from './menu-palette';
import { useLiveLoop } from './motion/useLiveLoop';
import { Plate, PLATE_PX_PER_MM, discPath } from './Plate';
import { RrLink, useKronor } from './shared';

const DIR = '/rebar-rutabaga/collage/menu';
const cap = menuCaptions;

/** Every picture on the page: its file stem, its output widths and the intrinsic size of the largest. */
const PICS = {
  maule: { w: [320, 600], h: 703, cut: false },
  burpee: { w: [320, 600], h: 923, cut: false },
  melon: { w: [450, 900], h: 697, cut: false },
  wpa: { w: [360, 720], h: 483, cut: false },
  'jar-deer': { w: [300, 600], h: 620, cut: true },
  'jar-green': { w: [300, 600], h: 750, cut: true },
  'jar-orciuolo': { w: [300, 600], h: 541, cut: true },
  'jar-blue': { w: [250, 500], h: 990, cut: true },
  'lavoisier-gas': { w: [450, 900], h: 579, cut: true },
  'lavoisier-bench': { w: [480, 800], h: 535, cut: true },
  kuttrolf: { w: [250, 500], h: 638, cut: true },
  coal: { w: [300, 600], h: 1045, cut: true },
  geode: { w: [320, 640], h: 724, cut: false },
  quartz: { w: [250, 500], h: 662, cut: true },
  'crystal-ball': { w: [250, 500], h: 625, cut: true },
  spumellaria: { w: [320, 640], h: 908, cut: true },
  challenger: { w: [320, 640], h: 747, cut: true },
  'iss-sphere': { w: [300, 600], h: 461, cut: false },
  'iss-fizz': { w: [300, 600], h: 620, cut: false },
  insects: { w: [450, 900], h: 530, cut: true },
  cabbage: { w: [250, 500], h: 763, cut: true },
  cloudberry: { w: [300, 600], h: 939, cut: true },
  flask: { w: [250, 500], h: 566, cut: true },
  'burpee-ad': { w: [260, 520], h: 103, cut: true },
  seedcat: { w: [300, 600], h: 592, cut: true },
  seedcorn: { w: [300, 600], h: 867, cut: false },
  // second pass: pictures beside the text
  bass: { w: [300, 600], h: 461, cut: false },
  bubbles: { w: [300, 600], h: 685, cut: true },
  'cod-card': { w: [300, 600], h: 309, cut: false },
  comet: { w: [300, 600], h: 386, cut: false },
  copperpot: { w: [300, 600], h: 473, cut: false },
  cranes: { w: [210, 420], h: 934, cut: false },
  eggs: { w: [300, 600], h: 594, cut: false },
  'herring-card': { w: [300, 600], h: 307, cut: false },
  jupiter: { w: [300, 600], h: 731, cut: false },
  'ledger-strip': { w: [150, 300], h: 2186, cut: false },
  market: { w: [300, 600], h: 643, cut: false },
  ptarmigan: { w: [300, 600], h: 441, cut: false },
  'reindeer-card': { w: [300, 600], h: 484, cut: false },
  'rembrandt-shell': { w: [300, 600], h: 430, cut: true },
  revueblanche: { w: [300, 600], h: 855, cut: false },
  strawberries: { w: [300, 600], h: 483, cut: false },
  'the-egg': { w: [300, 600], h: 651, cut: true },
  timesherald: { w: [300, 600], h: 880, cut: false },
  treasures: { w: [300, 600], h: 555, cut: false },
  watch: { w: [300, 600], h: 672, cut: false },
  wave: { w: [300, 600], h: 582, cut: false },
  zodiaque: { w: [300, 600], h: 842, cut: false },
  // second pass: cut-outs for the seams, 360 px at most
  'berry-bowl': { w: [180, 360], h: 240, cut: true },
  'dragon-ladle': { w: [180, 360], h: 164, cut: true },
  'globe-table': { w: [180, 360], h: 664, cut: true },
  'lacquer-round': { w: [180, 360], h: 160, cut: true },
  moonjar: { w: [180, 360], h: 426, cut: true },
  nautilus: { w: [180, 360], h: 490, cut: true },
  notebook: { w: [180, 360], h: 525, cut: true },
  'ostrich-cup': { w: [180, 360], h: 690, cut: true },
  'pw-a': { w: [180, 360], h: 360, cut: true },
  'pw-b': { w: [180, 360], h: 360, cut: true },
  'pw-c': { w: [180, 360], h: 360, cut: true },
  'pw-d': { w: [180, 360], h: 360, cut: true },
  'pw-e': { w: [180, 360], h: 360, cut: true },
  'pw-f': { w: [180, 360], h: 360, cut: true },
} as const;
type PicName = keyof typeof PICS;

/** The toned scan under a section: a lazy picture, so a ground far down the page is fetched only as it nears. Decorative. */
const GROUNDS = { quilt: 1146, cranes: 2611, market: 785, sea: 834, zodiaque: 1074, weave: 822, treasures: 444 } as const;

type GroundName = keyof typeof GROUNDS;

/** The top edge of a ground: a ragged line inside the lap it reaches up over the section before, in pixels. */
const groundTop = (seed: number) => {
  const r = rng(seed);
  const pts: string[] = [];
  for (let i = 0; i <= 28; i++) pts.push(`${Math.round((i / 28) * 1000) / 10}% ${Math.round(6 + r() * 58 + (i % 3 === 1 ? r() * 30 : 0))}px`);
  return `polygon(${pts.join(', ')}, 100% 100%, 0% 100%)`;
};

/**
 * A section's ground (owner, 2026-12-17: the backgrounds were "laid out too regularly and grid-oriented"): in place of
 * one full-bleed scan, four overlapping torn pieces of different sizes, each tilted its own way and hung off one edge or
 * the other, two of the section's own scan at different crops and two of a second scan that is already on the page
 * (the same file and size, so no new bytes). The whole ground reaches up over the section before with a ragged top, so
 * no join between two sections is a straight line; it stays under every word (z -1).
 */
function Ground({ name, also, seed }: { name: GroundName; also: GroundName; seed: number }) {
  const boxes = useMemo(() => groundQuad(seed), [seed]);
  return (
    <span className="rm-ground" aria-hidden="true" style={{ clipPath: groundTop(seed + 9) } as CSSProperties}>
      {boxes.map((b, i) => {
        const pic = i % 2 === 0 ? name : also;
        const r = rng(seed + 20 + i);
        return (
          <span
            key={i}
            className="rm-gp"
            style={
              {
                '--x': `${b[0]}%`,
                '--y': `${b[1]}%`,
                '--w': `${b[2]}%`,
                '--h': `${b[3]}%`,
                '--r': `${groundTilt(seed + 40 + i, 1.8, 3.6)}deg`,
                '--op': `${Math.round(r() * 100)}% ${Math.round(r() * 100)}%`,
                clipPath: jitterPolygonCss({ seed: seed + 60 + i, tear: 1.6, perSide: 22 }),
              } as CSSProperties
            }
          >
            <img
              src={`${DIR}/bg-${pic}-1200.webp`}
              srcSet={`${DIR}/bg-${pic}-600.webp 600w, ${DIR}/bg-${pic}-1200.webp 1200w`}
              sizes="(max-width: 800px) 200px, 100vw"
              width={1200}
              height={GROUNDS[pic]}
              loading="lazy"
              decoding="async"
              alt=""
              suppressHydrationWarning
            />
          </span>
        );
      })}
    </span>
  );
}

const BOARD_GROUNDS = ['cranes', 'sea', 'quilt'] as const;
const BOARD_ALSO = ['market', 'weave', 'zodiaque'] as const;

/** A cut-out or blob-masked picture with its caption on a flat torn tag. The picture itself is decorative. */
function Pic({
  name,
  seed,
  caption,
  className,
  sizes = '(max-width: 800px) 46vw, 26vw',
  eager = false,
  ground = false,
}: {
  name: PicName;
  seed: number;
  caption?: string;
  className: string;
  sizes?: string;
  eager?: boolean;
  /** a torn paper sheet behind a cut-out whose ink is too dark for the ground under it */
  ground?: boolean;
}) {
  const p = PICS[name];
  const big = p.w[p.w.length - 1]!;
  const srcSet = p.w.map((w) => `${DIR}/${name}-${w}.webp ${w}w`).join(', ');
  const mask = p.cut ? undefined : polygonCss({ seed, roughness: 0.16, spikes: 0.03 });
  return (
    <figure
      className={`rm-pic ${p.cut ? 'rm-pic-cut ' : ''}${ground ? 'rm-pic-ground ' : ''}${className}`}
      style={ground ? { ['--ground' as string]: jitterPolygonCss({ seed: seed + 9, tear: 4, perSide: 18 }) } : undefined}
    >
      <span className="rm-pic-drift" aria-hidden="true">
        <img
          src={`${DIR}/${name}-${p.w[0]}.webp`}
          srcSet={srcSet}
          sizes={sizes}
          width={big}
          height={p.h}
          alt=""
          loading={eager ? 'eager' : 'lazy'}
          decoding="async"
          suppressHydrationWarning
          style={mask ? { clipPath: mask } : undefined}
        />
      </span>
      {caption ? (
        <figcaption className="rm-cap" style={{ ['--rm-tear' as string]: jitterPolygonCss({ seed: seed + 5, tear: 5, perSide: 11 }) }}>
          {caption}
        </figcaption>
      ) : null}
    </figure>
  );
}

/** A cut-out the words beside it wrap round (`shape-outside` reads the picture's own alpha). Decorative. */
function WrapCut({ name, side }: { name: 'pw-c' | 'pw-d' | 'pw-e' | 'pw-f'; side: 'start' | 'end' }) {
  const p = PICS[name];
  return (
    <img
      className={`rm-wrap rm-wrap-${side}`}
      src={`${DIR}/${name}-180.webp`}
      width={180}
      height={180}
      alt=""
      aria-hidden="true"
      loading="lazy"
      decoding="async"
      suppressHydrationWarning
      style={{ ['--wrap' as string]: `url(${DIR}/${name}-${p.w[0]}.webp)` }}
    />
  );
}

/** A colour field under content: a blob or a torn sheet, never a box, with a fabric scan in it. Decorative. */
function Slab({ seed, className, torn = false }: { seed: number; className: string; torn?: boolean }) {
  const clip = torn ? jitterPolygonCss({ seed, tear: 4, perSide: 22 }) : polygonCss({ seed, roughness: 0.2, spikes: 0.035 });
  return <div aria-hidden="true" className={`rm-slab ${className}`} data-tex={seed % 3} style={{ clipPath: clip }} />;
}

/**
 * The torn field behind a block of text: on a child, so links and focus rings inside are never clipped. Its colour has
 * a paper, newsprint or lace scan multiplied into it (`data-p`), never a flat fill.
 */
function Field({ seed, tear = 2.4, clip }: { seed: number; tear?: number; clip?: string }) {
  return <span aria-hidden="true" className="rm-field" data-p={seed % 3} style={{ clipPath: clip ?? jitterPolygonCss({ seed, tear, perSide: 20 }) }} />;
}

const pct = (pts: readonly Pt[]) => `polygon(${pts.map(([x, y]) => `${x.toFixed(1)}% ${y.toFixed(1)}%`).join(', ')})`;

/** An organic speech balloon: a lumpy blob with a tail pulled out of it toward (tx, ty), as a clip-path polygon. */
function balloonCss(seed: number, tx: number, ty: number): string {
  const pts = blobPoints({ seed, cx: 50, cy: 45, r: 44, points: 96, roughness: 0.1, spikes: 0.02, aspect: 1 }).map(([x, y]) => [x, y] as Pt);
  // the tail leaves from the outline's point nearest the target: three points there give way to its tip
  let k = 0;
  let best = Infinity;
  pts.forEach(([x, y], i) => {
    const d = Math.hypot(x - tx, y - ty);
    if (d < best) [best, k] = [d, i];
  });
  const n = pts.length;
  const out: Pt[] = [];
  pts.forEach((p, i) => {
    const d = (((i - k) % n) + n) % n;
    const dd = d > n / 2 ? d - n : d;
    if (Math.abs(dd) <= 1) return;
    out.push(p);
    if (dd === -2) out.push([tx, ty]);
  });
  return pct(out);
}

/** A luggage tag: a torn card whose end is cut to a point. Clip-path in percentages. */
function tagCss(seed: number): string {
  const r = rng(seed);
  const j = () => (r() - 0.5) * 1.6;
  const pts: Pt[] = [];
  for (let i = 0; i <= 14; i++) pts.push([9 + (i / 14) * 91 + j(), Math.abs(j()) * 2]);
  for (let i = 1; i <= 6; i++) pts.push([100 - Math.abs(j()) * 1.5, (i / 6) * 100]);
  for (let i = 14; i >= 0; i--) pts.push([9 + (i / 14) * 91 + j(), 100 - Math.abs(j()) * 2]);
  for (let i = 1; i < 6; i++) pts.push([i < 3 ? 9 - i * 3 + j() : (i - 3) * 3 + j(), 100 - (i / 6) * 100]);
  return pct(pts);
}

/** Confetti: small torn four-sided scraps in every colour of the page. Decorative. */
const CONFETTI_INKS = [M.mustard, M.magenta, M.turq, M.tang, M.lime, M.cobalt, M.lilac, M.bubblegum, M.sky, M.scarlet, M.cream];
function Confetti({ seed, n, className }: { seed: number; n: number; className: string }) {
  const r = rng(seed);
  const bits = Array.from({ length: n }, (_, i) => {
    const cx = r() * 1000;
    const cy = r() * 600;
    const s = 7 + r() * 16;
    const a = r() * Math.PI;
    const corners = [0, 1, 2, 3].map((q) => {
      const ang = a + (q * Math.PI) / 2 + (r() - 0.5) * 0.5;
      const rr = s * (q % 2 ? 0.45 : 1) * (0.8 + r() * 0.4);
      return `${(cx + Math.cos(ang) * rr).toFixed(1)} ${(cy + Math.sin(ang) * rr).toFixed(1)}`;
    });
    return <path key={i} d={`M${corners.join('L')}Z`} fill={CONFETTI_INKS[i % CONFETTI_INKS.length]} />;
  });
  return (
    <svg className={`rm-confetti ${className}`} viewBox="0 0 1000 600" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
      {bits}
    </svg>
  );
}

/** A margin note's hand-drawn arrow. Decorative; the note's words say where it points. */
function Arrow({ seed, className, x1, y1, x2, y2 }: { seed: number; className: string; x1: number; y1: number; x2: number; y2: number }) {
  return (
    <svg className={`rm-arrow ${className}`} viewBox="0 0 200 160" aria-hidden="true">
      <path d={arrowPath({ seed, x1, y1, x2, y2, w: 8, head: 2.6 })} fill="currentColor" />
    </svg>
  );
}

// ── the head ──────────────────────────────────────────────────────────────

/** Splits a paragraph at its sentence ends, keeping every word in order (any script's full stop or question mark). */
const sentences = (s: string) => s.split(/(?<=[.!?؟。])\s+/).filter(Boolean);

function Head() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const cap = menuCaptions(t);
  const title = t('menu.pageTitle', { defaultValue: 'Nine courses. All of them spheres.' });
  const words = title.split(' ');
  const lede = sentences(
    t('menu.lede', {
      defaultValue:
        'One menu a night, the same for every table, in the same order. It runs from cold to hot to cold again, and from a pearl of two millimetres to a ravioli of thirty-eight. Tell us about allergies when you book.',
    }),
  );
  const strip = useMemo(() => {
    const seen = new Set<string>();
    const out: { sci: string; common: string }[] = [];
    for (const c of COURSES) {
      for (const b of specimenText(c.id, t).latin) {
        if (seen.has(b.sci)) continue;
        seen.add(b.sci);
        out.push(b);
      }
    }
    return out;
  }, [t]);
  const crawl = (copy: number) => (
    <span className="rm-crawl-run" aria-hidden={copy > 0 ? 'true' : undefined}>
      {strip.map((b) => (
        <span key={b.sci} className="rm-crawl-item">
          <i>{b.sci}</i> {b.common} <b aria-hidden="true">✻</b>{' '}
        </span>
      ))}
    </span>
  );
  return (
    <header className="rm-head">
      <Slab seed={11} className="rm-slab-head-a" />
      <Slab seed={12} className="rm-slab-head-b" />
      <Slab seed={13} className="rm-slab-head-c" />
      <Confetti seed={14} n={46} className="rm-confetti-head" />
      <div className="rm-collage rm-collage-head">
        <Pic name="maule" seed={21} caption={cap.maule} className="rm-p-maule rm-depth-2" eager sizes="(max-width: 800px) 46vw, 22vw" />
        <Pic name="iss-sphere" seed={22} caption={cap.issSphere} className="rm-p-iss rm-depth-3" eager sizes="(max-width: 800px) 40vw, 18vw" />
        <Pic name="jar-deer" seed={23} caption={cap.jarDeer} className="rm-p-jardeer rm-bob rm-depth-1" eager sizes="(max-width: 800px) 36vw, 16vw" />
        <Pic name="crystal-ball" seed={24} caption={cap.crystal} className="rm-p-crystal rm-bob rm-depth-4" eager sizes="(max-width: 800px) 26vw, 10vw" />
        <Pic name="insects" seed={25} caption={cap.insects} className="rm-p-insects rm-crawler" eager sizes="(max-width: 800px) 70vw, 34vw" />
        <Pic name="cloudberry" seed={26} caption={cap.cloudberry} className="rm-p-cloud rm-depth-3" sizes="(max-width: 800px) 30vw, 14vw" />
        <Pic name="comet" seed={27} caption={cap.comet} className="rm-p-comet rm-depth-2" eager sizes="(max-width: 800px) 50vw, 20vw" />
        <Pic name="watch" seed={28} className="rm-p-watch rm-depth-1" eager sizes="(max-width: 800px) 30vw, 11vw" />
        <Pic name="pw-a" seed={29} className="rm-p-pwa rm-seam rm-bob" sizes="(max-width: 800px) 26vw, 9vw" />
      </div>

      {/* the giant nine, filled with a Flemish market stall */}
      <p className="rm-nine" aria-hidden="true">
        9
      </p>
      <div className="rm-title-block">
        <p className="rm-kicker rm-kick-head">
          <Field seed={31} tear={6} />
          <span>{t('menu.kicker', { defaultValue: 'The tasting menu' })}</span>
        </p>
        <h1 className="rm-title">
          <Field seed={32} tear={3.5} />
          <span className="rm-title-words">
            {words.map((w, i) => (
              <span key={i} className="rm-word" style={{ ['--i' as string]: i, ['--dx' as string]: `${((i * 37) % 11) - 5}`, ['--rot' as string]: `${((i * 53) % 29) - 14}deg` }}>
                {w}
                {i < words.length - 1 ? ' ' : ''}
              </span>
            ))}
          </span>
        </h1>
        {/* the lede as a fragmented column: each sentence its own scrap, face and tilt */}
        <p className="rm-lede rm-frags">
          {lede.map((f, i) => (
            <span key={i} className={`rm-frag rm-frag-${i % 3}`}>
              <Field seed={33 + i * 7} tear={3} />
              <span>{f}</span>
              {i < lede.length - 1 ? ' ' : ''}
            </span>
          ))}
        </p>
        <p className="rm-head-note">
          <Field seed={34} tear={5} />
          <span>
            {t('menu.max.headNote', {
              defaultValue: 'Below: each sphere at true size, its label with Latin names and a coin or ball of the same width, the bath as chemistry, and a glossary in the margin.',
            })}
          </span>
        </p>
      </div>
      <div className="rm-crawl" aria-label={t('menu.max.crawlLabel', { defaultValue: 'What the nine are made of' })} role="note">
        <Field seed={35} tear={8} />
        <div className="rm-crawl-track">
          {crawl(0)}
          {crawl(1)}
        </div>
      </div>
    </header>
  );
}

// ── the plate on its turquoise sheet ─────────────────────────────────────

function PlateZone({ hot, onHot }: { hot: string | null; onHot: (id: string | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const cap = menuCaptions(t);
  return (
    <section className="rm-plate-zone" aria-label={t('menu.plateLabel', { defaultValue: 'The nine courses drawn at their true size' })}>
      <Slab seed={41} className="rm-slab-plate-swing" />
      <div className="rm-collage rm-collage-plate">
        <Pic name="spumellaria" seed={42} caption={cap.spumellaria} className="rm-p-spum rm-spin rm-depth-1" sizes="(max-width: 800px) 46vw, 22vw" />
        <Pic name="lavoisier-gas" seed={43} caption={cap.lavoisier} className="rm-p-lavgas rm-depth-3" sizes="(max-width: 800px) 80vw, 40vw" />
        <Pic name="geode" seed={44} caption={cap.geode} className="rm-p-geode rm-depth-2" sizes="(max-width: 800px) 46vw, 18vw" />
        <Pic name="jupiter" seed={46} caption={cap.jupiter} className="rm-p-jupiter rm-depth-4" sizes="(max-width: 800px) 40vw, 14vw" />
        <Pic name="strawberries" seed={47} caption={cap.strawberries} className="rm-p-straw rm-depth-2" sizes="(max-width: 800px) 50vw, 18vw" />
        <Pic name="pw-b" seed={48} className="rm-p-pwb rm-seam rm-bob" sizes="(max-width: 800px) 26vw, 9vw" />
      </div>
      <div className="rm-sheet">
        <Field seed={45} tear={1.4} />
        <Plate hot={hot} onHot={onHot} />
      </div>
      <p className="rm-note rm-note-plate">
        <Field seed={49} tear={3} />
        <span>{t('menu.max.plateArrow', { defaultValue: 'Point at a disc, or tab to it, and its label below lights up.' })}</span>
        <Arrow seed={50} className="rm-arrow-plate" x1={30} y1={20} x2={150} y2={140} />
      </p>
    </section>
  );
}

// ── the specimen labels, in three boards, and the glossary on index cards ─

const LABEL_SKINS = ['mustard', 'sky', 'magenta', 'lilac', 'lime', 'cobalt', 'cream', 'scarlet', 'teal'] as const;
const BOARD_PICS: [PicName, number, keyof ReturnType<typeof menuCaptions> | null, string][][] = [
  [
    ['flask', 67, 'flask', 'rm-p-flask rm-bob'],
    ['jar-orciuolo', 54, 'orciuolo', 'rm-p-orc rm-bob'],
    ['pw-c', 71, null, 'rm-p-pwc rm-seam'],
  ],
  [
    ['quartz', 56, 'quartz', 'rm-p-quartz rm-spin-slow'],
    ['seedcat', 63, 'seedcat', 'rm-p-seedcat'],
    ['nautilus', 72, 'nautilus', 'rm-p-naut rm-seam rm-bob'],
  ],
  [
    ['seedcorn', 68, 'seedcorn', 'rm-p-seedcorn'],
    ['moonjar', 73, 'moonjar', 'rm-p-moonjar rm-seam rm-bob'],
  ],
];

const BOARD_SLABS: [number, boolean][][] = [
  [
    [51, true],
    [52, false],
  ],
  [
    [59, false],
    [60, true],
  ],
  [
    [62, false],
    [69, true],
  ],
];

function TrueSize({ mm, seed }: { mm: number; seed: number }) {
  const r = (mm * PLATE_PX_PER_MM) / 2;
  const s = Math.ceil(r * 2 + 8);
  return (
    <svg className="rm-truesize" width={s} height={s} viewBox={`${-s / 2} ${-s / 2} ${s} ${s}`} aria-hidden="true">
      {/* the lump, filled with Jupiter's storm-banded sphere and outlined in the tag's ink */}
      <clipPath id={`rm-ts-${seed}`}>
        <path d={discPath(r, seed)} />
      </clipPath>
      <path d={discPath(r, seed)} fill="currentColor" />
      <image href={`${DIR}/jupiter-300.webp`} x={-r} y={-r * 1.22} width={r * 2} height={r * 2.44} preserveAspectRatio="xMidYMid slice" clipPath={`url(#rm-ts-${seed})`} />
      <path d={discPath(r, seed)} fill="none" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

/** A rubber stamp: the technique's name inside a torn double outline, struck at an angle. */
function Stamp({ seed, children }: { seed: number; children: ReactNode }) {
  return (
    <p className="rm-stamp" style={{ ['--st' as string]: `${((seed * 7) % 13) - 6}deg` }}>
      <svg className="rm-stamp-frame" viewBox="0 0 200 60" preserveAspectRatio="none" aria-hidden="true">
        <path d={tornRectPath({ seed, w: 196, h: 56, tear: 2.4, perSide: 20 })} transform="translate(2 2)" fill="none" stroke="currentColor" strokeWidth="3" vectorEffect="non-scaling-stroke" />
        <path d={tornRectPath({ seed: seed + 1, w: 184, h: 44, tear: 2, perSide: 18 })} transform="translate(8 8)" fill="none" stroke="currentColor" strokeWidth="1.4" vectorEffect="non-scaling-stroke" />
      </svg>
      <span>{children}</span>
    </p>
  );
}

function Label({ i, hot, onHot }: { i: number; hot: string | null; onHot: (id: string | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const c = COURSES[i]!;
  const text = courseText(c.id, t);
  const spec = specimenText(c.id, t);
  return (
    <article
      className={`rm-label rm-slot-${i % 3} rm-skin-${LABEL_SKINS[i]}`}
      data-specimen={c.id}
      data-hot={hot === c.id ? 'true' : 'false'}
      style={{ ['--k' as string]: i }}
      onMouseEnter={() => onHot(c.id)}
      onMouseLeave={() => onHot(null)}
    >
      <Field seed={600 + i * 13} tear={3.2} />
      {/* the specimen number runs down the tag's edge */}
      <p className="rm-label-no">
        <span>{t('menu.max.labelNo', { defaultValue: 'Specimen {{no}} of 9', no: String(c.no).padStart(2, '0') })}</span>
      </p>
      <Stamp seed={640 + i * 5}>{techniqueText(c.technique, t).name}</Stamp>
      <h3 className="rm-label-name">
        <RrLink to={`/rebar-rutabaga/menu/${c.id}`} onFocus={() => onHot(c.id)} onBlur={() => onHot(null)}>
          {text.name}
        </RrLink>
      </h3>
      <ul className="rm-latin" aria-label={t('menu.max.latinLabel', { defaultValue: 'Made of' })}>
        {spec.latin.map((b) => (
          <li key={b.sci}>
            <i lang="la">{b.sci}</i> <span>{b.common}</span>
          </li>
        ))}
      </ul>
      <dl className="rm-label-facts">
        <div className="rm-size">
          <dt>{t('menu.max.sizeOf', { defaultValue: 'The size of' })}</dt>
          <dd>
            <TrueSize mm={c.diameterMm} seed={c.no * 101} />
            <span>
              <bdi>{c.diameterMm} mm</bdi>. {spec.sizeOf}
            </span>
          </dd>
        </div>
        <div>
          <dt>{t('menu.max.inTheBath', { defaultValue: 'In the bath' })}</dt>
          <dd>
            <bdi className="rm-bathline">{text.bath}</bdi> {spec.chemistry}
          </dd>
        </div>
      </dl>
    </article>
  );
}

function Board({ n, hot, onHot }: { n: number; hot: string | null; onHot: (id: string | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const c = cap(t);
  return (
    <div className={`rm-board rm-board-${n}`}>
      {BOARD_SLABS[n]!.map(([seed, torn], k) => (
        <Slab key={seed} seed={seed} className={`rm-slab-board rm-slab-board-${k}`} torn={torn} />
      ))}
      {[0, 1, 2].map((k) => (
        <Label key={k} i={n * 3 + k} hot={hot} onHot={onHot} />
      ))}
      <div className="rm-collage rm-collage-board">
        {BOARD_PICS[n]!.map(([name, seed, key, cls]) => (
          <Pic key={name} name={name} seed={seed} caption={key ? c[key] : undefined} className={cls} sizes="(max-width: 800px) 40vw, 14vw" />
        ))}
      </div>
      <Ground name={BOARD_GROUNDS[n] ?? 'quilt'} also={BOARD_ALSO[n] ?? 'market'} seed={3100 + n * 37} />
    </div>
  );
}

/** A giant outlined numeral that opens the next board. Decorative: each tag carries its own number. */
const Outline = ({ no, className }: { no: number; className: string }) => (
  <p className={`rm-outline ${className}`} aria-hidden="true">
    {String(no).padStart(2, '0')}
  </p>
);

/** Between the first and second boards: the soap-bubble boy says the running order, over a fan of cigarette cards. */
function InterludeCards() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const c = cap(t);
  const gloss = glossary(t);
  return (
    <div className="rm-inter rm-inter-a">
      {/* the glossary's terms crawl across the interlude: decorative, the glossary itself is below */}
      <div className="rm-band" aria-hidden="true">
        <Field seed={61} tear={3} />
        <div className="rm-crawl-track">
          {[0, 1].map((k) => (
            <span key={k} className="rm-crawl-run">
              {gloss.map((g) => (
                <span key={g.term} className="rm-crawl-item">
                  {g.term} <b>✱</b>{' '}
                </span>
              ))}
            </span>
          ))}
        </div>
      </div>
      <svg className="rm-scribble" viewBox="0 0 600 160" preserveAspectRatio="none" aria-hidden="true">
        <path d={scribblePath({ seed: 77, x: 10, y: 10, w: 580, h: 140, loops: 11 })} fill="none" stroke={M.cobalt} strokeWidth="5" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
      <Outline no={4} className="rm-outline-a" />
      <div className="rm-collage rm-collage-inter">
        <Pic name="bubbles" seed={74} caption={c.bubbles} className="rm-p-bubbles" ground sizes="(max-width: 800px) 46vw, 20vw" />
        <Pic name="cod-card" seed={75} caption={c.cod} className="rm-p-cod" sizes="(max-width: 800px) 40vw, 16vw" />
        <Pic name="herring-card" seed={76} caption={c.herring} className="rm-p-herring" sizes="(max-width: 800px) 40vw, 16vw" />
        <Pic name="reindeer-card" seed={78} caption={c.reindeer} className="rm-p-reindeer" sizes="(max-width: 800px) 40vw, 14vw" />
        <Pic name="ptarmigan" seed={79} caption={c.ptarmigan} className="rm-p-ptarm" sizes="(max-width: 800px) 50vw, 20vw" />
      </div>
      <p className="rm-balloon">
        <Field seed={66} clip={balloonCss(66, 4, 98)} />
        <span>{t('menu.max.orderNote', { defaultValue: 'Pinned in the order they are served, cold to hot to cold.' })}</span>
      </p>
      <Ground name="market" also="cranes" seed={3210} />
    </div>
  );
}

const CARD_PICS: [PicName, number, keyof ReturnType<typeof menuCaptions>, string][] = [
  ['cranes', 80, 'cranes', 'rm-p-cranes'],
  ['revueblanche', 81, 'revue', 'rm-p-revue'],
  ['the-egg', 84, 'egg', 'rm-p-egg'],
  ['zodiaque', 85, 'zodiaque', 'rm-p-zod'],
  ['eggs', 86, 'eggs', 'rm-p-eggs'],
  ['timesherald', 87, 'herald', 'rm-p-herald'],
];

/** The glossary as typed index cards, scattered between six pictures, with a margin note and its arrow. */
function IndexCards() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const c = cap(t);
  const gloss = glossary(t);
  return (
    <aside className="rm-cards" aria-labelledby="rm-gloss-h">
      <Outline no={7} className="rm-outline-b" />
      <h2 id="rm-gloss-h" className="rm-gloss-h">
        <Field seed={70} tear={4} />
        <span>{t('menu.max.glossTitle', { defaultValue: 'Glossary of the bath' })}</span>
      </h2>
      <dl className="rm-cards-dl">
        {gloss.map((g, i) => (
          <div key={g.term} className="rm-card" style={{ ['--k' as string]: i }}>
            <Field seed={700 + i * 4} tear={1.6} />
            <dt>{g.term}</dt>
            <dd>{g.body}</dd>
          </div>
        ))}
      </dl>
      <div className="rm-collage rm-collage-cards">
        {CARD_PICS.map(([name, seed, key, cls]) => (
          <Pic key={name} name={name} seed={seed} caption={c[key]} className={`${cls} rm-cardpic`} sizes="(max-width: 800px) 44vw, 16vw" />
        ))}
      </div>
      <p className="rm-note rm-note-true">
        <Field seed={65} tear={3} />
        <span>{t('menu.max.trueNote', { defaultValue: 'Every disc on these tags is drawn to the plate’s scale. One millimetre of sphere is 3.78 pixels, a CSS millimetre.' })}</span>
        <Arrow seed={88} className="rm-arrow-true" x1={170} y1={20} x2={30} y2={130} />
      </p>
      <Ground name="zodiaque" also="sea" seed={3260} />
    </aside>
  );
}

/** The ransom-note heading: every word cut from a different sheet. */
function Ransom({ id, text }: { id: string; text: string }) {
  const words = text.split(' ');
  return (
    <h2 id={id} className="rm-ransom">
      {words.map((w, i) => (
        <span key={i}>
          <span className={`rm-rw rm-rw-${i % 5}`} style={{ clipPath: jitterPolygonCss({ seed: 90 + i * 11, tear: 4, perSide: 12 }) }}>
            {w}
          </span>
          {i < words.length - 1 ? ' ' : ''}
        </span>
      ))}
    </h2>
  );
}

function Labels({ hot, onHot, boardsRef }: { hot: string | null; onHot: (id: string | null) => void; boardsRef: RefObject<HTMLDivElement | null> }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const cap = menuCaptions(t);
  return (
    <section className="rm-labels" aria-labelledby="rm-labels-h">
      <div className="rm-collage rm-collage-labels">
        <Pic name="jar-green" seed={53} caption={cap.jarGreen} className="rm-p-jargreen rm-bob rm-depth-2" sizes="(max-width: 800px) 34vw, 13vw" />
        <Pic name="burpee" seed={55} caption={cap.burpee} className="rm-p-burpee rm-depth-1" sizes="(max-width: 800px) 44vw, 20vw" />
        <Pic name="burpee-ad" seed={64} className="rm-p-burpeead rm-depth-3" sizes="(max-width: 800px) 70vw, 26vw" />
      </div>
      <div className="rm-labels-head">
        <Ransom id="rm-labels-h" text={t('menu.max.labelsTitle', { defaultValue: 'Nine specimens, labelled' })} />
        <p className="rm-labels-lede">
          <Field seed={58} />
          <span>
            {t('menu.max.labelsLede', {
              defaultValue: 'What each sphere is made of, by its Latin name; something you own that is the same width; and what the bath does to it.',
            })}
          </span>
        </p>
        <Outline no={1} className="rm-outline-c" />
      </div>
      <div className="rm-boards" ref={boardsRef}>
        <Board n={0} hot={hot} onHot={onHot} />
        <InterludeCards />
        <Board n={1} hot={hot} onHot={onHot} />
        <IndexCards />
        <Board n={2} hot={hot} onHot={onHot} />
      </div>
      <Ground name="quilt" also="treasures" seed={3310} />
    </section>
  );
}

// ── the ledger: a real table, its rows torn strips ───────────────────────

// papered rows (rr-menu.css multiplies a lace scan into each strip), so only the colours that hold 4.5:1 under paper
const ROW_SKINS = [M.cream, M.mustard, M.lime, M.sky, M.lilac, M.cream, M.mustard, M.lime, M.sky];

/** A torn strip as a CSS background (no-repeat, stretched to the row): the row's field and its hand-drawn underline. */
function stripBg(seed: number, fill: string): string {
  const body = tornRectPath({ seed, w: 1000, h: 100, tear: 7, perSide: 60 });
  const under = wobbleLine({ seed: seed + 3, x1: 4, y1: 94, x2: 996, y2: 94, amp: 3, step: 14 });
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1000 100' preserveAspectRatio='none'><path d='${body}' fill='${fill}'/><path d='${under}' fill='none' stroke='${M.ink}' stroke-width='2.5' vector-effect='non-scaling-stroke'/></svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
}

function Ledger({ hot, onHot }: { hot: string | null; onHot: (id: string | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const bgs = useMemo(() => COURSES.map((_, i) => stripBg(800 + i * 9, ROW_SKINS[i]!)), []);
  const hotBg = useMemo(() => COURSES.map((_, i) => stripBg(800 + i * 9, M.magenta)), []);
  return (
    <section className="rp-ledger rm-ledger" aria-labelledby="rp-bill">
      <Slab seed={81} className="rm-slab-ledger" />
      <div className="rm-collage rm-collage-ledger">
        <Pic name="challenger" seed={82} caption={cap(t).challenger} className="rm-p-chall rm-spin-slow rm-depth-2" />
        <Pic name="copperpot" seed={84} caption={cap(t).copperpot} className="rm-p-copper rm-depth-1" sizes="(max-width: 800px) 46vw, 18vw" />
        <Pic name="bass" seed={85} caption={cap(t).bass} className="rm-p-bass rm-depth-3" sizes="(max-width: 800px) 50vw, 20vw" />
        <Pic name="market" seed={86} caption={cap(t).market} className="rm-p-market rm-depth-2" sizes="(max-width: 800px) 50vw, 18vw" />
        <Pic name="ledger-strip" seed={87} className="rm-p-lstrip" sizes="(max-width: 800px) 18vw, 7vw" />
      </div>
      <h2 id="rp-bill" className="rm-ledger-h">
        <Field seed={83} tear={4} />
        <span>
          {t('menu.billTitle', { defaultValue: 'The bill of fare' })} · {t('menu.billKicker', { defaultValue: 'Winter, as served' })}
        </span>
      </h2>
      <table className="rp-table rm-table" aria-label={t('menu.globeList', { defaultValue: 'The nine courses' })}>
        <thead>
          <tr style={{ ['--strip' as string]: stripBg(799, M.plum) }}>
            <th scope="col">{t('menu.colNo', { defaultValue: 'No.' })}</th>
            <th scope="col">{t('menu.colCourse', { defaultValue: 'Course' })}</th>
            <th scope="col">{t('course.technique', { defaultValue: 'Technique' })}</th>
            <th scope="col" className="rp-num">
              {t('menu.colMm', { defaultValue: 'mm' })}
            </th>
            <th scope="col" className="rp-num">
              {t('menu.colTemp', { defaultValue: '°C' })}
            </th>
            <th scope="col">{t('course.wine', { defaultValue: 'In the glass' })}</th>
          </tr>
        </thead>
        <tbody>
          {COURSES.map((c, i) => {
            const text = courseText(c.id, t);
            const isHot = hot === c.id;
            return (
              <tr
                key={c.id}
                data-hot={isHot ? 'true' : 'false'}
                style={{ ['--strip' as string]: isHot ? hotBg[i] : bgs[i], ['--k' as string]: i }}
                onMouseEnter={() => onHot(c.id)}
                onMouseLeave={() => onHot(null)}
              >
                <td className="rp-t-no">{String(c.no).padStart(2, '0')}</td>
                <th scope="row" className="rp-t-name">
                  <RrLink to={`/rebar-rutabaga/menu/${c.id}`} onFocus={() => onHot(c.id)} onBlur={() => onHot(null)}>
                    {text.name}
                  </RrLink>
                  {c.signature ? <span className="rp-sig">{t('menu.signature', { defaultValue: 'The one on the sign' })}</span> : null}
                </th>
                <td>{techniqueText(c.technique, t).name}</td>
                <td className="rp-num" data-unit=" mm">
                  {c.diameterMm}
                </td>
                <td className="rp-num" data-unit=" °C">
                  {c.tempC}
                </td>
                <td>
                  {text.pairing}
                  <span className="rm-juice">
                    {t('menu.max.juiceShort', { defaultValue: 'Juice:' })} {juicePairing(c.id, t)}
                  </span>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <Ground name="market" also="quilt" seed={3360} />
    </section>
  );
}


// ── the bath, in three drawings that bubble ──────────────────────────────

const wl = (seed: number, x1: number, y1: number, x2: number, y2: number, amp = 1.4) => wobbleLine({ seed, x1, y1, x2, y2, amp, step: 4 });

/** Bubbles that rise through a drawing at rest: lumpy rings, each with its own size, lane and delay. */
function Bubbles({ seed, x0, x1, y }: { seed: number; x0: number; x1: number; y: number }) {
  const next = rng(seed);
  return (
    <g className="rm-bubbles">
      {Array.from({ length: 7 }, (_, i) => {
        const x = x0 + next() * (x1 - x0);
        const r = 1.6 + next() * 3.2;
        return (
          <path
            key={i}
            className="rm-bubble"
            d={blobPath({ seed: seed + i * 7, cx: x, cy: y - next() * 10, r, points: 96, roughness: 0.24, spikes: 0.04, aspect: 0.8 + ((seed + i) % 5) * 0.1 })}
            style={{ ['--d' as string]: `${(next() * 3).toFixed(2)}s`, ['--rise' as string]: `${-(18 + next() * 26).toFixed(1)}px` }}
          />
        );
      })}
    </g>
  );
}

function Bath() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const c = cap(t);
  const steps = [
    {
      n: 'I',
      skin: 'sky',
      title: t('menu.bath1Title', { defaultValue: 'Bind' }),
      body: t('menu.bath1Body', {
        defaultValue:
          'The liquid takes half a per cent of sodium alginate, blended and rested overnight so the air leaves it. Or, for reverse spheres, two per cent calcium lactate, which tastes of nothing.',
      }),
      art: (
        <>
          <path d={wl(1, 42, 18, 98, 18) + wl(2, 48, 18, 52, 100) + wl(3, 52, 100, 88, 100) + wl(4, 88, 100, 92, 18)} />
          <path d={wl(5, 50, 52, 90, 52, 2)} strokeDasharray="4 3" />
          <path d={wl(6, 70, 6, 70, 40) + wl(7, 62, 32, 70, 40, 0.6) + wl(8, 70, 40, 78, 32, 0.6)} />
          <Bubbles seed={11} x0={56} x1={84} y={92} />
        </>
      ),
    },
    {
      n: 'II',
      skin: 'lilac',
      title: t('menu.bath2Title', { defaultValue: 'Drop' }),
      body: t('menu.bath2Body', {
        defaultValue:
          'A spoon or a pipette lowers it into the bath behind the glass: calcium chloride at half a per cent, held at 4 °C. The skin begins the instant the two touch.',
      }),
      art: (
        <>
          <path d={wl(9, 66, 4, 74, 4) + wl(10, 74, 4, 74, 30) + wl(11, 74, 30, 70, 38, 0.5) + wl(12, 70, 38, 66, 30, 0.5) + wl(13, 66, 30, 66, 4)} />
          <path d={tornRectPath({ seed: 14, w: 100, h: 50, tear: 3, perSide: 40 })} transform="translate(20 58)" />
          <path d={wl(15, 22, 70, 118, 70, 2.4)} />
          <path className="rm-drop" d={blobPath({ seed: 16, cx: 70, cy: 86, r: 12, points: 96, roughness: 0.2, spikes: 0.03, aspect: 0.82 })} />
          <Bubbles seed={17} x0={30} x1={110} y={104} />
        </>
      ),
    },
    {
      n: 'III',
      skin: 'lime',
      title: t('menu.bath3Title', { defaultValue: 'Hold' }),
      body: t('menu.bath3Body', {
        defaultValue:
          'Forty-five seconds for a caviar pearl, three minutes for the rutabaga. Rinsed in cold water to stop the set, plated, and carried. At the table it holds for about four minutes.',
      }),
      art: (
        <>
          <path d={blobPath({ seed: 18, cx: 70, cy: 56, r: 40, points: 120, roughness: 0.12, spikes: 0.02, aspect: 1.06 })} />
          <path className="rm-hand" d={wl(19, 70, 56, 70, 22, 0.8) + wl(20, 70, 56, 92, 66, 0.8)} />
          <path d={wl(21, 70, 14, 70, 22, 0.4) + wl(22, 70, 98, 70, 90, 0.4) + wl(23, 28, 56, 36, 56, 0.4) + wl(24, 104, 56, 112, 56, 0.4)} />
          <path d={wobbleLine({ seed: 25, x1: 46, y1: 112, x2: 94, y2: 112, amp: 3, step: 3 })} />
        </>
      ),
    },
  ];
  const kick = t('menu.bathKicker', { defaultValue: 'Behind the glass' });
  const wraps = ['pw-d', 'pw-e', 'pw-f'] as const;
  return (
    <section className="rp-bath rm-bath" aria-labelledby="rp-bath">
      <Slab seed={90} className="rm-slab-bath" />
      <div aria-hidden="true" className="rm-splat" style={{ clipPath: splatCss({ seed: 97, fingers: 9 }) }} />
      <div className="rm-collage rm-collage-bath">
        <Pic name="lavoisier-bench" seed={91} caption={c.bench} className="rm-p-bench rm-depth-1" sizes="(max-width: 800px) 90vw, 46vw" />
        <Pic name="kuttrolf" seed={92} caption={c.kuttrolf} className="rm-p-kutt rm-bob rm-depth-3" sizes="(max-width: 800px) 30vw, 12vw" />
        <Pic name="iss-fizz" seed={93} caption={c.issFizz} className="rm-p-fizz rm-depth-4" sizes="(max-width: 800px) 36vw, 15vw" />
        <Pic name="wave" seed={98} caption={c.wave} className="rm-p-wave rm-depth-2" sizes="(max-width: 800px) 50vw, 20vw" />
        <Pic name="treasures" seed={99} caption={c.treasures} className="rm-p-treasures rm-depth-3" sizes="(max-width: 800px) 50vw, 18vw" />
        <Pic name="rembrandt-shell" seed={100} caption={c.shell} className="rm-p-shell rm-depth-1" ground sizes="(max-width: 800px) 40vw, 14vw" />
      </div>
      <div className="rm-bath-head">
        <h2 id="rp-bath" className="rm-h2">
          <Field seed={94} tear={4} />
          <span>{t('menu.bathTitle', { defaultValue: 'Every course starts in the same bath.' })}</span>
        </h2>
        {/* the kicker rides a wobbling line, like the meniscus it names */}
        <p className="rm-kicker rm-kick-bath rm-pathed">
          <Field seed={95} tear={6} />
          <svg viewBox="0 0 520 96" className="rm-path-svg">
            <path id="rm-kick-path" d={KICK_PATH} fill="none" />
            <text>
              <textPath href="#rm-kick-path" startOffset="3%">
                {kick}
              </textPath>
            </text>
          </svg>
        </p>
      </div>
      <ol className="rm-steps">
        {steps.map((s, i) => (
          <li key={s.n} className={`rm-step rm-skin-${s.skin}`} style={{ ['--tilt' as string]: `${[-2.5, 1.8, -1.2][i]}deg` }}>
            <Field seed={960 + i * 11} tear={3} />
            <svg viewBox="0 0 140 120" width="140" height="120" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              {s.art}
            </svg>
            <p className="rm-step-n">{s.n}</p>
            <h3 className="rm-h3">{s.title}</h3>
            <WrapCut name={wraps[i]!} side={i === 1 ? 'start' : 'end'} />
            <p>{s.body}</p>
            {i < 2 ? (
              <svg className="rm-bolt" viewBox="0 0 60 200" aria-hidden="true">
                <path d={boltPath({ seed: 980 + i, x1: 30, y1: 4, x2: 30, y2: 196, w: 22, teeth: 4 })} />
              </svg>
            ) : null}
          </li>
        ))}
      </ol>
      <Ground name="sea" also="market" seed={3410} />
    </section>
  );
}

/** The wobbling line the bath's kicker is set on: straight steps, never a curve command. */
const KICK_PATH = (() => {
  const r = rng(96);
  const pts: string[] = [];
  for (let x = 0; x <= 520; x += 6) pts.push(`${x} ${(58 + Math.sin(x / 58) * 20 + (r() - 0.5) * 2).toFixed(1)}`);
  return `M${pts.join('L')}`;
})();

// ── what it costs: the price list, its leaders a trail of seeds ──────────

const SEED_INKS = [M.magenta, M.plum, M.teal, M.tang, M.moss, M.ink];

/** The seeds a leader is strewn with: drawn once, then placed by `<use>` (a leader holds about forty). */
const SEED_SHAPES = Array.from({ length: 8 }, (_, k) =>
  blobPath({ seed: 4100 + k * 13, cx: 0, cy: 0, r: 2.2 + (k % 4) * 0.7, points: 96, roughness: 0.25, spikes: 0.06, aspect: 1.3 + (k % 3) * 0.25 }),
);

function SeedDefs() {
  return (
    <svg className="rm-seed-defs" width="0" height="0" aria-hidden="true" focusable="false">
      <defs>
        {SEED_SHAPES.map((d, k) => (
          <path key={k} id={`rm-seed-${k}`} d={d} />
        ))}
      </defs>
    </svg>
  );
}

/** An organic leader: a wandering stroke strewn with seeds of different shapes and colours, cropped to its width. */
function Leader({ seed }: { seed: number }) {
  const next = rng(seed);
  const seeds: ReactNode[] = [];
  for (let x = 10; x < 590; x += 14 + next() * 12) {
    const k = Math.floor(next() * SEED_SHAPES.length);
    const y = 7 + (next() - 0.5) * 4;
    seeds.push(<use key={x} href={`#rm-seed-${k}`} x={x.toFixed(1)} y={y.toFixed(1)} fill={SEED_INKS[Math.floor(next() * SEED_INKS.length)]} />);
  }
  return (
    <svg className="rm-leader" viewBox="0 0 600 14" preserveAspectRatio="xMinYMid slice" aria-hidden="true">
      <path d={wobbleLine({ seed, x1: 0, y1: 7, x2: 600, y2: 7, amp: 2.5, step: 8 })} fill="none" stroke={M.ink} strokeWidth="1" strokeDasharray="2 5" />
      {seeds}
    </svg>
  );
}

/** A luggage tag's eyelet: a lumpy punched hole with its string trailing off. Decorative. */
function Eyelet({ seed }: { seed: number }) {
  return (
    <svg className="rm-eyelet" viewBox="0 0 60 40" aria-hidden="true">
      <path d={wobbleLine({ seed: seed + 1, x1: 14, y1: 20, x2: -40, y2: 36, amp: 3, step: 4 })} fill="none" stroke={M.ink} strokeWidth="1.6" />
      <path d={blobPath({ seed, cx: 14, cy: 20, r: 6, points: 96, roughness: 0.18, spikes: 0.03, aspect: 0.86 })} fill={M.ink} />
    </svg>
  );
}

const BTN_PATCH = [jitterPolygonCss({ seed: 1201, tear: 9, perSide: 18 }), jitterPolygonCss({ seed: 1202, tear: 9, perSide: 18 })];

function Cost() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const c = cap(t);
  const rows: [string, string][] = [
    [t('menu.priceLabel', { defaultValue: 'The menu, per guest · nine courses' }), kr(MENU_PRICE_SEK)],
    [t('book.wine', { ns: 'c-rebar-rutabaga', defaultValue: 'Wine pairing' }), kr(WINE_PAIRING_SEK)],
    [t('book.juice', { ns: 'c-rebar-rutabaga', defaultValue: 'Juice pairing' }), kr(JUICE_PAIRING_SEK)],
    [t('book.atTable', { ns: 'c-rebar-rutabaga', defaultValue: 'At table' }), t('book.atTableValue', { ns: 'c-rebar-rutabaga', defaultValue: '2 h 50 min' })],
    [t('menu.service', { defaultValue: 'Service' }), t('menu.serviceValue', { defaultValue: 'Included' })],
    [t('menu.changes', { defaultValue: 'Menu changes' }), t('menu.changesValue', { defaultValue: 'Four times a year' })],
  ];
  return (
    <section className="rp-cost rm-cost" aria-labelledby="rp-price">
      <Slab seed={1100} className="rm-slab-cost-a" />
      <Slab seed={1101} className="rm-slab-cost-b" />
      <div className="rm-collage rm-collage-cost">
        <Pic name="melon" seed={1102} caption={c.melon} className="rm-p-melon rm-depth-2" sizes="(max-width: 800px) 60vw, 28vw" />
        <Pic name="wpa" seed={1103} caption={c.wpa} className="rm-p-wpa rm-depth-1" sizes="(max-width: 800px) 60vw, 26vw" />
        <Pic name="cabbage" seed={1104} caption={c.cabbage} className="rm-p-cabbage rm-bob rm-depth-3" sizes="(max-width: 800px) 28vw, 11vw" />
        <Pic name="jar-blue" seed={1105} caption={c.jarBlue} className="rm-p-jarblue rm-bob rm-depth-4" sizes="(max-width: 800px) 22vw, 9vw" />
        <Pic name="coal" seed={1106} caption={c.coal} className="rm-p-coal rm-depth-2" sizes="(max-width: 800px) 24vw, 10vw" />
        <Pic name="berry-bowl" seed={1109} className="rm-p-berry rm-seam" sizes="(max-width: 800px) 30vw, 10vw" />
        <Pic name="ostrich-cup" seed={1110} caption={c.ostrich} className="rm-p-ostrich rm-seam rm-bob" sizes="(max-width: 800px) 26vw, 9vw" />
        <Pic name="dragon-ladle" seed={1111} className="rm-p-ladle rm-seam" sizes="(max-width: 800px) 34vw, 12vw" />
        <Pic name="lacquer-round" seed={1112} className="rm-p-lacquer rm-seam rm-spin-slow" sizes="(max-width: 800px) 26vw, 9vw" />
      </div>
      <div className="rm-cost-head">
        <Field seed={1107} tear={3} />
        <p className="rm-kicker rm-kick-cost">{t('menu.priceKicker', { defaultValue: 'One menu, one price' })}</p>
        <h2 id="rp-price" className="rm-h2 rm-h2-cost">
          {t('menu.priceTitle', { defaultValue: 'What it costs' })}
        </h2>
        {/* the price on a luggage tag, a starburst behind it */}
        <div className="rm-pricetag" aria-hidden="true">
          <div className="rm-burst" style={{ clipPath: starburstCss({ seed: 1113, rays: 19, inner: 0.62 }) }} />
          <p className="rm-bigprice">
            <span className="rm-field rm-tagfield" data-p="1" style={{ clipPath: tagCss(1114) }} />
            <Eyelet seed={1115} />
            <bdi>{kr(MENU_PRICE_SEK)}</bdi>
          </p>
        </div>
        <div className="rm-cost-actions">
          <Link to="/rebar-rutabaga/reservations" className="rm-btn rm-btn-solid">
            <span aria-hidden="true" className="rm-btn-patch" style={{ clipPath: BTN_PATCH[0] }} />
            <span className="rm-btn-word">{t('menu.priceCta', { defaultValue: 'Take a table' })}</span>
          </Link>
          <Link to="/rebar-rutabaga/cellar" className="rm-btn rm-btn-ghost">
            <span aria-hidden="true" className="rm-btn-patch" style={{ clipPath: BTN_PATCH[1] }} />
            <span className="rm-btn-word">{t('menu.cellarCta', { defaultValue: 'The pairings' })}</span>
          </Link>
        </div>
      </div>
      <SeedDefs />
      <dl className="rm-leaders">
        {rows.map(([k, v], i) => (
          <div key={k} className="rm-tag" style={{ ['--k' as string]: i }}>
            <Field seed={1108 + i} clip={tagCss(1120 + i * 3)} />
            <Eyelet seed={1140 + i} />
            <dt>{k}</dt>
            <Leader seed={1300 + i * 37} />
            <dd>
              <bdi>{v}</bdi>
            </dd>
          </div>
        ))}
      </dl>
      <Ground name="weave" also="treasures" seed={3460} />
    </section>
  );
}

/** A ribbon across the closing line: cobalt with a quilt scan multiplied in, clipped to its swallow-tailed outline. */
const RIBBON_D = ribbonPath({ seed: 1402, x1: 10, y1: 90, x2: 990, y2: 60, w: 70, amp: 26 });
function Ribbon() {
  return (
    <svg className="rm-ribbon" viewBox="0 0 1000 160" preserveAspectRatio="none" aria-hidden="true">
      <defs>
        <clipPath id="rm-ribbon-clip">
          <path d={RIBBON_D} />
        </clipPath>
      </defs>
      <g clipPath="url(#rm-ribbon-clip)">
        <path d={RIBBON_D} fill={M.cobalt} />
        <image href={`${DIR}/tex-quilt-900.webp`} x="0" y="0" width="1000" height="160" preserveAspectRatio="xMidYMid slice" className="rm-ribbon-tex" />
      </g>
    </svg>
  );
}

export function MenuPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [hot, setHot] = useState<string | null>(null);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const boardsRef = useRef<HTMLDivElement | null>(null);
  const lastY = useRef<number | null>(null);
  const lean = useRef(0);
  // Scroll speed leans the three specimen boards, and they spring back when the scroll stops.
  const tier = useLiveLoop(
    rootRef,
    (_s, dt) => {
      const wrap = boardsRef.current;
      if (!wrap || tier !== 'full') return;
      const y = window.scrollY;
      const v = lastY.current === null || dt === 0 ? 0 : (y - lastY.current) / dt;
      lastY.current = y;
      const target = Math.max(-6, Math.min(6, v / 260));
      const next = lean.current + (target - lean.current) * Math.min(1, dt * 6);
      if (Math.abs(next - lean.current) < 0.005 && Math.abs(next) < 0.01) return;
      lean.current = next;
      for (const b of wrap.querySelectorAll<HTMLElement>(':scope > .rm-board')) b.style.transform = `skewY(${next.toFixed(2)}deg)`;
      // still springing back: stay on every frame until the boards stand straight
      return true;
    },
    {
      onStill: () => boardsRef.current?.querySelectorAll<HTMLElement>(':scope > .rm-board').forEach((b) => b.style.removeProperty('transform')),
      scroll: true,
    },
  );
  return (
    <div className="rp-page rp-p-menu" ref={rootRef} data-tier={tier}>
      <Head />
      <PlateZone hot={hot} onHot={setHot} />
      <Labels hot={hot} onHot={setHot} boardsRef={boardsRef} />
      <Ledger hot={hot} onHot={setHot} />
      <Bath />
      <Cost />
      <div className="rm-close">
        <Slab seed={1400} className="rm-slab-close" />
        <Ribbon />
        <div className="rm-collage rm-collage-close">
          <Pic name="globe-table" seed={1403} className="rm-p-globe rm-seam rm-bob" sizes="(max-width: 800px) 28vw, 10vw" />
          <Pic name="notebook" seed={1404} className="rm-p-notebook rm-seam" sizes="(max-width: 800px) 28vw, 10vw" />
          <Pic name="eggs" seed={1405} className="rm-p-closeeggs" sizes="(max-width: 800px) 40vw, 16vw" />
        </div>
        <p className="rp-menu-close rm-close-line">
          <Field seed={1401} tear={5} />
          <span>{t('menu.closingLine', { defaultValue: 'Course three has been in the bath since you parked.' })}</span>
        </p>
        <Ground name="treasures" also="weave" seed={3510} />
      </div>
    </div>
  );
}
