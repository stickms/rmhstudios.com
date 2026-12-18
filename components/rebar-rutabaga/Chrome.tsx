/**
 * Rebar & Rutabaga: the chrome, on every page (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Chrome"). A hand-torn acid strip of a nav that wobbles at rest, each control on its own lumpy patch; a menu overlay
 * that is an exploding scrapbook spread, one torn scrap per page with its glyph, a cut-out picture and a teaser; a
 * footer that is the old mill certificate stamped over with a pile of extras (tonight, the closures, the grams of the
 * nine spheres, a Swedish weather proverb, the credits of the page's pictures); and a torn-paper splash that floods the
 * screen in the destination page's colours between pages.
 *
 * Every outline is drawn from `lib/rebar-rutabaga/organic.ts` (straight steps only, many of them). Everything renders
 * whole in server HTML; scripts only add motion.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, RefObject } from 'react';
import { createPortal } from 'react-dom';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PAGE_GROUNDS, collageKeyFor, wipeInksFor } from '@/lib/rebar-rutabaga/pages';
import type { PageGlyph, PageKey } from '@/lib/rebar-rutabaga/pages';
import { arrowPath, blobPath, rng, tornRectPath, wobbleLine } from '@/lib/rebar-rutabaga/organic';
import { clockText, statusAt } from '@/lib/rebar-rutabaga/hours';
import type { Ymd } from '@/lib/rebar-rutabaga/hours';
import { menuSphereGrams, sphereGramRange } from '@/lib/rebar-rutabaga/chrome-facts';
import { MAX_DIAMETER_MM, MIN_DIAMETER_MM } from '@/lib/rebar-rutabaga/menu';
import { motionStill } from '@/lib/appearance/prefs';
import { useLiveLoop, useMotionTier } from './motion/useLiveLoop';
import { useBoilWorker } from './motion/useBoil';
import { BoilPatch } from './motion/BoilPatch';
import { STRIP_MARGIN, STRIP_W, stripBack, stripFront } from './motion/strip-geometry';
import { useStripWorker } from './motion/useStripWorker';
import { CHROME_PICS } from './chrome-pics';
import type { ChromePic } from './chrome-pics';
import { collage } from './collage';

const PIC = '/rebar-rutabaga/collage/chrome';

/* ── the mark ──────────────────────────────────────────────────────────── */

const MARK_BAR = wobbleLine({ seed: 3, x1: 0, y1: 11.25, x2: 48, y2: 11.25, amp: 1.8, step: 2 });
const MARK_RIBS = Array.from({ length: 8 }, (_, i) =>
  wobbleLine({ seed: 11 + i, x1: 1 + i * 6, y1: 13.5, x2: 4 + i * 6, y2: 9.5, amp: 0.6 }),
).join('');
const MARK_PEARL = blobPath({ seed: 9, cx: 0, cy: 6, r: 4.5, roughness: 0.28, spikes: 0.08, points: 96 });

/** The mark: a wandering bar with uneven ribs, and a lumpy pearl resting on it. */
export function Mark({ className = '', pearlX = 30 }: { className?: string; pearlX?: number }) {
  return (
    <svg
      className={`rrx-mark ${className}`.trim()}
      viewBox="0 0 48 14"
      width="48"
      height="14"
      aria-hidden="true"
      focusable="false"
    >
      <path d={MARK_BAR} fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" />
      <path d={MARK_RIBS} fill="none" stroke="currentColor" strokeWidth="1" opacity=".7" />
      <g transform={`translate(${pearlX} 0)`}>
        <path className="rrx-pearl" d={MARK_PEARL} fill="var(--rr-candle)" />
      </g>
    </svg>
  );
}

/** The wordmark: the name with the ampersand in blackletter. */
export function Wordmark({ className = '' }: { className?: string }) {
  return (
    <span className={`rrx-wordmark ${className}`.trim()}>
      Rebar <span className="rrx-amp">&amp;</span> Rutabaga
    </span>
  );
}

/* ── the glyphs, redrawn by a shaking hand ────────────────────────────── */

type Pt = readonly [number, number];
interface GlyphDraw {
  lines: Pt[][];
  blobs?: { cx: number; cy: number; r: number; aspect?: number }[];
}

/** The figure of each page on a 28 unit square: strokes run point to point, every one of them wobbling. */
const GLYPH_DRAW: Record<PageGlyph, GlyphDraw> = {
  candle: {
    lines: [
      [
        [8, 24],
        [20, 24],
      ],
      [
        [14, 24],
        [14, 13],
      ],
    ],
    blobs: [{ cx: 14, cy: 8, r: 3.6, aspect: 0.7 }],
  },
  disc: {
    lines: [],
    blobs: [
      { cx: 14, cy: 14, r: 9 },
      { cx: 14, cy: 14, r: 3 },
    ],
  },
  docket: {
    lines: [
      [
        [5, 6],
        [23, 6],
      ],
      [
        [8, 6],
        [8, 23],
        [11, 21],
        [14, 23],
        [17, 21],
        [20, 23],
        [20, 6],
      ],
      [
        [11, 11],
        [17, 11],
      ],
      [
        [11, 15],
        [17, 15],
      ],
    ],
  },
  bottle: {
    lines: [
      [
        [12, 3],
        [16, 3],
        [16, 9],
        [19, 11],
        [20, 16],
        [20, 24],
        [8, 24],
        [8, 16],
        [9, 11],
        [12, 9],
        [12, 3],
      ],
    ],
  },
  hook: {
    lines: [
      [
        [14, 3],
        [14, 12],
      ],
      [
        [14, 12],
        [11, 13],
        [10, 16],
        [12, 19],
        [15, 20],
        [18, 18],
        [18, 15],
      ],
      [
        [5, 3],
        [23, 3],
      ],
    ],
  },
  plan: {
    lines: [
      [
        [5, 23],
        [5, 5],
        [23, 5],
      ],
      [
        [5, 14],
        [13, 14],
        [13, 23],
      ],
      [
        [13, 14],
        [13, 9],
        [19, 9],
      ],
    ],
  },
  setting: {
    lines: [
      [
        [4, 5],
        [4, 23],
      ],
      [
        [24, 5],
        [24, 23],
      ],
    ],
    blobs: [{ cx: 14, cy: 14, r: 6 }],
  },
  tally: {
    lines: [
      [
        [6, 5],
        [6, 23],
      ],
      [
        [11, 5],
        [11, 23],
      ],
      [
        [16, 5],
        [16, 23],
      ],
      [
        [21, 5],
        [21, 23],
      ],
      [
        [4, 21],
        [23, 7],
      ],
    ],
  },
  arrow: {
    lines: [
      [
        [4, 14],
        [23, 14],
      ],
      [
        [16, 7],
        [23, 14],
        [16, 21],
      ],
    ],
  },
};

const GLYPH_PATHS: Record<PageGlyph, string> = Object.fromEntries(
  (Object.keys(GLYPH_DRAW) as PageGlyph[]).map((name, gi) => {
    const g = GLYPH_DRAW[name];
    let seed = 1000 + gi * 50;
    const strokes = g.lines.flatMap((pts) =>
      pts
        .slice(1)
        .map((p, i) =>
          wobbleLine({ seed: seed++, x1: pts[i]![0], y1: pts[i]![1], x2: p[0], y2: p[1], amp: 0.55, step: 1.1 }),
        ),
    );
    const blobs = (g.blobs ?? []).map((b) =>
      blobPath({
        seed: seed++,
        cx: b.cx,
        cy: b.cy,
        r: b.r,
        roughness: 0.14,
        spikes: 0.04,
        aspect: b.aspect ?? 1,
        points: 96,
      }),
    );
    return [name, [...strokes, ...blobs].join('')];
  }),
) as Record<PageGlyph, string>;

function Glyph({ name }: { name: PageGlyph }) {
  return (
    <span className="rrx-glyph" aria-hidden="true">
      <svg
        viewBox="0 0 28 28"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinejoin="round"
        strokeLinecap="round"
      >
        <path d={GLYPH_PATHS[name]} />
      </svg>
    </span>
  );
}

function isCurrent(pathname: string, to: string): 'page' | undefined {
  if (to === '/rebar-rutabaga') return pathname === to || pathname === `${to}/` ? 'page' : undefined;
  return pathname === to || pathname.startsWith(`${to}/`) ? 'page' : undefined;
}

/** A decorative cut-out of the chrome's own: its file already has an organic outline or a cut-out alpha. */
function Cutout({
  name,
  className,
  sizes = '160px',
  eager = false,
}: {
  name: ChromePic;
  className: string;
  sizes?: string;
  eager?: boolean;
}) {
  const [w, h, big] = CHROME_PICS[name];
  return (
    <span className={`rrx-cut ${className}`} aria-hidden="true">
      <img
        src={`${PIC}/${name}-${w}.webp`}
        srcSet={`${PIC}/${name}-${w}.webp ${w}w, ${PIC}/${name}-${big}.webp ${big}w`}
        sizes={sizes}
        width={w}
        height={h}
        alt=""
        loading={eager ? undefined : 'lazy'}
        decoding="async"
        // The site's media-reveal script marks each image data-loaded before hydration (lib/media-reveal.ts).
        suppressHydrationWarning
      />
    </span>
  );
}

/** The footer's back pictures, and their collage at the usual footer size: 1270 by 1425 wide, 380 by 3569 on a phone. */
const FOOT_BGS = ['bg-herring-net', 'bg-rainy-paris', 'bg-harbor', 'bg-spring-rain'] as const satisfies readonly ChromePic[];
const FOOT_PIECES = collage(1811, FOOT_BGS.length, { w: 1270, h: 1425, screen: 800 }, { w: 380, h: 3569, screen: 844 });

/** One back picture of the footer. Every one asks the same `sizes`, so each file loads once however many pieces show it. */
function FootPic({ name, className = '', style }: { name: ChromePic; className?: string; style?: CSSProperties }) {
  const [w, h, big] = CHROME_PICS[name];
  return (
    <span className={`rrx-fbg ${className}`} style={style}>
      <img
        src={`${PIC}/${name}-${w}.webp`}
        srcSet={`${PIC}/${name}-${w}.webp ${w}w, ${PIC}/${name}-${big}.webp ${big}w`}
        sizes="(max-width: 640px) 220vw, 70vw"
        width={w}
        height={h}
        alt=""
        loading="lazy"
        decoding="async"
        suppressHydrationWarning
      />
    </span>
  );
}

/** Every page of the house, in the order a guest meets it, each with its name, its line and a teaser. */
function usePages() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const names: Record<PageKey, [string, string, string]> = {
    index: [
      t('site.menu.index', { defaultValue: 'Front of the house' }),
      t('site.menu.indexLine', { defaultValue: 'Nine spheres in a foundry at nine per cent light.' }),
      t('chrome.max.teaseIndex', { defaultValue: 'The whole house on one long page, from the hall to the book.' }),
    ],
    menu: [
      t('site.nav.menu', { defaultValue: 'The menu' }),
      t('site.menu.menuLine', { defaultValue: 'Nine courses laid on a millimetre plate.' }),
      t('chrome.max.teaseMenu', { defaultValue: 'Every sphere drawn at true size, with its price and its pairing.' }),
    ],
    kitchen: [
      t('site.nav.kitchen', { defaultValue: 'The kitchen' }),
      t('site.menu.kitchenLine', { defaultValue: 'Nine cooks, six ways to set a liquid, eleven producers.' }),
      t('chrome.max.teaseKitchen', { defaultValue: 'The brigade, the baths and the producers, station by station.' }),
    ],
    cellar: [
      t('site.nav.cellar', { defaultValue: 'The cellar' }),
      t('site.menu.cellarLine', { defaultValue: 'Eight pours, 1,400 bottles at eleven degrees.' }),
      t('chrome.max.teaseCellar', { defaultValue: 'The pairings, the juice flight and the bottles under the hall.' }),
    ],
    house: [
      t('site.nav.house', { defaultValue: 'The house' }),
      t('site.menu.houseLine', { defaultValue: 'Poured in 1963, closed in 1998, lit again in 2021.' }),
      t('chrome.max.teaseHouse', { defaultValue: 'The building year by year, from the first pour to tonight.' }),
    ],
    rooms: [
      t('site.nav.rooms', { defaultValue: 'The rooms' }),
      t('site.menu.roomsLine', { defaultValue: 'The weighbridge, the hall, the bath, the pattern shop.' }),
      t('chrome.max.teaseRooms', { defaultValue: 'A floor plan, and what every room is made of.' }),
    ],
    'private-dining': [
      t('site.nav.private', { defaultValue: 'Private dining' }),
      t('site.menu.privateLine', { defaultValue: 'The pattern shop for six to ten, the hall on Tuesdays.' }),
      t('chrome.max.teasePrivate', { defaultValue: 'One table, one party, and the whole hall if you ask.' }),
    ],
    reservations: [
      t('site.footer.reservations', { defaultValue: 'Reservations' }),
      t('site.menu.bookLine', { defaultValue: 'Two seatings a night, Wednesday to Saturday.' }),
      t('chrome.max.teaseBook', { defaultValue: 'Choose a night and a seating, and read the house rules first.' }),
    ],
    visit: [
      t('site.nav.visit', { defaultValue: 'Visit' }),
      t('site.menu.visitLine', { defaultValue: 'Verkstadsgatan 4. Doors at quarter past five.' }),
      t('chrome.max.teaseVisit', { defaultValue: 'The way to the door, and whether it is open now.' }),
    ],
  };
  return PAGE_GROUNDS.map((p) => ({ ...p, name: names[p.key][0], line: names[p.key][1], teaser: names[p.key][2] }));
}

/** The page list, for the status page's "every room in the house". */
export { usePages as useRebarPages };

/* ── the splash wipe ───────────────────────────────────────────────────── */

interface Wipe {
  id: number;
  x: number;
  y: number;
  /** How far the splash must grow to cover the farthest corner. */
  s: number;
  inks: readonly [string, string, string];
  phase: 'in' | 'out';
}

/** The three splats of the wipe: a spiky splash, a torn sheet and a lumpy flood, each its own seed. */
const SPLATS = [
  blobPath({ seed: 811, cx: 50, cy: 50, r: 40, roughness: 0.3, spikes: 0.16, points: 140 }),
  tornRectPath({ seed: 812, w: 80, h: 80, tear: 7, perSide: 40 }),
  blobPath({ seed: 813, cx: 50, cy: 50, r: 42, roughness: 0.2, spikes: 0.05, points: 120 }),
];
/** The smallest reach of the splats, as a share of their 100 unit box: what must cover the farthest corner. */
const SPLAT_REACH = 0.24;
const SPLAT_PX = 240;

/**
 * On an internal navigation three torn and splashed sheets in the destination page's colours burst from the pointer
 * (or the focused link) and cover the viewport in 420 ms, then peel away over the new page in 320 ms: the timing of
 * the pearl wipe it replaces. Only transforms animate. It never delays the navigation, it removes itself when its
 * animation ends and again on a timer so it cannot stick, and under Still it is not drawn at all: the page cuts.
 */
export function SplashWipe() {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [wipe, setWipe] = useState<Wipe | null>(null);
  const covered = useRef(false);
  const pending = useRef(false);
  const timer = useRef<number>(0);
  const last = useRef(pathname);

  useEffect(() => {
    const onClick = (e: MouseEvent) => {
      if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      if (motionStill()) return;
      const a = (e.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
      if (!a || (a.target && a.target !== '_self') || a.hasAttribute('download')) return;
      const url = new URL(a.href, window.location.href);
      if (url.origin !== window.location.origin || !url.pathname.startsWith('/rebar-rutabaga')) return;
      // A file (a picture's credits) is not a page.
      if (/\.[a-z0-9]+$/i.test(url.pathname)) return;
      if (url.pathname.replace(/\/+$/, '') === window.location.pathname.replace(/\/+$/, '')) return;
      const box = a.getBoundingClientRect();
      const keyboard = e.detail === 0;
      const x = keyboard ? box.left + box.width / 2 : e.clientX;
      const y = keyboard ? box.top + box.height / 2 : e.clientY;
      const far = Math.max(
        Math.hypot(x, y),
        Math.hypot(innerWidth - x, y),
        Math.hypot(x, innerHeight - y),
        Math.hypot(innerWidth - x, innerHeight - y),
      );
      covered.current = false;
      pending.current = false;
      setWipe({
        id: Date.now(),
        x,
        y,
        s: (far / (SPLAT_PX * SPLAT_REACH)) * 1.08,
        inks: wipeInksFor(url.pathname),
        phase: 'in',
      });
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setWipe(null), 1400);
    };
    document.addEventListener('click', onClick, true);
    return () => {
      document.removeEventListener('click', onClick, true);
      window.clearTimeout(timer.current);
    };
  }, []);

  // The new page is in: reveal it as soon as the splash has covered the old one.
  useEffect(() => {
    if (pathname === last.current) return;
    last.current = pathname;
    setWipe((w) => {
      if (!w) return w;
      if (covered.current) return { ...w, phase: 'out' };
      pending.current = true;
      return w;
    });
  }, [pathname]);

  if (!wipe) return null;
  return createPortal(
    <div
      key={`${wipe.id}`}
      className="rrx-wipe"
      data-phase={wipe.phase}
      aria-hidden="true"
      style={
        {
          ['--x' as string]: `${wipe.x}px`,
          ['--y' as string]: `${wipe.y}px`,
          ['--s' as string]: wipe.s,
        } as CSSProperties
      }
      onAnimationEnd={(e) => {
        if (e.target !== e.currentTarget) return;
        if (wipe.phase === 'out') {
          setWipe(null);
          return;
        }
        covered.current = true;
        if (pending.current) setWipe((w) => (w ? { ...w, phase: 'out' } : w));
      }}
    >
      {SPLATS.map((d, i) => (
        <svg
          key={i}
          className="rrx-splat"
          data-i={i}
          viewBox={i === 1 ? '-10 -10 100 100' : '0 0 100 100'}
          style={{ ['--ink' as string]: wipe.inks[i] } as CSSProperties}
        >
          <path d={d} fill="var(--ink)" />
        </svg>
      ))}
    </div>,
    document.body,
  );
}

/** The old name, kept for anything that still imports it. */
export const PearlWipe = SplashWipe;

/* ── nav and the scrapbook menu ────────────────────────────────────────── */


/** The scrap colours of the menu spread, in page order; the cobalt scrap takes white ink. */
const SCRAP_FIELD = ['acid', 'hot', 'cyan', 'lilac', 'tang', 'lemon', 'candy', 'cobalt', 'acid'] as const;

function MenuOverlay({
  open,
  onClose,
  toggleRef,
}: {
  open: boolean;
  onClose: () => void;
  toggleRef: RefObject<HTMLButtonElement | null>;
}) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const pages = usePages();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const menu = useRef<HTMLDivElement>(null);

  // Focus moves in, the page behind goes inert, Escape and Tab stay inside, and focus returns to the toggle on close.
  useEffect(() => {
    if (!open) return;
    const behind = Array.from(document.querySelectorAll<HTMLElement>('.rr-root main, .rr-root footer'));
    behind.forEach((el) => el.setAttribute('inert', ''));
    menu.current?.querySelector<HTMLElement>('a')?.focus();
    const toggle = toggleRef.current;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
      if (e.key !== 'Tab' || !menu.current) return;
      const stops = [toggle, ...Array.from(menu.current.querySelectorAll<HTMLElement>('a'))].filter(
        Boolean,
      ) as HTMLElement[];
      const first = stops[0]!;
      const lastStop = stops[stops.length - 1]!;
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        lastStop.focus();
      } else if (!e.shiftKey && document.activeElement === lastStop) {
        e.preventDefault();
        first.focus();
      }
    };
    document.addEventListener('keydown', onKey);
    const prev = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      behind.forEach((el) => el.removeAttribute('inert'));
      document.removeEventListener('keydown', onKey);
      document.body.style.overflow = prev;
      toggle?.focus();
    };
  }, [open, onClose, toggleRef]);

  return (
    <div id="rrx-menu" ref={menu} className="rrx-menu" hidden={!open}>
      <div className="rrx-menu-debris" aria-hidden="true">
        <span className="rrx-slab rrx-slab-1" />
        <span className="rrx-slab rrx-slab-2" />
        <span className="rrx-slab rrx-slab-3" />
        <Cutout name="crab-nebula" className="rrx-deb rrx-deb-nebula" sizes="40vw" />
        <Cutout name="cloud" className="rrx-deb rrx-deb-cloud" sizes="30vw" />
        <Cutout name="stag-beetle" className="rrx-deb rrx-deb-beetle" />
        <Cutout name="pearl-tray" className="rrx-deb rrx-deb-tray" />
      </div>
      <nav className="rrx-menu-inner" aria-label={t('site.nav.menuLabel', { defaultValue: 'Site menu' })}>
        <p className="rrx-menu-shout" aria-hidden="true">
          {t('chrome.max.menuShout', { defaultValue: 'Nine rooms, one pearl' })}
        </p>
        <ol className="rrx-menu-list">
          {pages.map((p, i) => (
            <li
              key={p.key}
              className="rrx-scrap"
              data-field={SCRAP_FIELD[i]}
              style={{ ['--i' as string]: i } as CSSProperties}
            >
              <Link
                to={p.path as '/rebar-rutabaga'}
                className="rrx-menu-link"
                aria-current={isCurrent(pathname, p.path)}
                onClick={onClose}
              >
                <span className="rrx-scrap-paper" aria-hidden="true" />
                <Cutout name={p.pic as ChromePic} className="rrx-scrap-pic" sizes="(max-width: 640px) 34vw, 180px" />
                <Glyph name={p.glyph} />
                <span className="rrx-menu-name">{p.name}</span>
                <span className="rrx-menu-line">{p.line}</span>
                <span className="rrx-menu-teaser">{p.teaser}</span>
              </Link>
            </li>
          ))}
        </ol>
      </nav>
    </div>
  );
}

export function Nav() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const closeMenu = useCallback(() => setOpen(false), []);
  const strip = useRef<SVGSVGElement>(null);
  const front = useRef<SVGPathElement>(null);
  const back = useRef<SVGPathElement>(null);
  const tier = useMotionTier();
  const noRef = useRef<SVGSVGElement>(null);
  const lastDraw = useRef(0);
  const liveBox = useRef<HTMLDivElement>(null);
  const liveFrame = useRef<HTMLDivElement>(null);
  const backCanvas = useRef<HTMLCanvasElement>(null);
  const frontCanvas = useRef<HTMLCanvasElement>(null);
  // the three control patches morph in a boil worker on the full tier (motion/BoilPatch.tsx)
  const patches = useBoilWorker(tier);

  useEffect(() => setOpen(false), [pathname]);

  // The strip boils: its torn edges re-tear slowly, about 24 times a second, only on the full tier. Where the browser
  // can, a worker draws it into two canvases (motion/useStripWorker.ts), so the boil costs the main thread nothing;
  // elsewhere the page's own loop redraws the SVG.
  const worker = useStripWorker(tier, {
    box: liveBox,
    frame: liveFrame,
    back: backCanvas,
    front: frontCanvas,
    backPath: back,
    frontPath: front,
  });
  useLiveLoop(
    tier === 'full' && !worker.use ? strip : noRef,
    (s) => {
      if (s - lastDraw.current < 0.75 / 24) return;
      lastDraw.current = s;
      front.current?.setAttribute('d', stripFront(s * 0.22));
      back.current?.setAttribute('d', stripBack(s * 0.17 + 3));
    },
    {
      onStill: () => {
        front.current?.setAttribute('d', stripFront(0));
        back.current?.setAttribute('d', stripBack(0));
      },
      fps: 24,
    },
  );

  const ticker = t('chrome.max.ticker', {
    defaultValue:
      'Doors 17:15 and 20:30 · Wednesday to Saturday · Verkstadsgatan 4, Göteborg · Nine courses, every one a sphere · Two stars ·',
  });

  return (
    <>
      <header className="rrx-nav">
        <svg
          ref={strip}
          className={worker.live ? 'rrx-strip rrx-strip-hid' : 'rrx-strip'}
          viewBox={`0 -24 ${STRIP_W} 104`}
          preserveAspectRatio="none"
          aria-hidden="true"
          focusable="false"
        >
          <g transform="translate(0 -26)">
            <path ref={back} className="rrx-strip-back" d={stripBack(0)} />
          </g>
          <g transform="translate(0 -30)">
            <path ref={front} className="rrx-strip-front" d={stripFront(0)} />
          </g>
        </svg>
        {worker.use && (
          <div
            ref={liveBox}
            className={worker.live ? 'rrx-strip rrx-strip-live' : 'rrx-strip rrx-strip-live rrx-strip-hid'}
            aria-hidden="true"
          >
            <div ref={liveFrame} className="rrx-strip-frame">
              <canvas
                ref={backCanvas}
                className="rrx-strip-back"
                style={{ top: -2 - STRIP_MARGIN, left: -STRIP_MARGIN, transformOrigin: `${STRIP_MARGIN}px ${STRIP_MARGIN}px` }}
              />
              <canvas ref={frontCanvas} className="rrx-strip-front" style={{ top: -6 - STRIP_MARGIN, left: -STRIP_MARGIN }} />
            </div>
          </div>
        )}
        <Cutout name="green-beetle" className="rrx-nav-beetle" sizes="56px" eager />
        <Link
          className="rrx-brand"
          to="/rebar-rutabaga"
          aria-label={t('site.nav.home', { defaultValue: 'Rebar & Rutabaga, the front page' })}
        >
          <BoilPatch boil={patches} className="rrx-patch rrx-patch-1" boxClassName="rrx-pbox rrx-patch-1" />
          <Mark />
          <Wordmark />
        </Link>
        <div className="rrx-ticker" aria-hidden="true">
          <span className="rrx-ticker-run">
            {ticker} {ticker}
          </span>
        </div>
        <div className="rrx-nav-end">
          <Link className="rrx-reserve" to="/rebar-rutabaga/reservations">
            <BoilPatch boil={patches} className="rrx-patch rrx-patch-2" boxClassName="rrx-pbox rrx-patch-2" />
            <span className="rrx-label">{t('site.nav.reserveShort', { defaultValue: 'Reserve' })}</span>
          </Link>
          <button
            ref={toggle}
            type="button"
            className="rrx-toggle"
            aria-expanded={open}
            aria-controls="rrx-menu"
            onClick={() => setOpen((o) => !o)}
          >
            <BoilPatch boil={patches} className="rrx-patch rrx-patch-3" boxClassName="rrx-pbox rrx-patch-3" />
            <span className="rrx-label">
              {open ? t('site.nav.close', { defaultValue: 'Close' }) : t('site.nav.open', { defaultValue: 'Menu' })}
            </span>
          </button>
        </div>
      </header>
      <MenuOverlay open={open} onClose={closeMenu} toggleRef={toggle} />
    </>
  );
}

/* ── footer: the mill certificate, stamped over ────────────────────────── */

/** "Wednesday 18 March" for a date, in the reader's language (British order for English: the house is in Europe). */
function useDayName(): (d: Ymd) => string {
  const { i18n } = useTranslation('c-rebar-rutabaga');
  const lang = !i18n.language || i18n.language.startsWith('en') ? 'en-GB' : i18n.language;
  return useMemo(() => {
    const f = new Intl.DateTimeFormat(lang, { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' });
    return (d: Ymd) => f.format(new Date(Date.UTC(d.y, d.m - 1, d.d)));
  }, [lang]);
}

/** Tonight at the house, in one or two short sentences, from `statusAt` (lib/rebar-rutabaga/hours.ts). */
function useTonight(now: Date): string {
  const { t } = useTranslation('c-rebar-rutabaga');
  const day = useDayName();
  const s = statusAt(now);
  switch (s.kind) {
    case 'before':
      return t('chrome.max.tonightBefore', {
        defaultValue: 'Open tonight. Doors at {{time}}.',
        time: clockText(s.doors),
      });
    case 'doors':
      return s.seating === 0
        ? t('chrome.max.tonightDoors1', {
            defaultValue: 'Doors are open. The first seating sits at {{time}}.',
            time: clockText(s.start),
          })
        : t('chrome.max.tonightDoors2', {
            defaultValue: 'Doors are open. The second seating sits at {{time}}.',
            time: clockText(s.start),
          });
    case 'seating':
      return s.seating === 0
        ? t('chrome.max.tonightSeating1', { defaultValue: 'The first seating is at the table.' })
        : t('chrome.max.tonightSeating2', { defaultValue: 'The second seating is at the table.' });
    case 'done':
      return t('chrome.max.tonightDone', {
        defaultValue: 'Done for tonight. Next doors {{day}} at {{time}}.',
        day: day(s.next),
        time: clockText(s.doors),
      });
    case 'private':
      return t('chrome.max.tonightPrivate', {
        defaultValue: 'Tonight belongs to a private party. Next doors {{day}} at {{time}}.',
        day: day(s.next),
        time: clockText(s.doors),
      });
    case 'closed':
      return t('chrome.max.tonightShut', {
        defaultValue: 'Shut today. Next doors {{day}} at {{time}}.',
        day: day(s.next),
        time: clockText(s.doors),
      });
  }
}

/** The footer's torn top edge, bitten deep, laid over the seam with the page above. */
const FOOT_EDGE = tornRectPath({ seed: 421, w: 1200, h: 120, tear: 18, perSide: 60 });

/** The line the doors' times ride on: a slow wave walked in short straight steps, each nudged off true. */
const DOORS_WAVE = (() => {
  const rnd = rng(431);
  const pts: string[] = [];
  for (let x = 4; x <= 396; x += 6) pts.push(`${x} ${(46 + Math.sin(x / 58) * 16 + (rnd() - 0.5) * 2.4).toFixed(1)}`);
  return `M${pts.join('L')}`;
})();

/** The luggage tag's eyelet (a lumpy ring) and its string, wandering off the top of the tag. */
const TAG_EYE = `${blobPath({ seed: 441, cx: 20, cy: 20, r: 15, roughness: 0.16, spikes: 0.05, points: 60 })}${blobPath({ seed: 442, cx: 20, cy: 20, r: 7, roughness: 0.2, spikes: 0.04, points: 40 })}`;
const TAG_STRING = wobbleLine({ seed: 443, x1: 20, y1: 20, x2: 120, y2: -60, amp: 7, step: 6 });

/** The rubber stamp's two ragged rims. */
const STAMP_RIM_OUT = tornRectPath({ seed: 451, w: 400, h: 150, tear: 5, perSide: 40 });
const STAMP_RIM_IN = tornRectPath({ seed: 452, w: 384, h: 134, tear: 4, perSide: 36 });

/** The margin note's hand-drawn arrow, pointing back up the page at the pictures it credits. */
const NOTE_ARROW = arrowPath({ seed: 461, x1: 10, y1: 70, x2: 92, y2: 10, w: 5, head: 3.4 });

/** The index card's red margin rule, drawn by hand. */
const CARD_RULE = wobbleLine({ seed: 471, x1: 2, y1: 0, x2: 2, y2: 400, amp: 1.4, step: 8 });

/** A paper scan under a slip's words: the slip's colour shows through it (multiply), so the words keep their ink. */
function Paper({ name }: { name: ChromePic }) {
  return <Cutout name={name} className="rrx-paper" sizes="(max-width: 640px) 100vw, 480px" />;
}

/** The words of a line, each set as its own cutting: a ransom note. Spaces stay real spaces, so it reads as a line. */
function Ransom({ text }: { text: string }) {
  const words = text.split(/\s+/).filter(Boolean);
  return (
    <span className="rrx-ransom">
      {words.map((w, i) => (
        <span key={i}>
          <span className={`rrx-rw rrx-rw-${i % 7}`}>{w}</span>{' '}
        </span>
      ))}
    </span>
  );
}

/** A passage broken at its sentences (and semicolons) into fragments of different widths and faces. */
function Fragments({ text }: { text: string }) {
  const parts = text.split(/(?<=[.;؛])\s+/).filter(Boolean);
  return (
    <span className="rrx-frags">
      {parts.map((p, i) => (
        <span key={i} className={`rrx-frag rrx-frag-${i % 4}`}>
          {p}{' '}
        </span>
      ))}
    </span>
  );
}

export function Footer({ now }: { now?: Date }) {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const pages = usePages();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  // The server renders tonight for the render time; the client brings it up to date when it arrives and when the tab
  // comes back.
  const [clock, setClock] = useState<Date>(() => now ?? new Date());
  useEffect(() => {
    if (now) return;
    const tick = () => document.hidden || setClock(new Date());
    tick();
    document.addEventListener('visibilitychange', tick);
    return () => document.removeEventListener('visibilitychange', tick);
  }, [now]);
  const tonight = useTonight(clock);
  const grams = new Intl.NumberFormat(i18n.language || 'en', { maximumFractionDigits: 1 }).format(menuSphereGrams());
  const range = sphereGramRange();
  const key = collageKeyFor(pathname);

  return (
    <footer className="rrx-footer">
      <svg
        className="rrx-foot-edge"
        viewBox="0 0 1200 60"
        preserveAspectRatio="none"
        aria-hidden="true"
        focusable="false"
      >
        <path d={FOOT_EDGE} />
      </svg>
      {/* Back layer: four toned pictures torn into a collage under the whole certificate (collage.ts), over one of
          them that takes whatever still shows through, so no ground shows bare and no seam runs across the page. */}
      <div className="rrx-foot-bgs" aria-hidden="true">
        <FootPic name="bg-harbor" />
        {FOOT_PIECES.map((piece, i) => (
          <FootPic
            key={i}
            name={FOOT_BGS[piece.pic]!}
            className={`rrx-fcl${piece.wideOnly ? ' rrx-fcl-w' : ''}${piece.narrowOnly ? ' rrx-fcl-n' : ''}`}
            style={{ ...piece.vars, clipPath: piece.clip } as CSSProperties}
          />
        ))}
      </div>
      <div className="rrx-foot-debris" aria-hidden="true">
        <Cutout name="rutabaga" className="rrx-fdeb rrx-fdeb-rutabaga" />
        <Cutout name="cloud" className="rrx-fdeb rrx-fdeb-cloud" sizes="(max-width: 640px) 60vw, 320px" />
        <Cutout name="stag-beetle" className="rrx-fdeb rrx-fdeb-stag" />
        <Cutout name="crab-nebula" className="rrx-fdeb rrx-fdeb-nebula" sizes="(max-width: 640px) 70vw, 360px" />
        <Cutout name="green-beetle" className="rrx-fdeb rrx-fdeb-beetle" />
        <Cutout name="moon-jar" className="rrx-fdeb rrx-fdeb-jar" />
        <Cutout name="frog-vessel" className="rrx-fdeb rrx-fdeb-frog" />
      </div>
      <div className="rrx-cert">
        <div className="rrx-cell rrx-c-name" data-field="hot">
          <Paper name="paper-sheet-music" />
          <Mark />
          <Wordmark />
        </div>
        <Cutout name="pocket-watch" className="rrx-tile rrx-t-watch" sizes="(max-width: 640px) 34vw, 180px" />
        <address className="rrx-cell rrx-c-address rrx-tag" data-field="lemon">
          <Paper name="paper-snails" />
          <svg className="rrx-tag-eye" viewBox="0 -64 130 100" aria-hidden="true" focusable="false">
            <path className="rrx-tag-string" d={TAG_STRING} />
            <path className="rrx-tag-ring" d={TAG_EYE} fillRule="evenodd" />
          </svg>
          <span className="rrx-k">{t('site.foot.address', { defaultValue: 'Address' })}</span>
          {t('site.footer.street', { defaultValue: 'Verkstadsgatan 4, 417 07 Göteborg, Sverige' })}
          <Cutout name="compass-sundial" className="rrx-pin rrx-pin-a" />
        </address>
        <p className="rrx-cell rrx-c-doors" data-field="cyan">
          <Paper name="paper-sketches" />
          <span className="rrx-k">{t('site.foot.doors', { defaultValue: 'Doors' })}</span>
          <svg className="rrx-wave" viewBox="0 0 400 80" focusable="false">
            <path id="rrx-doors-wave" className="rrx-wave-line" d={DOORS_WAVE} />
            <text className="rrx-wave-text" direction="ltr">
              <textPath href="#rrx-doors-wave" startOffset="3%">
                17:15 · 20:30
              </textPath>
            </text>
          </svg>
          <span className="rrx-vert">{t('site.foot.nights', { defaultValue: 'Wednesday to Saturday' })}</span>
          <Cutout name="lighthouse-clock" className="rrx-pin rrx-pin-b" />
        </p>
        <p className="rrx-cell rrx-c-tonight" data-field="cobalt">
          <Paper name="paper-sketches" />
          <span className="rrx-k">{t('chrome.max.tonight', { defaultValue: 'Tonight' })}</span>
          <span className="rrx-stamp">
            <svg className="rrx-stamp-rim" viewBox="-8 -8 416 166" preserveAspectRatio="none" aria-hidden="true" focusable="false">
              <path d={STAMP_RIM_OUT} />
              <path d={STAMP_RIM_IN} transform="translate(8 8)" />
            </svg>
            <span className="rrx-stamp-words" suppressHydrationWarning>
              {tonight}
            </span>
          </span>
          <Cutout name="barometer" className="rrx-pin rrx-pin-c" />
        </p>
        <p className="rrx-cell rrx-c-seatings" data-field="candy">
          <span className="rrx-k">{t('site.footer.seatings', { defaultValue: 'Seatings' })}</span>
          <bdi className="rrx-price">17:30 · 20:45</bdi>
          {t('site.foot.covers', { defaultValue: '22 covers each' })}
        </p>
        <Cutout name="friendship-quilt" className="rrx-tile rrx-t-quilt" sizes="(max-width: 640px) 34vw, 180px" />
        <p className="rrx-cell rrx-c-phone" data-field="tang">
          <Paper name="paper-sheet-music" />
          <span className="rrx-k rrx-k-vert">{t('book.telephone', { ns: 'c-rebar-rutabaga', defaultValue: 'Telephone' })}</span>
          <span className="rrx-phone-body">
            <a href="tel:+4631181463" className="rrx-phone">
              <bdi>+46 31 18 14 63</bdi>
            </a>
            <br />
            <a href="mailto:bord@rebarochrutabaga.se">bord@rebarochrutabaga.se</a>
          </span>
          <Cutout name="teapot" className="rrx-pin rrx-pin-d" />
        </p>
        <p className="rrx-cell rrx-c-booking rrx-card" data-field="mint">
          <Paper name="paper-sheet-music" />
          <svg className="rrx-card-rule" viewBox="0 0 4 400" preserveAspectRatio="none" aria-hidden="true" focusable="false">
            <path d={CARD_RULE} />
          </svg>
          <span className="rrx-k rrx-card-tab">{t('site.foot.booking', { defaultValue: 'Booking' })}</span>
          <span className="rrx-typed">
            {t('book.opens', { ns: 'c-rebar-rutabaga',
              defaultValue: 'Bookings open on the first of each month at 09:00 CET, for the month after next.',
            })}
          </span>
          <Cutout name="door-key" className="rrx-pin rrx-pin-e" />
        </p>
        <p className="rrx-cell rrx-c-closed" data-field="lemon">
          <Paper name="paper-snails" />
          <span className="rrx-k">{t('chrome.max.closures', { defaultValue: 'Shut' })}</span>
          <Ransom
            text={t('chrome.max.closuresLine', {
              defaultValue:
                'Shut all of July, the week of midsummer and 22 December to 7 January. Tuesdays belong to private dining.',
            })}
          />
          <Cutout name="snail" className="rrx-pin rrx-pin-f" />
        </p>
        <Cutout name="umbrella" className="rrx-tile rrx-t-umbrella" sizes="(max-width: 640px) 24vw, 120px" />
        <p className="rrx-cell rrx-c-grams" data-field="acid">
          <Paper name="paper-sketches" />
          <span className="rrx-k">{t('chrome.max.grams', { defaultValue: 'The nine spheres, weighed' })}</span>
          <span className="rrx-filled">
            <bdi>{grams} g</bdi>
          </span>
          <Fragments
            text={t('chrome.max.gramsLine', {
              defaultValue:
                'One sphere of each course at the size it is served, {{min}} to {{max}} mm across, weighed as if it were water. The rutabaga alone is {{big}} g; a birch sap pearl is {{small}} g.',
              min: MIN_DIAMETER_MM,
              max: MAX_DIAMETER_MM,
              big: range.max,
              small: range.min,
            })}
          />
          <Cutout name="scale" className="rrx-pin rrx-pin-g" />
        </p>
        <Cutout name="seven-sleepers" className="rrx-tile rrx-t-sleepers" sizes="(max-width: 640px) 40vw, 200px" />
        <blockquote className="rrx-cell rrx-c-proverb rrx-balloon" data-field="candy">
          <Paper name="paper-butterfly" />
          <span className="rrx-k">{t('chrome.max.proverb', { defaultValue: 'Weather, as the almanac has it' })}</span>
          <span className="rrx-shout" lang="sv">
            {t('chrome.max.proverbSv', { defaultValue: 'Regn på sjusovaredagen betyder regn i sju veckor framåt.' })}
          </span>
          {t('chrome.max.proverbEn', {
            defaultValue:
              'Rain on Seven Sleepers’ Day, 27 July, means rain for seven weeks. The house is shut all July, so it never finds out.',
          })}{' '}
          <a href="https://sv.wikipedia.org/wiki/Sjusovaredagen" lang="sv" rel="noopener">
            {t('chrome.max.proverbSource', { defaultValue: 'Sjusovaredagen, Swedish Wikipedia' })}
          </a>
          <Cutout name="owl" className="rrx-pin rrx-pin-h" />
        </blockquote>
        <p className="rrx-cell rrx-c-credits rrx-note" data-field="peach">
          <Paper name="paper-snails" />
          <svg className="rrx-note-arrow" viewBox="0 0 100 80" aria-hidden="true" focusable="false">
            <path d={NOTE_ARROW} />
          </svg>
          <span className="rrx-k">{t('chrome.max.credits', { defaultValue: 'Pictures' })}</span>
          <a href={`/rebar-rutabaga/collage/${key}/CREDITS.md`}>
            {t('chrome.max.creditsPage', { defaultValue: 'Credits for the pictures on this page' })}
          </a>
          <br />
          <a href="/rebar-rutabaga/collage/chrome/CREDITS.md">
            {t('chrome.max.creditsChrome', { defaultValue: 'Credits for the nav, menu and footer' })}
          </a>
          <Cutout name="frog-pendant" className="rrx-pin rrx-pin-i" />
        </p>
        <Cutout name="compass-quilt" className="rrx-tile rrx-t-compass" sizes="(max-width: 640px) 34vw, 180px" />
        <nav
          className="rrx-cell rrx-c-links"
          data-field="acid"
          aria-label={t('site.footer.pages', { defaultValue: 'The house' })}
        >
          <Paper name="paper-sketches" />
          <Cutout name="coin-athena" className="rrx-pin rrx-pin-j" />
          <Cutout name="ace-spades" className="rrx-pin rrx-pin-k" />
          {pages.map((p) => (
            <Link key={p.key} to={p.path as '/rebar-rutabaga'}>
              {p.name}
            </Link>
          ))}
        </nav>
      </div>
      <div className="rrx-rule">
        <Cutout name="bg-harbor" className="rrx-rule-bg" sizes="(max-width: 640px) 100vw, 1280px" />
        <Mark className="rrx-rule-mark" pearlX={42} />
        <span>{t('site.foot.colophon', { defaultValue: 'A kitchen by RMH Studios. Two stars. Nine spheres.' })}</span>
        <a href="/">{t('site.footer.studios', { defaultValue: '← RMH Studios' })}</a>
      </div>
    </footer>
  );
}
