/**
 * Reservations, maximalist (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Reservations" and
 * "Second pass"): a carnival ledger. Circus posters, the Cloisters playing cards, tarot and palmistry, calligraphy
 * from three hands, nebulae, fireworks, old Göteborg, warblers, shells, beetles and vegetables, all in scarlet, royal
 * purple, gold, emerald and candy pink, with tangerine, cyan, lime, cobalt and oxblood thrown in to clash.
 *
 * It keeps everything the plain page had: the open month with its nights, seatings, tally marks and seats left, the
 * working form (BookingLedger.tsx, behaviour untouched), the facts of a booking, the five house rules, the email for
 * large parties and a signed-in guest's own tables. It adds each night's moon and Swedish name day, a typed card for
 * today, the season's produce week by week with the kitchen's pick, and the house's reason beside every rule.
 * Sources: `sources/reservations.md`.
 *
 * Layers. Each section lies on a toned picture (back), carries posters and cards around its slips (middle) and a few
 * cut-outs that overlap a slip's edge (front, decorative, never over words). Text sits on paper scans, never on flat
 * colour; the form and the chosen night sit on the calmest field, the cream paper, with the chaos around them.
 *
 * Motion is CSS only, and none of it runs under Still: at rest the cards shuffle, posters bob and sway, the ticker
 * crawls and the price's starburst turns; on scroll (scroll-driven animations, longhands only) the pictures ride three
 * parallax depths. Choosing a night throws confetti (BookingLedger.tsx). Sections after the first are
 * `content-visibility: auto`, so nothing off screen is painted. The server renders the still composition.
 */
import { Fragment, useMemo } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { stockholmNow } from '@/lib/rebar-rutabaga/hours';
import type { TFunction } from 'i18next';
import { JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/prices';
import { bookableMonth, serviceDatesIn } from '@/lib/rebar-rutabaga/booking';
import { moonAt } from '@/lib/rebar-rutabaga/home-almanac';
import { arrowPath, boltPath, jitterPolygonCss, polygonCss, ribbonPath, scribblePath, splatCss, starburstCss, tapeCss, tornPoints } from '@/lib/rebar-rutabaga/organic';
import { PRODUCE_SV, nightMoon, produceIn, weekProduce, weeksOf, type ProduceId } from '@/lib/rebar-rutabaga/reservations-almanac';
import { nameDay } from '@/lib/rebar-rutabaga/reservations-namnsdag';
import { policyText } from './copy';
import { moonName, produceGloss, reservationsCaptions, ruleNote, type CaptionedPic } from './reservations-copy';
import { BookingLedger, Moon } from './BookingLedger';
import { useKronor } from './shared';
import { collage } from './collage';

/** House rules, in the order they are worth reading. Words are in `copy.ts`, their reasons in `reservations-copy.ts`. */
const POLICY_IDS = ['allergies', 'lateness', 'children', 'photographs', 'floor'] as const;

const DIR = '/rebar-rutabaga/collage/reservations';

/** Every picture: its two widths, the larger one's height, and whether it is a cut-out (alpha) or a masked rectangle. */
const PICS = {
  kinghorns: { w: [260, 520], h: 1063, cut: false },
  queenhorns: { w: [260, 520], h: 1063, cut: false },
  kinghelmet: { w: [260, 520], h: 790, cut: true },
  tarocchi: { w: [260, 520], h: 774, cut: false },
  houseofcards: { w: [300, 600], h: 582, cut: false },
  sealions: { w: [250, 500], h: 721, cut: false },
  flights: { w: [450, 900], h: 511, cut: false },
  hix: { w: [340, 680], h: 878, cut: false },
  elephants: { w: [350, 700], h: 640, cut: false },
  penmanship: { w: [450, 900], h: 645, cut: true },
  nastaliq: { w: [260, 520], h: 855, cut: false },
  siyahmashq: { w: [300, 600], h: 816, cut: true },
  bellini: { w: [200, 400], h: 696, cut: false },
  palmistry: { w: [340, 680], h: 521, cut: false },
  carnivalsnow: { w: [360, 720], h: 735, cut: false },
  antnebula: { w: [340, 680], h: 531, cut: false },
  aurorae: { w: [260, 520], h: 737, cut: false },
  fireworks: { w: [440, 880], h: 282, cut: true },
  juggler: { w: [320, 640], h: 564, cut: false },
  harlequin: { w: [220, 440], h: 915, cut: true },
  zodiacdragon: { w: [220, 440], h: 674, cut: true },
  cabbagepot: { w: [320, 640], h: 476, cut: true },
  kronan: { w: [300, 600], h: 517, cut: false },
  market: { w: [300, 600], h: 493, cut: false },
  fishfleet: { w: [300, 600], h: 502, cut: false },
  harbor: { w: [300, 600], h: 498, cut: false },
  torg: { w: [450, 900], h: 609, cut: false },
  warbler: { w: [260, 520], h: 756, cut: true },
  hoodedwarbler: { w: [240, 480], h: 643, cut: true },
  whippoorwill: { w: [320, 640], h: 695, cut: false },
  harlequinduck: { w: [320, 640], h: 334, cut: true },
  octopus: { w: [210, 420], h: 280, cut: true },
  nautilus: { w: [210, 420], h: 613, cut: true },
  shell: { w: [300, 600], h: 429, cut: false },
  bonneaventure: { w: [320, 640], h: 491, cut: false },
  fortune1608: { w: [260, 520], h: 698, cut: true },
  aceofspades: { w: [220, 440], h: 617, cut: true },
  knavehorns: { w: [260, 520], h: 1063, cut: false },
  tarotbeaker: { w: [220, 440], h: 588, cut: true },
  equestrienne: { w: [320, 640], h: 436, cut: false },
  ponybaboon: { w: [240, 480], h: 621, cut: false },
  circusgame: { w: [450, 900], h: 664, cut: false },
  arcticseals: { w: [450, 900], h: 294, cut: false },
  greatdanes: { w: [350, 700], h: 417, cut: false },
  harlequin1885: { w: [320, 640], h: 768, cut: false },
  bagpiper: { w: [200, 400], h: 591, cut: true },
  lunardi: { w: [260, 520], h: 784, cut: false },
  montgolfiere: { w: [400, 800], h: 360, cut: false },
  trifid: { w: [300, 600], h: 738, cut: false },
  starstorm: { w: [600, 1200], h: 1200, cut: false },
  comet1811: { w: [300, 600], h: 448, cut: false },
  ikenohata: { w: [550, 1100], h: 689, cut: false },
  insects: { w: [400, 800], h: 370, cut: true },
  stagbeetle: { w: [180, 360], h: 498, cut: true },
  greenbeetle: { w: [300, 600], h: 421, cut: true },
  vegsheet: { w: [450, 900], h: 631, cut: false },
  vegstill: { w: [400, 800], h: 541, cut: false },
  taliq: { w: [260, 520], h: 765, cut: false },
  crazyquilt: { w: [600, 1200], h: 1182, cut: false },
  marbled: { w: [450, 900], h: 1199, cut: false },
  ledger: { w: [450, 900], h: 1500, cut: false },
} as const;
type PicName = keyof typeof PICS;

type Layer = 'mid' | 'front';
type Move = 'shuffle' | 'bob' | 'sway' | 'tumble' | 'drift';

/**
 * A placed picture. `x`, `y` are its start corner in per cent of its section, `w` its width in per cent; `m` gives
 * the same three on a phone. `d` is its parallax depth (1 to 3).
 */
interface Spot {
  n: PicName;
  x: number;
  y: number;
  w: number;
  r?: number;
  m?: readonly [number, number, number];
  layer?: Layer;
  move?: Move;
  d?: 1 | 2 | 3;
  cap?: CaptionedPic;
  tape?: boolean;
  /** Narrow screens leave it out (it would cover words there). */
  wide?: boolean;
}

function spotStyle(s: Spot): CSSProperties {
  const [mx, my, mw] = s.m ?? [s.x, s.y, s.w];
  return {
    '--x': `${s.x}%`,
    '--y': `${s.y}%`,
    '--w': `${s.w}%`,
    '--r': `${s.r ?? 0}deg`,
    '--mx': `${mx}%`,
    '--my': `${my}%`,
    '--mw': `${mw}%`,
  } as CSSProperties;
}

/** One picture: blob-masked unless it is a cut-out, with a scrap of tape if asked, and a torn tag for its caption. */
function Pic({ spot, seed, eager = false, caps }: { spot: Spot; seed: number; eager?: boolean; caps: Record<CaptionedPic, string> }) {
  const p = PICS[spot.n];
  const mask = p.cut ? undefined : polygonCss({ seed, roughness: 0.2, spikes: 0.06 });
  const cls = `rs-pic rs-${spot.layer ?? 'mid'} rs-d${spot.d ?? 1}${spot.wide ? ' rs-wide' : ''}`;
  const img = (
    <span className={`rs-pic-move rs-m-${spot.move ?? 'bob'}`} style={{ '--delay': `${-(seed % 7) * 0.9}s` } as CSSProperties}>
      <img
        src={`${DIR}/${spot.n}-${p.w[0]}.webp`}
        srcSet={`${DIR}/${spot.n}-${p.w[0]}.webp ${p.w[0]}w, ${DIR}/${spot.n}-${p.w[1]}.webp ${p.w[1]}w`}
        sizes={`(max-width: 760px) ${Math.round((spot.m?.[2] ?? spot.w) * 3.9)}px, ${Math.round(spot.w * 12)}px`}
        width={p.w[1]}
        height={p.h}
        alt=""
        loading={eager ? 'eager' : 'lazy'}
        decoding="async"
        style={mask ? { clipPath: mask } : undefined}
      />
      {spot.tape ? <span className="rs-tape" style={{ clipPath: tapeCss({ seed: seed + 3 }) }} /> : null}
    </span>
  );
  if (!spot.cap) {
    return (
      <span className={cls} style={spotStyle(spot)} aria-hidden="true">
        {img}
      </span>
    );
  }
  return (
    <figure className={`${cls} rs-figure`} style={spotStyle(spot)}>
      <span aria-hidden="true">{img}</span>
      <figcaption className="rs-cap">
        <span aria-hidden="true" className="rs-cap-shape" style={{ clipPath: tornCss(seed + 900, 200, 44, 5) }} />
        <span className="rs-cap-text">{caps[spot.cap]}</span>
      </figcaption>
    </figure>
  );
}

/** A section's usual size in CSS pixels on a wide screen (1280) and a phone (390), for laying out its collage. */
type SecBox = { wide: readonly [number, number]; narrow: readonly [number, number] };

/**
 * The pictures a section lies on. One picture alone fills it (the head, on the first screen, where every byte
 * counts). Given several and the section's usual size, the first lies under the whole section and the rest are torn
 * into a collage over it (`collage.ts`): about five pieces a screen, large and mid-sized, at different heights,
 * tilts and outlines, so no line across the section stays on one picture and no join runs level across the page.
 */
function Back({ n, sizes, eager = false, box, seed = 0 }: { n: PicName | readonly PicName[]; sizes: string; eager?: boolean; box?: SecBox; seed?: number }) {
  const list = typeof n === 'string' ? [n] : n;
  const pieces = box && list.length > 1 ? collage(seed, list.length, { w: box.wide[0], h: box.wide[1], screen: 800 }, { w: box.narrow[0], h: box.narrow[1], screen: 844 }) : [];
  const img = (name: PicName) => {
    const p = PICS[name];
    return (
      <img
        src={`${DIR}/${name}-${p.w[0]}.webp`}
        srcSet={`${DIR}/${name}-${p.w[0]}.webp ${p.w[0]}w, ${DIR}/${name}-${p.w[1]}.webp ${p.w[1]}w`}
        sizes={sizes}
        width={p.w[1]}
        height={p.h}
        alt=""
        loading={eager ? 'eager' : 'lazy'}
        decoding="async"
      />
    );
  };
  return (
    <span className="rs-back" aria-hidden="true">
      {img(list[0]!)}
      {pieces.map((piece, i) => (
        <span
          key={i}
          className={`rs-cl${piece.wideOnly ? ' rs-cl-w' : ''}${piece.narrowOnly ? ' rs-cl-n' : ''}`}
          style={{ ...piece.vars, clipPath: piece.clip } as CSSProperties}
        >
          {img(list[piece.pic]!)}
        </span>
      ))}
    </span>
  );
}

/**
 * A torn sheet as a clip-path for a box of about `w` by `h` pixels, bitten `tear` pixels deep on every side: the
 * long edges of a short slip tear as hard as its short ones, so no edge of a slip reads as ruled.
 */
function tornCss(seed: number, w: number, h: number, tear: number): string {
  const pts = tornPoints({ seed, w, h, tear, perSide: Math.max(40, Math.round(Math.max(w, h) / 14)) });
  return `polygon(${pts.map(([x, y]) => `${Math.round((x / w) * 1000) / 10}% ${Math.round((y / h) * 1000) / 10}%`).join(', ')})`;
}

/** A slip of paper scan behind words: torn, in one of four tones. */
function Paper({ seed, tone, tear = 7, box = [360, 140] }: { seed: number; tone: 'cream' | 'candy' | 'gold' | 'mint'; tear?: number; box?: readonly [number, number] }) {
  return <span aria-hidden="true" className={`rs-paper rs-paper-${tone}`} style={{ clipPath: tornCss(seed, box[0], box[1], tear) }} />;
}

/** The zigzag that splits two sections, overlapping both. */
function Bolt({ seed, tone }: { seed: number; tone: 'gold' | 'scarlet' | 'lime' | 'cyan' }) {
  const d = useMemo(() => boltPath({ seed, x1: 0, y1: 30, x2: 1000, y2: 30, w: 9, teeth: 14 }), [seed]);
  return (
    <svg className={`rs-bolt rs-bolt-${tone}`} viewBox="0 0 1000 60" preserveAspectRatio="none" aria-hidden="true">
      <path d={d} />
    </svg>
  );
}

/** Words cut from different papers, as on a ransom note. The sentence stays one string for a screen reader. */
function Ransom({ text, as: Tag = 'span', className }: { text: string; as?: 'h1' | 'h2' | 'span'; className?: string }) {
  const words = text.split(/\s+/).filter(Boolean);
  return (
    <Tag className={`rs-ransom ${className ?? ''}`}>
      {words.map((w, i) => (
        <span key={i} className={`rs-rw rs-rw-${i % 6}`} style={{ '--rr': `${((i * 47) % 11) - 5}deg` } as CSSProperties}>
          <span aria-hidden="true" className="rs-rw-shape" style={{ clipPath: jitterPolygonCss({ seed: 60 + i, tear: 4, perSide: 6 }) }} />
          <bdi className="rs-rw-text">{w}</bdi>
          {i < words.length - 1 ? ' ' : null}
        </span>
      ))}
    </Tag>
  );
}

/** `YYYY-MM-DD` of `now` in Göteborg. */
const stockholmIso = (now: Date) => {
  const { y, m, d } = stockholmNow(now);
  return `${y}-${String(m).padStart(2, '0')}-${String(d).padStart(2, '0')}`;
};

// ── the placed pictures, by section ───────────────────────────────────

const HEAD: readonly Spot[] = [
  { n: 'queenhorns', x: 9, y: 9, w: 12, r: 3, m: [14, 3, 24], move: 'shuffle', d: 2 },
  { n: 'knavehorns', x: 17, y: 3, w: 11, r: 14, m: [30, 0, 22], move: 'shuffle', d: 1, wide: true },
  { n: 'kinghorns', x: 1, y: 4, w: 12, r: -11, m: [-4, 1, 26], move: 'shuffle', d: 1, cap: 'kinghorns' },
  { n: 'sealions', x: 80, y: 2, w: 16, r: 6, m: [74, 1, 28], move: 'sway', d: 2, cap: 'sealions' },
  { n: 'hix', x: 85, y: 44, w: 14, r: -7, m: [78, 70, 24], move: 'bob', d: 1 },
  { n: 'carnivalsnow', x: 66, y: 54, w: 15, r: 4, m: [56, 78, 30], move: 'sway', d: 3, cap: 'carnivalsnow' },
  { n: 'lunardi', x: 1, y: 52, w: 11, r: 8, m: [0, 82, 22], move: 'bob', d: 2, cap: 'lunardi', tape: true },
  { n: 'fireworks', x: 32, y: -3, w: 36, r: -3, m: [20, -1, 70], move: 'drift', d: 3 },
  { n: 'harlequin', x: 14, y: 50, w: 9, r: -4, m: [0, 58, 14], layer: 'front', move: 'sway', d: 2 },
  { n: 'aceofspades', x: 72, y: 18, w: 7, r: -16, m: [86, 12, 12], layer: 'front', move: 'tumble', d: 1 },
  { n: 'zodiacdragon', x: 52, y: 80, w: 11, r: 6, m: [82, 92, 18], layer: 'front', move: 'drift', d: 2 },
];

// The sides hold more than an empty book needs: a column shows as many as fit beside the book and drops the rest.
const BOOK_LEFT: readonly Spot[] = [
  { n: 'palmistry', x: 0, y: 0, w: 90, r: -5, cap: 'palmistry', move: 'bob', d: 1 },
  { n: 'tarocchi', x: 0, y: 0, w: 80, r: 4, cap: 'tarocchi', move: 'shuffle', d: 2 },
  { n: 'juggler', x: 0, y: 0, w: 86, r: -3, move: 'sway', d: 1, tape: true },
  { n: 'circusgame', x: 0, y: 0, w: 88, r: 3, move: 'bob', d: 2 },
  { n: 'harlequin1885', x: 0, y: 0, w: 74, r: -4, move: 'sway', d: 1 },
  { n: 'sealions', x: 0, y: 0, w: 76, r: 5, move: 'bob', d: 2, tape: true },
];
const BOOK_RIGHT: readonly Spot[] = [
  { n: 'bonneaventure', x: 0, y: 0, w: 90, r: 5, move: 'bob', d: 2, tape: true },
  { n: 'fortune1608', x: 0, y: 0, w: 82, r: -4, cap: 'fortune1608', move: 'sway', d: 1 },
  { n: 'equestrienne', x: 0, y: 0, w: 90, r: 3, cap: 'equestrienne', move: 'bob', d: 2 },
  { n: 'greatdanes', x: 0, y: 0, w: 86, r: -5, move: 'sway', d: 1 },
  { n: 'ponybaboon', x: 0, y: 0, w: 72, r: 4, move: 'bob', d: 2, tape: true },
  { n: 'elephants', x: 0, y: 0, w: 84, r: -3, move: 'sway', d: 1 },
];
const BOOK_FRONT: readonly Spot[] = [
  { n: 'warbler', x: 74, y: -2, w: 8, r: 8, m: [76, -1, 22], layer: 'front', move: 'sway', d: 2 },
  { n: 'stagbeetle', x: 22, y: 92, w: 5, r: -20, m: [2, 97, 14], layer: 'front', move: 'tumble', d: 1 },
  { n: 'tarotbeaker', x: 20, y: 1, w: 6, r: -6, m: [4, -1, 15], layer: 'front', move: 'bob', d: 3 },
];

const MARGIN: readonly Spot[] = [
  { n: 'torg', x: 62, y: 2, w: 22, r: 4, m: [44, 1, 54], move: 'sway', d: 2, tape: true },
  { n: 'kronan', x: 84, y: 30, w: 15, r: -6, m: [70, 34, 30], move: 'bob', d: 1 },
  { n: 'market', x: 1, y: 3, w: 17, r: -4, m: [0, 1, 40], move: 'bob', d: 2, cap: 'market' },
  { n: 'fishfleet', x: 2, y: 58, w: 15, r: 6, m: [0, 62, 32], move: 'drift', d: 1 },
  { n: 'harbor', x: 82, y: 68, w: 16, r: 3, m: [66, 88, 34], move: 'sway', d: 3 },
  { n: 'montgolfiere', x: 40, y: 82, w: 18, r: -5, m: [30, 92, 40], move: 'bob', d: 2, tape: true },
  { n: 'greatdanes', x: 20, y: 80, w: 15, r: 7, m: [0, 90, 30], move: 'sway', d: 1, wide: true },
  { n: 'ikenohata', x: 3, y: 30, w: 19, r: -3, m: [0, 44, 44], move: 'drift', d: 2 },
  { n: 'whippoorwill', x: 60, y: 40, w: 10, r: -3, m: [74, 52, 26], layer: 'front', move: 'drift', d: 2 },
];

const RULES: readonly Spot[] = [
  { n: 'kinghelmet', x: 84, y: 0, w: 13, r: 8, m: [72, 0, 26], layer: 'front', move: 'shuffle', d: 2 },
  { n: 'bagpiper', x: 1, y: 14, w: 9, r: -5, m: [0, 18, 18], move: 'sway', d: 1 },
  { n: 'harlequin1885', x: 88, y: 20, w: 11, r: 5, m: [80, 22, 20], move: 'bob', d: 2 },
  { n: 'ponybaboon', x: 1, y: 36, w: 10, r: 4, m: [0, 38, 20], move: 'bob', d: 3 },
  { n: 'circusgame', x: 86, y: 42, w: 13, r: -4, m: [78, 44, 22], move: 'sway', d: 1 },
  { n: 'arcticseals', x: 2, y: 58, w: 16, r: -3, m: [0, 58, 24], move: 'drift', d: 2 },
  { n: 'elephants', x: 85, y: 62, w: 14, r: 6, m: [78, 64, 22], move: 'bob', d: 1 },
  { n: 'flights', x: 2, y: 78, w: 17, r: 5, m: [0, 80, 26], move: 'sway', d: 2, cap: 'flights' },
  { n: 'houseofcards', x: 82, y: 82, w: 15, r: -5, m: [74, 84, 26], move: 'shuffle', d: 1, cap: 'houseofcards' },
  { n: 'insects', x: 30, y: 1, w: 15, r: -8, m: [24, 1, 30], layer: 'front', move: 'drift', d: 2 },
  { n: 'greenbeetle', x: 46, y: 95, w: 7, r: 18, m: [44, 98, 16], layer: 'front', move: 'tumble', d: 1 },
  { n: 'octopus', x: 18, y: 46, w: 7, r: -12, m: [84, 34, 16], layer: 'front', move: 'drift', d: 3 },
  { n: 'nautilus', x: 74, y: 30, w: 6, r: 10, m: [86, 74, 13], layer: 'front', move: 'bob', d: 2 },
];

const ALM: readonly Spot[] = [
  { n: 'vegsheet', x: 2, y: 1, w: 20, r: -4, m: [0, 0, 46], move: 'bob', d: 1 },
  { n: 'antnebula', x: 78, y: 1, w: 18, r: 5, m: [56, 0, 42], move: 'sway', d: 2, cap: 'antnebula' },
  { n: 'penmanship', x: 26, y: 12, w: 24, r: -2, m: [10, 16, 58], move: 'drift', d: 3, cap: 'penmanship' },
  { n: 'nastaliq', x: 88, y: 26, w: 10, r: -6, m: [80, 28, 18], move: 'sway', d: 1, cap: 'nastaliq' },
  { n: 'siyahmashq', x: 1, y: 30, w: 12, r: 5, m: [0, 30, 18], move: 'bob', d: 2 },
  { n: 'bellini', x: 89, y: 50, w: 8, r: 4, m: [82, 50, 16], move: 'sway', d: 3 },
  { n: 'taliq', x: 1, y: 52, w: 10, r: -5, m: [0, 52, 17], move: 'bob', d: 1 },
  { n: 'trifid', x: 86, y: 70, w: 12, r: -3, m: [80, 70, 19], move: 'drift', d: 2 },
  { n: 'comet1811', x: 1, y: 72, w: 14, r: 6, m: [0, 72, 20], move: 'sway', d: 3, cap: 'comet1811' },
  { n: 'vegstill', x: 60, y: 88, w: 18, r: 3, m: [44, 92, 44], move: 'bob', d: 1 },
  { n: 'shell', x: 22, y: 88, w: 14, r: -6, m: [0, 92, 36], move: 'sway', d: 2 },
  { n: 'aurorae', x: 40, y: 92, w: 10, r: 7, m: [36, 95, 20], move: 'drift', d: 3, wide: true },
  { n: 'hoodedwarbler', x: 14, y: 22, w: 7, r: -10, m: [86, 12, 14], layer: 'front', move: 'sway', d: 2 },
  { n: 'harlequinduck', x: 76, y: 44, w: 10, r: 6, m: [72, 46, 22], layer: 'front', move: 'drift', d: 1, wide: true },
];

// ── sections ──────────────────────────────────────────────────────────

function Head({ caps, t, todayIso }: { caps: Record<CaptionedPic, string>; t: TFunction; todayIso: string }) {
  const kr = useKronor();
  const { i18n } = useTranslation('c-rebar-rutabaga');
  const lang = i18n.language || 'en';
  const today = nameDay(todayIso);
  const moon = moonAt(new Date(`${todayIso}T17:30:00Z`));
  const season = produceIn(todayIso.slice(0, 7));
  const longToday = new Date(`${todayIso}T12:00:00Z`).toLocaleDateString(lang, { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' });
  const ribbon = useMemo(() => ribbonPath({ seed: 12, x1: 0, y1: 30, x2: 1000, y2: 30, w: 46, amp: 10 }), []);
  const tickerWords = season.map((id) => PRODUCE_SV[id]);
  const tickerRun = (
    <>
      {tickerWords.map((w, i) => (
        <span key={i} className={`rs-tick rs-tick-${i % 5}`}>
          {w}
        </span>
      ))}
    </>
  );

  return (
    <header className="rs-sec rs-head">
      <Back n="starstorm" sizes="600px" eager />
      {HEAD.map((s, i) => (
        <Pic key={s.n} spot={s} seed={10 + i} eager caps={caps} />
      ))}

      <div className="rs-head-in">
        <p className="rs-stamp rs-stamp-head">
          <span aria-hidden="true" className="rs-splat" style={{ clipPath: splatCss({ seed: 5, fingers: 8 }) }} />
          <span className="rs-stamp-text">{t('book.eyebrow', { ns: 'c-rebar-rutabaga', defaultValue: 'Reservations' })}</span>
        </p>
        <Ransom as="h1" className="rs-title" text={t('book.pageTitle', { ns: 'c-rebar-rutabaga', defaultValue: 'Take a table.' })} />
        <p className="rs-lede">
          <Paper seed={21} tone="gold" />
          <span className="rs-lede-text">{t('book.opens', { ns: 'c-rebar-rutabaga', defaultValue: 'Bookings open on the first of each month at 09:00 CET, for the month after next.' })}</span>
        </p>
        <p className="rs-price">
          <span aria-hidden="true" className="rs-burst" style={{ clipPath: starburstCss({ seed: 9, rays: 18, inner: 0.62 }) }} />
          <span className="rs-price-n">
            <bdi>{kr(MENU_PRICE_SEK)}</bdi>
          </span>
          <span className="rs-luggage">
            <span aria-hidden="true" className="rs-luggage-shape" />
            <span className="rs-luggage-text">{t('book.perGuest', { ns: 'c-rebar-rutabaga', defaultValue: 'Per guest · nine courses' })}</span>
          </span>
        </p>
        <dl className="rs-index">
          <Paper seed={33} tone="mint" tear={6} box={[340, 110]} />
          <div>
            <dt>{t('reservations.max.cardToday', { ns: 'c-rebar-rutabaga', defaultValue: 'Today' })}</dt>
            <dd suppressHydrationWarning>{longToday}</dd>
          </div>
          <div>
            <dt>{t('reservations.max.cardNames', { ns: 'c-rebar-rutabaga', defaultValue: 'Name day' })}</dt>
            <dd lang="sv" suppressHydrationWarning>
              {today.names.length ? today.names.join(', ') : today.feast}
            </dd>
          </div>
          <div>
            <dt>{t('reservations.max.cardMoon', { ns: 'c-rebar-rutabaga', defaultValue: 'Moon tonight' })}</dt>
            <dd suppressHydrationWarning>
              {moonName(moon.phase, t)}, <bdi suppressHydrationWarning>{moon.lit}%</bdi>
            </dd>
          </div>
        </dl>
      </div>

      <div className="rs-ticker" aria-hidden="true">
        <svg className="rs-ticker-band" viewBox="0 0 1000 60" preserveAspectRatio="none">
          <path d={ribbon} />
        </svg>
        <span className="rs-ticker-run" lang="sv">
          <span className="rs-ticker-half">{tickerRun}</span>
          <span className="rs-ticker-half">{tickerRun}</span>
        </span>
      </div>
    </header>
  );
}

function Margin({ caps, t }: { caps: Record<CaptionedPic, string>; t: TFunction }) {
  const kr = useKronor();
  const facts: [string, string][] = [
    [t('book.nights', { ns: 'c-rebar-rutabaga', defaultValue: 'Nights' }), t('book.nightsValue', { ns: 'c-rebar-rutabaga', defaultValue: 'Wednesday – Saturday' })],
    [t('book.seatings', { ns: 'c-rebar-rutabaga', defaultValue: 'Seatings' }), '17:30 · 20:45'],
    [t('book.atTable', { ns: 'c-rebar-rutabaga', defaultValue: 'At table' }), t('book.atTableValue', { ns: 'c-rebar-rutabaga', defaultValue: '2 h 50 min' })],
    [t('book.wine', { ns: 'c-rebar-rutabaga', defaultValue: 'Wine pairing' }), kr(WINE_PAIRING_SEK)],
    [t('book.juice', { ns: 'c-rebar-rutabaga', defaultValue: 'Juice pairing' }), kr(JUICE_PAIRING_SEK)],
    [t('book.telephone', { ns: 'c-rebar-rutabaga', defaultValue: 'Telephone' }), '+46 31 18 14 63'],
  ];
  const tones = ['candy', 'gold', 'mint', 'cream', 'gold', 'candy'] as const;
  return (
    <aside className="rs-sec rs-margin">
      <Back n={['crazyquilt', 'vegsheet', 'circusgame', 'starstorm', 'marbled']} seed={41} box={{ wide: [1270, 1910], narrow: [380, 1910] }} sizes="(max-width: 760px) 450px, 900px" />
      {MARGIN.map((s, i) => (
        <Pic key={s.n} spot={s} seed={140 + i} caps={caps} />
      ))}
      <div className="rs-margin-in">
        <dl className="rs-tags">
          {facts.map(([label, value], i) => (
            <div key={label} className="rs-tag" style={{ '--tilt': `${((i * 29) % 9) - 4}deg` } as CSSProperties}>
              <span aria-hidden="true" className={`rs-paper rs-paper-${tones[i]} rs-tag-shape`} />
              <dt>{label}</dt>
              <dd>
                <bdi>{value}</bdi>
              </dd>
            </div>
          ))}
        </dl>
        <p className="rs-balloon">
          <span aria-hidden="true" className="rs-paper rs-paper-candy" style={{ clipPath: polygonCss({ seed: 71, roughness: 0.28, spikes: 0.1, points: 48 }) }} />
          <span className="rs-balloon-text">
            {t('book.large', { ns: 'c-rebar-rutabaga', defaultValue: 'For more than six, or to take the whole room, write to us:' })}{' '}
            <a href="mailto:bord@rebarochrutabaga.se" className="rs-mail">
              bord@rebarochrutabaga.se
            </a>
          </span>
        </p>
        <div className="rs-flow">
          <Paper seed={81} tone="cream" tear={8} box={[520, 260]} />
          <figure className="rs-float">
            <img src={`${DIR}/cabbagepot-320.webp`} width={640} height={476} alt="" loading="lazy" decoding="async" />
            <figcaption className="rs-cap rs-cap-inline">
              <span className="rs-cap-text">{caps.cabbagepot}</span>
            </figcaption>
          </figure>
          <p>
            {t('book.signedIn', { ns: 'c-rebar-rutabaga',
              defaultValue:
                'You do not need an account to book. If you are signed in to RMH Studios, the table also appears in your notifications with a calendar file, and you can release it here.',
            })}
          </p>
        </div>
      </div>
    </aside>
  );
}

function Rules({ caps, t }: { caps: Record<CaptionedPic, string>; t: TFunction }) {
  const title = t('book.rulesTitle', { ns: 'c-rebar-rutabaga', defaultValue: 'Five rules, briefly.' });
  const scrib = useMemo(() => scribblePath({ seed: 4, x: 30, y: 10, w: 940, h: 120, loops: 11 }), []);
  const arrows = useMemo(() => POLICY_IDS.map((_, i) => arrowPath({ seed: 40 + i, x1: 6, y1: 8 + (i % 2) * 20, x2: 92, y2: 36 - (i % 2) * 18, w: 5, head: 3 })), []);
  const tones = ['cream', 'candy', 'gold', 'mint', 'cream'] as const;
  return (
    <section className="rs-sec rs-rules" aria-labelledby="rp-rules">
      <Back n={['marbled', 'bonneaventure', 'ledger', 'crazyquilt', 'circusgame']} seed={67} box={{ wide: [1270, 1690], narrow: [380, 1690] }} sizes="(max-width: 760px) 450px, 900px" />
      {RULES.map((s, i) => (
        <Pic key={s.n} spot={s} seed={180 + i} caps={caps} />
      ))}
      <h2 id="rp-rules" className="rs-rules-title">
        <span className="rs-sr">{title}</span>
        <svg viewBox="0 0 1000 150" aria-hidden="true" className="rs-path-title">
          <path className="rs-scrib" d={scrib} />
          <path id="rs-rules-line" d="M20 112L120 96L230 104L340 80L450 92L560 70L670 86L780 64L890 80L990 60" fill="none" />
          <text>
            <textPath href="#rs-rules-line" startOffset="2%">
              {title}
            </textPath>
          </text>
        </svg>
      </h2>
      <div className="rs-cards">
        {POLICY_IDS.map((id, i) => {
          const p = policyText(id, t);
          return (
            <article key={id} className="rs-card" data-side={i % 2 ? 'b' : 'a'} style={{ '--tilt': `${[-2.5, 1.8, -1.2, 2.4, -1.8][i]}deg` } as CSSProperties}>
              <div className="rs-card-face">
                <Paper seed={220 + i} tone={tones[i]!} tear={8} box={[560, 190]} />
                <span className="rs-card-n">{i + 1}</span>
                <h3>{p.title}</h3>
                <p>{p.body}</p>
              </div>
              <div className="rs-why">
                <svg className="rs-arrow" viewBox="0 0 100 44" aria-hidden="true">
                  <path d={arrows[i]} />
                </svg>
                <p className="rs-why-note">
                  <span aria-hidden="true" className="rs-paper rs-paper-candy" style={{ clipPath: polygonCss({ seed: 240 + i, roughness: 0.3, spikes: 0.12, points: 48 }) }} />
                  <span className="rs-why-kick">{t('reservations.max.why', { ns: 'c-rebar-rutabaga', defaultValue: 'Why' })}</span>
                  <span className="rs-why-text">{ruleNote(id, t)}</span>
                </p>
              </div>
            </article>
          );
        }).flatMap((card, i) => (i < POLICY_IDS.length - 1 ? [card, <WeekPics key={`p${i}`} i={i + 3} />] : [card]))}
      </div>
    </section>
  );
}

/** Cut-outs laid between the week slips and the rule cards (files used elsewhere on the page, so they cost nothing more). */
const WEEK_PICS: readonly (readonly [PicName, PicName, PicName])[] = [
  ['cabbagepot', 'greenbeetle', 'kinghelmet'],
  ['harlequinduck', 'stagbeetle', 'fortune1608'],
  ['octopus', 'warbler', 'siyahmashq'],
  ['nautilus', 'tarotbeaker', 'insects'],
  ['zodiacdragon', 'aceofspades', 'hoodedwarbler'],
  ['bagpiper', 'harlequin', 'penmanship'],
];

function WeekPics({ i }: { i: number }) {
  const set = WEEK_PICS[(i + WEEK_PICS.length) % WEEK_PICS.length]!;
  return (
    <span className="rs-weekpics" aria-hidden="true">
      {set.map((n, k) => {
        const p = PICS[n];
        return (
          <span key={n} className={`rs-wp rs-wp-${k} rs-pic-move rs-m-${k === 1 ? 'tumble' : k === 2 ? 'sway' : 'bob'}`}>
            <img src={`${DIR}/${n}-${p.w[0]}.webp`} width={p.w[1]} height={p.h} alt="" loading="lazy" decoding="async" />
          </span>
        );
      })}
    </span>
  );
}

function Almanac({ caps, t, month }: { caps: Record<CaptionedPic, string>; t: TFunction; month: string }) {
  const { i18n } = useTranslation('c-rebar-rutabaga');
  const lang = i18n.language || 'en';
  const weeks = useMemo(() => weeksOf(serviceDatesIn(month)), [month]);
  const monthName = (ym: string) => new Date(`${ym}-01T12:00:00Z`).toLocaleDateString(lang, { month: 'long', timeZone: 'UTC' });
  const nextYm = weeks.length ? (() => {
    const [y, m] = month.split('-').map(Number) as [number, number];
    return m === 12 ? `${y + 1}-01` : `${y}-${String(m + 1).padStart(2, '0')}`;
  })() : month;
  const ribbons = useMemo(() => weeks.map((_, i) => ribbonPath({ seed: 70 + i, x1: 20, y1: 4, x2: 20, y2: 396, w: 20, amp: 9 })), [weeks]);
  const word = (id: ProduceId, i: number): ReactNode => (
    <li key={id} className={`rs-crop rs-crop-${i % 5}`} style={{ '--tilt': `${((i * 31) % 9) - 4}deg` } as CSSProperties}>
      <span className="rs-crop-en">{produceGloss(id, t)}</span>
      <span className="rs-crop-sv" lang="sv">
        {PRODUCE_SV[id]}
      </span>
    </li>
  );
  return (
    <section className="rs-sec rs-alm" aria-labelledby="rs-alm-title">
      <Back n={['starstorm', 'vegsheet', 'crazyquilt', 'circusgame', 'trifid']} seed={83} box={{ wide: [1270, 1730], narrow: [380, 1920] }} sizes="(max-width: 760px) 450px, 900px" />
      {ALM.map((s, i) => (
        <Pic key={s.n} spot={s} seed={260 + i} caps={caps} />
      ))}
      <div className="rs-alm-in">
        <p className="rs-alm-kick">
          <span aria-hidden="true" className="rs-splat" style={{ clipPath: splatCss({ seed: 17, fingers: 6 }) }} />
          <span className="rs-stamp-text">{t('reservations.max.almKick', { ns: 'c-rebar-rutabaga', defaultValue: 'The almanac' })}</span>
        </p>
        <h2 id="rs-alm-title" className="rs-fill-title">
          {t('reservations.max.almTitle', { ns: 'c-rebar-rutabaga', defaultValue: 'Moons, names, turnips.' })}
        </h2>
        <div className="rs-frags">
          <p className="rs-frag rs-frag-a">
            <Paper seed={301} tone="gold" />
            <span>{t('reservations.max.almLede1', { ns: 'c-rebar-rutabaga', defaultValue: 'Every night of the open month has a moon and a name day.' })}</span>
          </p>
          <p className="rs-frag rs-frag-b">
            <Paper seed={302} tone="mint" />
            <span>{t('reservations.max.almLede2', { ns: 'c-rebar-rutabaga', defaultValue: 'In Sweden a name has its own day in the almanac, and the people who carry it are congratulated.' })}</span>
          </p>
          <p className="rs-frag rs-frag-c">
            <Paper seed={303} tone="candy" />
            <span>{t('reservations.max.almLede3', { ns: 'c-rebar-rutabaga', defaultValue: 'The vegetables are what the Swedish calendar has in season that week. The kitchen picks one.' })}</span>
          </p>
        </div>

        <div className="rs-weeks">
          {weeks.map((w, wi) => {
            const last = wi === weeks.length - 1;
            const wp = weekProduce(w, last);
            const start = (w.week * 3) % wp.inSeason.length;
            const shown = Array.from({ length: Math.min(6, wp.inSeason.length) }, (_, k) => wp.inSeason[(start + k) % wp.inSeason.length]!).filter((id) => id !== wp.pick);
            return (
              <Fragment key={`${w.year}-${w.week}`}>
              <article className="rs-week" style={{ '--tilt': `${[-1.4, 1.1, -0.8, 1.5, -1.2, 0.9][wi % 6]}deg` } as CSSProperties}>
                <Paper seed={320 + wi} tone={(['cream', 'mint', 'gold', 'candy'] as const)[wi % 4]!} tear={10} box={[460, 760]} />
                <h3 className="rs-week-no">
                  <svg viewBox="0 0 40 400" preserveAspectRatio="none" aria-hidden="true" className="rs-week-ribbon">
                    <path d={ribbons[wi]} />
                  </svg>
                  <span className="rs-week-text">{t('reservations.max.week', { ns: 'c-rebar-rutabaga', defaultValue: 'Week {{n}}', n: w.week })}</span>
                </h3>
                <ul className="rs-wnights">
                  {w.nights.map((iso, k) => {
                    const m = nightMoon(iso);
                    const nd = nameDay(iso);
                    const d = new Date(`${iso}T12:00:00Z`);
                    return (
                      <li key={iso}>
                        <span className="rs-wn-day">{d.toLocaleDateString(lang, { day: 'numeric', timeZone: 'UTC' })}</span>
                        <span className="rs-wn-wd">{d.toLocaleDateString(lang, { weekday: 'short', timeZone: 'UTC' })}</span>
                        <Moon iso={iso} seed={600 + wi * 7 + k} />
                        <span className="rs-wn-phase">{moonName(m.phase, t)}</span>
                        <span className="rs-wn-names" lang="sv">
                          {nd.names.length ? nd.names.join(' · ') : nd.feast}
                        </span>
                      </li>
                    );
                  })}
                </ul>
                <div className="rs-basket">
                  <p className="rs-pick">
                    <span aria-hidden="true" className="rs-pick-shape" style={{ clipPath: splatCss({ seed: 90 + wi, fingers: 6 }) }} />
                    <span className="rs-pick-kick">{t('reservations.max.pick', { ns: 'c-rebar-rutabaga', defaultValue: 'Kitchen’s pick' })}</span>
                    <span className="rs-pick-name">{produceGloss(wp.pick, t)}</span>
                    <span className="rs-pick-sv" lang="sv">
                      {PRODUCE_SV[wp.pick]}
                    </span>
                  </p>
                  <p className="rs-season-kick">{t('reservations.max.inSeason', { ns: 'c-rebar-rutabaga', defaultValue: 'In season' })}</p>
                  <ul className="rs-crops">{shown.slice(0, 5).map(word)}</ul>
                  {last && (wp.arriving.length || wp.leaving.length) ? (
                    <div className="rs-turn">
                      {wp.arriving.length ? (
                        <p>
                          <span className="rs-turn-kick">{t('reservations.max.arriving', { ns: 'c-rebar-rutabaga', defaultValue: 'Arriving in {{month}}', month: monthName(nextYm) })}</span>{' '}
                          {wp.arriving.map((id) => produceGloss(id, t)).join(', ')}
                        </p>
                      ) : null}
                      {wp.leaving.length ? (
                        <p>
                          <span className="rs-turn-kick">{t('reservations.max.leaving', { ns: 'c-rebar-rutabaga', defaultValue: 'Leaving with {{month}}', month: monthName(w.month) })}</span>{' '}
                          {wp.leaving.map((id) => produceGloss(id, t)).join(', ')}
                        </p>
                      ) : null}
                    </div>
                  ) : null}
                </div>
              </article>
              {wi < weeks.length - 1 || weeks.length % 2 === 1 ? <WeekPics i={wi} /> : null}
              </Fragment>
            );
          })}
        </div>
        <p className="rs-alm-src">
          <Paper seed={340} tone="cream" tear={6} box={[600, 64]} />
          <span>
            {t('reservations.max.almSources', { ns: 'c-rebar-rutabaga',
              defaultValue: 'Name days from the Swedish Academy’s almanac. Produce from Arla’s calendar of the season. Moons reckoned for the first seating.',
            })}
          </span>
        </p>
      </div>
    </section>
  );
}

export function ReservationsPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const caps = reservationsCaptions(t);
  // The render time, read in Göteborg: it names today and the open month. Server and client agree except across a
  // midnight, and the lines that show it say so to React.
  const now = useMemo(() => new Date(), []);
  const todayIso = stockholmIso(now);
  const month = bookableMonth(now);

  return (
    <div className="rp-page rp-p-res">
      <Head caps={caps} t={t} todayIso={todayIso} />
      <Bolt seed={3} tone="gold" />

      <section className="rs-sec rs-bookwrap" aria-labelledby="rp-book">
        <Back n={['ledger', 'tarocchi', 'marbled', 'vegsheet']} seed={19} box={{ wide: [1270, 789], narrow: [380, 1591] }} sizes="(max-width: 760px) 450px, 900px" />
        <h2 id="rp-book" className="rs-sr">
          {t('book.cta', { defaultValue: 'Request a table' })}
        </h2>
        <div className="rs-book-grid">
          <div className="rs-side rs-side-a">
            {BOOK_LEFT.map((s, i) => (
              <Pic key={s.n} spot={s} seed={100 + i} caps={caps} />
            ))}
          </div>
          <div className="rs-calmfield">
            <Paper seed={111} tone="cream" tear={9} box={[760, 1400]} />
            {BOOK_FRONT.map((s, i) => (
              <Pic key={s.n} spot={s} seed={120 + i} caps={caps} />
            ))}
            <BookingLedger />
          </div>
          <div className="rs-side rs-side-b">
            {BOOK_RIGHT.map((s, i) => (
              <Pic key={s.n} spot={s} seed={130 + i} caps={caps} />
            ))}
          </div>
        </div>
      </section>

      <Bolt seed={8} tone="cyan" />
      <Margin caps={caps} t={t} />
      <Bolt seed={13} tone="scarlet" />
      <Rules caps={caps} t={t} />
      <Bolt seed={21} tone="lime" />
      <Almanac caps={caps} t={t} month={month} />
    </div>
  );
}
