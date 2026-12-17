/**
 * The front of the house, rebuilt as a cabinet of curiosities (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Home"). The world it collides: Victorian and older botanical plates of brassicas, NASA's planets and moons as the
 * nine spheres' cousins, Alfred Palmer's 1941 steelworks, Hokusai's wave, beetles, a lover's eye and an anatomist's
 * eyes, and a 1906 stereograph of Göteborg's market hall. Palette: acid chartreuse, hot vermilion, cobalt, bubblegum
 * pink, oxblood. Faces: Bungee Shade (the title's letters), Rubik Wet Paint (the section calls), Gloock (posters and
 * doors); reading text stays Alegreya.
 *
 * Everything the page had is still here: the live panorama (now seen through a torn hole), the premise, the readouts,
 * both calls to action, the caption, the nine spheres on the crane rail at true size (their outlines are lumpy blobs
 * around the measured diameter), the running sentence and its notes, the three doors and the call to the book. Added:
 * a cousin in the solar system for each sphere (ratios true to half a per cent, lib/rebar-rutabaga/home-almanac.ts),
 * a margin almanac computed for the render date, the rutabaga's history in Sweden, a footnote on every figure and a
 * catalogue of the pictures. Sources: components/rebar-rutabaga/sources/index.md.
 *
 * Motion. CSS: cut-outs orbit at rest, letters and slips wobble, a ticker crawls, six parallax depths and the title's
 * scatter run on scroll-driven animations (no main thread; a browser without them keeps the finished pose). JS, one
 * `useLiveLoop`: on the full tier the blob outlines boil and stretch with scroll speed. Still: nothing moves and
 * nothing is hidden; server HTML is the still composition.
 *
 * Cost: one loop while the page is on screen; at most about twenty path rewrites a frame (only the visible ones) and
 * one custom property on the page root when the scroll speed changes. Measured in the hand-back of this redesign.
 */
import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { MENU_PRICE_SEK } from '@/lib/rebar-rutabaga/prices';
import { DOORS_MIN, SEATING_START_MIN, clockText, stockholmNow, type Ymd } from '@/lib/rebar-rutabaga/hours';
import { BODY_KM, COUSINS, daylightAt, moonAt, seasonAt, tonightAt, type Body } from '@/lib/rebar-rutabaga/home-almanac';
import { blobPath, jitterPolygonCss, polygonCss, rng, wobbleLine } from '@/lib/rebar-rutabaga/organic';
import { courseText } from './copy';
import { RrLink, useKronor } from './shared';
import { useLiveLoop } from './motion/useLiveLoop';

const Panorama = lazy(() => import('./Panorama').then((m) => ({ default: m.Panorama })));

/** One millimetre as a CSS pixel count (the 96 dpi reference pixel), so the spheres are drawn at the size they arrive. */
export const PX_PER_MM = 3.78;

const DIR = '/rebar-rutabaga/collage/index';

// ── pictures ──────────────────────────────────────────────────────────

interface Pic {
  name: string;
  /** Widths written by the recipe, smallest first; the last is the master. */
  widths: readonly number[];
  w: number;
  h: number;
  /** Already cut out (alpha): no mask needed. */
  cut?: boolean;
}

const PICS = {
  wave: { name: 'wave', widths: [640, 960, 1280], w: 1280, h: 959 },
  bessemer: { name: 'bessemer', widths: [400, 800], w: 800, h: 1013 },
  slag: { name: 'slag', widths: [320, 640], w: 640, h: 707 },
  navet: { name: 'navet-jaune', widths: [260], w: 260, h: 456, cut: true },
  eyeRing: { name: 'eye-miniature', widths: [200, 400], w: 400, h: 440, cut: true },
  eyePlate: { name: 'eye-plate', widths: [480, 960], w: 960, h: 350 },
  ladybird: { name: 'ladybird', widths: [240, 480], w: 480, h: 273, cut: true },
  stag: { name: 'stag-beetle', widths: [260, 520], w: 520, h: 604, cut: true },
  carved: { name: 'cabbage-beetle', widths: [260, 520], w: 520, h: 723, cut: true },
  section: { name: 'cabbage-section', widths: [360, 720], w: 720, h: 1113 },
  insects: { name: 'insects', widths: [480, 960], w: 960, h: 533 },
  market: { name: 'goteborg-market', widths: [320, 640], w: 640, h: 627 },
  screen: { name: 'four-seasons', widths: [480, 960], w: 960, h: 649 },
  nautilus: { name: 'nautilus', widths: [220, 440], w: 440, h: 599, cut: true },
  octopus: { name: 'octopus', widths: [320, 640], w: 640, h: 782 },
  crystal: { name: 'rock-crystal', widths: [180, 360], w: 360, h: 733, cut: true },
} as const satisfies Record<string, Pic>;

const BODY_PIC: Record<Body, string | null> = {
  Mimas: 'mimas',
  Pluto: 'pluto',
  Earth: 'earth',
  Moon: 'moon',
  Europa: 'europa',
  Io: 'io',
  Titan: 'titan',
  Enceladus: 'enceladus',
  Uranus: 'uranus',
  Triton: null,
  Charon: null,
  Jupiter: null,
};

const srcOf = (p: Pic, w: number) => `${DIR}/${p.name}${p.widths.length > 1 ? `-${w}` : ''}.webp`;

/** A decorative cut-out: a parallax layer, an orbit inside it, the picture masked by a blob unless it is a cut-out. */
function Cut({
  pic,
  className,
  seed,
  depth = 3,
  sizes,
  eager,
  rough = 0.16,
}: {
  pic: Pic;
  className: string;
  seed: number;
  depth?: 1 | 2 | 3 | 4 | 5 | 6;
  sizes: string;
  eager?: boolean;
  rough?: number;
}) {
  const style: CSSProperties | undefined = pic.cut ? undefined : { clipPath: polygonCss({ seed, roughness: rough, spikes: 0.035 }) };
  return (
    <span className={`ix-cut ix-d${depth} ${className}`} aria-hidden="true">
      <span className="ix-orbit">
        <img
          src={srcOf(pic, pic.widths[0]!)}
          srcSet={pic.widths.length > 1 ? pic.widths.map((w) => `${srcOf(pic, w)} ${w}w`).join(', ') : undefined}
          sizes={pic.widths.length > 1 ? sizes : undefined}
          width={pic.w}
          height={pic.h}
          alt=""
          loading={eager ? 'eager' : 'lazy'}
          decoding="async"
          style={style}
          suppressHydrationWarning
        />
      </span>
    </span>
  );
}

/** A flat colour field with a torn outline, for text to sit on. The clip is on a decorative child, never on a control. */
function Field({ seed, tone, className = '', children, as: As = 'div', id, labelledBy, style }: { seed: number; tone: string; className?: string; children: ReactNode; as?: 'div' | 'section' | 'aside' | 'header' | 'li' | 'figure'; id?: string; labelledBy?: string; style?: CSSProperties }) {
  return (
    <As className={`ix-field ix-t-${tone} ${className}`} id={id} aria-labelledby={labelledBy} style={style}>
      <span className="ix-field-bg" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed, tear: 2.2, perSide: 22 }) }} />
      {children}
    </As>
  );
}

/** A footnote mark: a superscript link with a 44px target from its pseudo-element. */
function Mark({ n }: { n: number }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <sup className="ix-mark">
      <a href={`#rp-note-${n}`} aria-label={t('home.noteLabel', { defaultValue: 'Note {{n}}', n })}>
        {n}
      </a>
    </sup>
  );
}

/** A hand-drawn underline under a standalone link (no straight rule anywhere). */
function Squiggle({ seed }: { seed: number }) {
  return (
    <svg className="ix-squiggle" viewBox="0 0 200 10" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <path d={wobbleLine({ seed, x1: 2, y1: 5, x2: 198, y2: 5, amp: 3.2 })} />
    </svg>
  );
}

/** A torn edge in the previous section's colour, hanging over the top of this one, so no section starts on a straight line. */
function lipPolygon(seed: number): string {
  const r = rng(seed);
  const n = 40;
  const pts = ['0% 0%', '100% 0%'];
  for (let k = 0; k < n; k++) {
    const x = 100 - (k * 100) / (n - 1) + (k && k < n - 1 ? (r() - 0.5) * 1.6 : 0);
    const tongue = r() < 0.14 ? 22 + r() * 18 : 0;
    const y = Math.min(100, 30 + r() * 34 + tongue);
    pts.push(`${x.toFixed(2)}% ${y.toFixed(1)}%`);
  }
  return `polygon(${pts.join(', ')})`;
}

const LIP_TONE = { verm: 'var(--ix-verm)', cobalt: 'var(--ix-cobalt)', chart: 'var(--ix-chart)', ox: 'var(--ix-ox)', pink: 'var(--ix-pink)' } as const;

function Lip({ seed, tone }: { seed: number; tone: keyof typeof LIP_TONE }) {
  return <span className="ix-lip" aria-hidden="true" style={{ clipPath: lipPolygon(seed), '--lip': LIP_TONE[tone] } as CSSProperties} />;
}

/** A small cut-out of a picture, in the flow, for the catalogue. */
function Thumb({ src, w, h, cut, seed }: { src: string; w: number; h: number; cut?: boolean; seed: number }) {
  return (
    <span className="ix-thumb" aria-hidden="true">
      <img
        src={src}
        width={w}
        height={h}
        alt=""
        loading="lazy"
        decoding="async"
        suppressHydrationWarning
        style={cut ? undefined : { clipPath: polygonCss({ seed, roughness: 0.18, spikes: 0.05 }) }}
      />
    </span>
  );
}

// ── the morphing loop ─────────────────────────────────────────────────

interface Morph {
  el: SVGPathElement;
  seed: number;
  r: number;
  rough: number;
  spikes: number;
  speed: number;
}

/**
 * The page's one frame loop. Full tier: the registered blob paths boil (a slow `t`, 20 times a second) and the
 * stretchable layers on screen carry the scroll speed as `--ix-v` (-1..1) and `--ix-va` (0..1), which the CSS turns
 * into stretch. The speed is written on those few elements, never on the page root: a custom property on the root
 * re-resolves the style of every element below it, which measured at tens of milliseconds a frame on this page.
 * Lite: the loop runs but returns at once (the CSS drifts carry the page). Still: the loop never starts and the
 * paths keep their server shape.
 */
function useCabinetMotion(root: React.RefObject<HTMLDivElement | null>) {
  const morphs = useRef(new Map<string, Morph>());
  const visible = useRef(new Set<string>());
  const stretchy = useRef(new Set<HTMLElement | SVGElement>());
  const state = useRef({ y: 0, v: 0, shown: 0, frame: 0 });
  const full = useRef(false);

  const register = useCallback((key: string, m: Omit<Morph, 'el'>) => (el: SVGPathElement | null) => {
    if (el) morphs.current.set(key, { ...m, el });
    else morphs.current.delete(key);
  }, []);

  const tier = useLiveLoop(
    root,
    (seconds, dt) => {
      if (!full.current) return;
      const s = state.current;
      // scroll speed, smoothed: px per second scaled so a brisk flick reads about 1
      const y = window.scrollY;
      const raw = dt > 0 ? (y - s.y) / dt / 2400 : 0;
      s.y = y;
      s.v += (Math.max(-1, Math.min(1, raw)) - s.v) * Math.min(1, dt * 6);
      if (Math.abs(s.v) < 0.004) s.v = 0;
      if (Math.abs(s.v - s.shown) > 0.02 || (s.v === 0 && s.shown !== 0)) {
        s.shown = s.v;
        const v = s.v.toFixed(2);
        const va = Math.abs(s.v).toFixed(2);
        for (const el of stretchy.current) {
          el.style.setProperty('--ix-v', v);
          el.style.setProperty('--ix-va', va);
        }
      }
      // boil the visible outlines at 20 fps
      s.frame++;
      if (s.frame % 3) return;
      for (const key of visible.current) {
        const m = morphs.current.get(key);
        if (!m) continue;
        m.el.setAttribute('d', blobPath({ seed: m.seed, cx: 50, cy: 50, r: m.r, roughness: m.rough, spikes: m.spikes, t: seconds * m.speed }));
      }
    },
    {
      onStill: () => {
        for (const el of stretchy.current) {
          el.style.removeProperty('--ix-v');
          el.style.removeProperty('--ix-va');
        }
      },
    },
  );

  // Only what is on screen is rewritten: the outlines that boil and the layers that stretch.
  useEffect(() => {
    full.current = tier === 'full';
    const rootEl = root.current;
    if (tier !== 'full' || !rootEl) return;
    const shown = visible.current;
    const stretch = stretchy.current;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          const el = e.target as HTMLElement | SVGElement;
          const key = el.dataset.morph;
          if (key) {
            if (e.isIntersecting) shown.add(key);
            else shown.delete(key);
            continue;
          }
          if (e.isIntersecting) stretch.add(el);
          else {
            stretch.delete(el);
            el.style.removeProperty('--ix-v');
            el.style.removeProperty('--ix-va');
          }
        }
      },
      { rootMargin: '120px' },
    );
    for (const m of morphs.current.values()) io.observe(m.el);
    for (const el of rootEl.querySelectorAll<HTMLElement | SVGElement>('.ix-stretch')) io.observe(el);
    return () => {
      io.disconnect();
      shown.clear();
      for (const el of stretch) {
        el.style.removeProperty('--ix-v');
        el.style.removeProperty('--ix-va');
      }
      stretch.clear();
    };
  }, [tier, root]);

  return { register, tier };
}

type Register = ReturnType<typeof useCabinetMotion>['register'];

/** A blob drawn in a 100 × 100 box, registered to boil. */
function Blob({ id, seed, r = 44, rough = 0.2, spikes = 0.04, speed = 0.05, className, register }: { id: string; seed: number; r?: number; rough?: number; spikes?: number; speed?: number; className: string; register: Register }) {
  return (
    <svg className={className} viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <path data-morph={id} ref={register(id, { seed, r, rough, spikes, speed })} d={blobPath({ seed, cx: 50, cy: 50, r, roughness: rough, spikes })} />
    </svg>
  );
}

// ── the title ─────────────────────────────────────────────────────────

const TITLE = 'Rebar & Rutabaga';

/** The title's letters, each with its own scatter vector (seeded, so server and client agree). */
function Letters({ seed, className }: { seed: number; className: string }) {
  const r = rng(seed);
  const words = TITLE.split(' ');
  let i = 0;
  return (
    <span className={className} aria-hidden="true" dir="ltr">
      {words.map((w, wi) => (
        <span key={wi} className="ix-word">
          {[...w].map((ch) => {
            const k = i++;
            const style = {
              '--dx': `${Math.round((r() * 2 - 1) * 46)}vw`,
              '--dy': `${Math.round((r() * 2 - 1) * 60 + 10)}vh`,
              '--rot': `${Math.round((r() * 2 - 1) * 540)}deg`,
              '--sc': (0.4 + r() * 1.8).toFixed(2),
              '--wd': `${(-r() * 4).toFixed(2)}s`,
              '--tone': k % 4,
            } as CSSProperties;
            return (
              <span key={k} className={`ix-l ix-l${k % 4}`} style={style}>
                <span className="ix-l-in">{ch}</span>
              </span>
            );
          })}
        </span>
      ))}
    </span>
  );
}

// ── the scene ─────────────────────────────────────────────────────────

function Scene({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const host = useRef<HTMLElement>(null);
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  const hole = useMemo(() => polygonCss({ seed: 1963, roughness: 0.2, spikes: 0.05, points: 150 }), []);
  return (
    <section ref={host} className="rp-scene ix-scene" aria-labelledby="rp-hero-title">
      <Blob id="scene-a" seed={41} rough={0.3} spikes={0.06} className="ix-bg ix-bg-scene-a ix-stretch" register={register} />
      <Blob id="scene-b" seed={77} rough={0.26} spikes={0.08} speed={0.08} className="ix-bg ix-bg-scene-b ix-stretch" register={register} />
      <Cut pic={PICS.wave} className="ix-c-wave" seed={11} depth={1} sizes="(min-width: 900px) 60vw, 120vw" eager rough={0.22} />
      <Cut pic={PICS.bessemer} className="ix-c-bessemer" seed={12} depth={4} sizes="(min-width: 900px) 22vw, 44vw" eager />

      <div className="ix-hole">
        <Blob id="rim" seed={1998} r={47} rough={0.22} spikes={0.07} speed={0.06} className="ix-rim ix-stretch" register={register} />
        <div className="rp-hall" style={{ clipPath: hole }}>
          <img
            className="rp-hall-still"
            src="/images/rebar-rutabaga/hall-1600.webp"
            width={1600}
            height={900}
            alt=""
            fetchPriority="high"
            decoding="async"
            suppressHydrationWarning
          />
          {mounted ? (
            <Suspense fallback={null}>
              <Panorama hostRef={host} />
            </Suspense>
          ) : null}
          <div className="rp-hall-pool" aria-hidden="true" />
        </div>
      </div>

      <Cut pic={PICS.navet} className="ix-c-navet" seed={13} depth={5} sizes="160px" eager />
      <Cut pic={PICS.eyeRing} className="ix-c-eye" seed={14} depth={6} sizes="140px" eager />
      <Cut pic={PICS.ladybird} className="ix-c-ladybird" seed={15} depth={3} sizes="180px" eager />

      <div className="rp-scene-text ix-scene-text">
        <Field seed={3} tone="chart" className="ix-kicker-field">
          <p className="rp-kicker ix-kicker">{t('home.kicker', { defaultValue: 'Göteborg · since 2021' })}</p>
        </Field>
        <Field seed={5} tone="cobalt" className="ix-title-field">
          <h1 className="rp-h1 ix-h1" id="rp-hero-title">
            <span className="ix-sr">
              <span>Rebar</span> <span className="rp-amp">&amp;</span> <span>Rutabaga</span>
            </span>
            <Letters seed={21} className="ix-letters ix-letters-hero" />
          </h1>
        </Field>
        <Field seed={7} tone="pink" className="ix-lede-field">
          <p className="rp-scene-lede ix-lede">
            {t('home.lede', {
              defaultValue:
                'Nine courses, every one of them a sphere, served on blackened steel in a rebar foundry that closed in 1998. Twenty-four bulbs at nine per cent. One candle per table.',
            })}
            <Mark n={8} />
            <Mark n={2} />
          </p>
        </Field>
      </div>

      <div className="rp-scene-foot ix-scene-foot">
        <ul className="rp-readouts ix-readouts">
          <li className="ix-chip ix-chip-a">
            <span className="ix-chip-bg" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 101, roughness: 0.16, spikes: 0.04 }) }} />
            {t('hero.stars', { defaultValue: 'Two stars' })}
            <Mark n={5} />
          </li>
          <li className="ix-chip ix-chip-b">
            <span className="ix-chip-bg" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 102, roughness: 0.16, spikes: 0.04 }) }} />
            {t('hero.nights', { defaultValue: 'Wed – Sat' })}
            <Mark n={6} />
          </li>
          <li className="ix-chip ix-chip-c">
            <span className="ix-chip-bg" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 103, roughness: 0.16, spikes: 0.04 }) }} />
            <bdi>{kr(MENU_PRICE_SEK)}</bdi>
            <Mark n={7} />
          </li>
        </ul>
        <div className="rp-scene-actions ix-actions">
          <Link to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid ix-btn">
            <span className="ix-btn-bg" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 104, roughness: 0.15, spikes: 0.04 }) }} />
            <span className="ix-btn-label">{t('home.ctaBook', { defaultValue: 'Reserve a table' })}</span>
          </Link>
          <Link to="/rebar-rutabaga/menu" className="rp-textlink ix-link">
            {t('home.ctaMenu', { defaultValue: 'Read the menu' })}
            <Squiggle seed={105} />
          </Link>
        </div>
        <Field seed={9} tone="paper" className="ix-caption-field">
          <p className="rp-caption ix-caption">
            {t('home.hallCaption', {
              defaultValue: 'A fabrication hall with an overhead crane, standing in for ours. Ours has the same rail and fewer bulbs.',
            })}
          </p>
        </Field>
      </div>
    </section>
  );
}

// ── the ticker ────────────────────────────────────────────────────────

function Ticker() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const line = t('home.max.ticker', {
    defaultValue:
      'kålrot in Swedish and Norwegian · rotabagge in Västergötland · rabba in Skåne · kålroe in Danish · lanttu in Finnish · Steckrübe in German · swede in England · neep in Scotland · navet jaune in Québec · rutabaga in America ·',
  });
  return (
    <div className="ix-ticker">
      <span className="ix-ticker-bg" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 31, tear: 9, perSide: 60 }) }} />
      <p className="ix-ticker-track">
        <span>{line}</span>
        <span aria-hidden="true"> {line}</span>
      </p>
    </div>
  );
}

// ── the almanac ───────────────────────────────────────────────────────

function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    setNow(new Date());
    const id = window.setInterval(() => setNow(new Date()), 60_000);
    return () => window.clearInterval(id);
  }, []);
  return now;
}

function dayName(t: TFunction, lang: string, ymd: Ymd): string {
  const d = new Date(Date.UTC(ymd.y, ymd.m - 1, ymd.d, 12));
  try {
    return new Intl.DateTimeFormat(lang || 'en', { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' }).format(d);
  } catch {
    return t('home.max.dateFallback', { defaultValue: '{{d}}/{{m}}', d: ymd.d, m: ymd.m });
  }
}

function TonightLine({ now }: { now: Date }) {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const night = tonightAt(now);
  const times = { d1: clockText(DOORS_MIN[0]), d2: clockText(DOORS_MIN[1]), s1: clockText(SEATING_START_MIN[0]), s2: clockText(SEATING_START_MIN[1]) };
  if (night.kind === 'service') {
    const head = t('home.max.tonightOpen', { defaultValue: 'Open tonight. Doors at {{d1}} and {{d2}}, seatings at {{s1}} and {{s2}}.', ...times });
    let phase: string;
    switch (night.phase) {
      case 'before':
        phase = t('home.max.phaseBefore', { defaultValue: 'The candles are not lit yet.' });
        break;
      case 'doors-first':
        phase = t('home.max.phaseDoors1', { defaultValue: 'The doors are open for the first seating.' });
        break;
      case 'first':
        phase = t('home.max.phaseFirst', { defaultValue: 'The first seating is at the table.' });
        break;
      case 'doors-second':
        phase = t('home.max.phaseDoors2', { defaultValue: 'The doors are open for the second seating.' });
        break;
      case 'second':
        phase = t('home.max.phaseSecond', { defaultValue: 'The second seating is at the table.' });
        break;
      default:
        phase = t('home.max.phaseDone', { defaultValue: 'Both seatings are done. The candles are out.' });
    }
    return (
      <p suppressHydrationWarning>
        <span className="ix-glyph" aria-hidden="true">
          ◆{' '}
        </span>
        {head} {phase}
      </p>
    );
  }
  const next = dayName(t, i18n.language, night.next);
  let why: string;
  if (night.kind === 'private') why = t('home.max.closedPrivate', { defaultValue: 'Tuesday. The hall is booked for private dining.' });
  else if (night.reason === 'winter') why = t('home.max.closedWinter', { defaultValue: 'Shut for the winter break, 22 December to 7 January.' });
  else if (night.reason === 'july') why = t('home.max.closedJuly', { defaultValue: 'Shut for July.' });
  else if (night.reason === 'midsummer') why = t('home.max.closedMidsummer', { defaultValue: 'Shut for the week of midsummer.' });
  else why = t('home.max.closedWeekday', { defaultValue: 'Closed tonight. Sunday and Monday the hall is dark.' });
  return (
    <p suppressHydrationWarning>
      <span className="ix-glyph" aria-hidden="true">
        ◇{' '}
      </span>
      {why} {t('home.max.nextDoors', { defaultValue: 'Next doors on {{next}} at {{d1}}.', next, d1: times.d1 })}
    </p>
  );
}

function Almanac({ register }: { register: Register }) {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const now = useNow();
  const season = seasonAt(now);
  const day = daylightAt(now);
  const moon = moonAt(now);
  const seasonName = (() => {
    switch (season.season) {
      case 'spring':
        return t('home.max.spring', { defaultValue: 'Spring' });
      case 'summer':
        return t('home.max.summer', { defaultValue: 'Summer' });
      case 'autumn':
        return t('home.max.autumn', { defaultValue: 'Autumn' });
      default:
        return t('home.max.winter', { defaultValue: 'Winter' });
    }
  })();
  const nextName = (() => {
    switch (season.next) {
      case 'march-equinox':
        return t('home.max.marchEquinox', { defaultValue: 'the March equinox' });
      case 'june-solstice':
        return t('home.max.juneSolstice', { defaultValue: 'the June solstice' });
      case 'september-equinox':
        return t('home.max.septemberEquinox', { defaultValue: 'the September equinox' });
      default:
        return t('home.max.decemberSolstice', { defaultValue: 'the December solstice' });
    }
  })();
  const moonName = (() => {
    switch (moon.phase) {
      case 'new':
        return t('home.max.moonNew', { defaultValue: 'new' });
      case 'waxing-crescent':
        return t('home.max.moonWaxCres', { defaultValue: 'a waxing crescent' });
      case 'first-quarter':
        return t('home.max.moonFirst', { defaultValue: 'at first quarter' });
      case 'waxing-gibbous':
        return t('home.max.moonWaxGib', { defaultValue: 'waxing gibbous' });
      case 'full':
        return t('home.max.moonFull', { defaultValue: 'full' });
      case 'waning-gibbous':
        return t('home.max.moonWanGib', { defaultValue: 'waning gibbous' });
      case 'last-quarter':
        return t('home.max.moonLast', { defaultValue: 'at last quarter' });
      default:
        return t('home.max.moonWanCres', { defaultValue: 'a waning crescent' });
    }
  })();
  const hours = Math.floor(day.minutes / 60);
  const mins = day.minutes % 60;
  const change = day.change;
  const history = [
    ['1578', t('home.max.hist1578', { defaultValue: 'A Swedish text describes "Hwit Kåål root", a white cabbage root.' })],
    ['1620', t('home.max.hist1620', { defaultValue: 'The Swiss botanist Gaspard Bauhin prints the first known description, of the plant growing wild in Sweden.' })],
    ['1750', t('home.max.hist1750', { defaultValue: 'Around this year, by John Sinclair’s account, it reaches England from Germany, where it is called the Swedish turnip.' })],
    ['1781', t('home.max.hist1781', { defaultValue: 'It reaches Scotland by way of Sweden, and becomes the neep.' })],
    ['1789', t('home.max.hist1789', { defaultValue: 'The first known use of "rutabaga" in English, from rotabagge, its name in Västergötland, the province around old Göteborg.' })],
    ['1916', t('home.max.hist1916', { defaultValue: 'Germany’s Steckrübenwinter of 1916 to 1917. Under the Allied blockade, rutabaga stew is the staple.' })],
  ] as const;
  return (
    <aside className="ix-almanac" aria-labelledby="ix-almanac-title">
      <Blob id="almanac" seed={505} rough={0.24} spikes={0.05} className="ix-bg ix-bg-almanac ix-stretch" register={register} />
      <Field seed={51} tone="chart" className="ix-alm-head">
        <h2 id="ix-almanac-title" className="ix-wet">
          {t('home.max.almanacTitle', { defaultValue: 'The almanac in the margin' })}
        </h2>
        <p className="ix-alm-date" suppressHydrationWarning>
          {dayName(t, i18n.language, stockholmNow(now))}
        </p>
      </Field>
      <Field seed={52} tone="paper" className="ix-alm-slip ix-slip-a">
        <h3>{t('home.max.tonightTitle', { defaultValue: 'Tonight' })}</h3>
        <TonightLine now={now} />
      </Field>
      <Field seed={53} tone="pink" className="ix-alm-slip ix-slip-b">
        <h3>{t('home.max.seasonTitle', { defaultValue: 'The season' })}</h3>
        <p suppressHydrationWarning>
          {season.daysToNext === 0
            ? t('home.max.seasonToday', { defaultValue: '{{season}}, and {{next}} falls today.', season: seasonName, next: nextName })
            : t('home.max.seasonLine', { defaultValue: '{{season}}, {{days}} days to {{next}}.', season: seasonName, days: season.daysToNext, next: nextName })}
          <Mark n={19} />
        </p>
      </Field>
      <Field seed={54} tone="cobalt" className="ix-alm-slip ix-slip-c">
        <h3>{t('home.max.daylightTitle', { defaultValue: 'Daylight in Göteborg' })}</h3>
        <p suppressHydrationWarning>
          {t('home.max.daylightLine', { defaultValue: '{{h}} h {{m}} min of daylight today.', h: hours, m: mins })}{' '}
          {change > 0
            ? t('home.max.daylightMore', { defaultValue: '{{n}} min more than yesterday.', n: change })
            : change < 0
              ? t('home.max.daylightLess', { defaultValue: '{{n}} min less than yesterday.', n: -change })
              : t('home.max.daylightSame', { defaultValue: 'The same as yesterday, to the minute.' })}
          <Mark n={20} />
        </p>
      </Field>
      <Field seed={55} tone="verm" className="ix-alm-slip ix-slip-d">
        <h3>{t('home.max.moonTitle', { defaultValue: 'The Moon' })}</h3>
        <p suppressHydrationWarning>
          {t('home.max.moonLine', { defaultValue: 'About {{lit}} per cent lit, {{phase}}. It is the rutabaga’s cousin, below.', lit: moon.lit, phase: moonName })}
          <Mark n={21} />
        </p>
      </Field>
      <Field seed={56} tone="paper" className="ix-alm-slip ix-slip-e ix-kalrot">
        <h3 lang="sv">{t('home.max.kalrotTitle', { defaultValue: 'Kålrot, in six dates' })}</h3>
        <p>
          {t('home.max.kalrotLede', {
            defaultValue:
              'Brassica napus, a cross of cabbage and turnip with 38 chromosomes. In Sweden it is kålrot and goes into rotmos, mashed with potato beside salted pork knuckle. In Finland it is the Christmas lanttulaatikko.',
          })}
          <Mark n={22} />
        </p>
        <ol className="ix-hist">
          {history.map(([y, line]) => (
            <li key={y}>
              <b>{y}</b> {line}
            </li>
          ))}
        </ol>
        <Cut pic={PICS.carved} className="ix-c-carved" seed={57} depth={2} sizes="140px" />
      </Field>
    </aside>
  );
}

// ── the premise ───────────────────────────────────────────────────────

function Premise({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rp-premise ix-premise" aria-labelledby="rp-premise">
      <Blob id="premise" seed={606} rough={0.28} spikes={0.06} className="ix-bg ix-bg-premise ix-stretch" register={register} />
      <Cut pic={PICS.section} className="ix-c-section" seed={61} depth={2} sizes="(min-width: 900px) 24vw, 50vw" />
      <Cut pic={PICS.insects} className="ix-c-insects" seed={62} depth={5} sizes="(min-width: 900px) 34vw, 80vw" />
      <Cut pic={PICS.market} className="ix-c-market" seed={63} depth={4} sizes="(min-width: 900px) 22vw, 50vw" />
      <Field seed={64} tone="cobalt" className="ix-poster-field">
        <h2 id="rp-premise" className="rp-poster ix-poster">
          {t('premise.title', { defaultValue: 'The hall bent steel for thirty-five years. Now it bends liquids.' })}
          <Mark n={8} />
        </h2>
      </Field>
      <div className="rp-story ix-story">
        <Field seed={65} tone="paper" className="ix-story-a">
          <p>
            {t('premise.body', {
              defaultValue:
                'When we took the foundry over, everyone told us to warm it up — something on the walls, carpet, a smaller light. We took the walls back to lime plaster instead, kept the board-formed concrete with the patches where the rebar cages sat, and hung twenty-four bulbs at nine per cent. Then we built a menu that could survive in here. Every course is set into a sphere: bound with alginate, dropped into a calcium bath, and held until it is bitten. It is the same trade as the one this building was built for — something liquid, given a shape it keeps until it is put under load.',
            })}
            <Mark n={9} />
          </p>
        </Field>
        <Field seed={66} tone="chart" className="ix-story-b">
          <p>
            {t('home.premise2', {
              defaultValue:
                'The Dutch painted their banquets so the lemon was always half peeled and the glass half drunk: a feast caught at the moment before it is gone. We serve it that way. Each sphere holds for about four minutes at the table before the skin starts to give, so the plate arrives, you are told what it is in one sentence, and then it is yours.',
            })}
            <Mark n={10} />
          </p>
        </Field>
      </div>
      <p className="rp-story-link ix-story-link">
        <RrLink to="/rebar-rutabaga/house" className="rp-textlink ix-link">
          {t('home.premiseCta', { defaultValue: 'The story of the house' })}
          <Squiggle seed={67} />
        </RrLink>
      </p>
    </section>
  );
}

// ── the rail ──────────────────────────────────────────────────────────

const SPHERE_TONES = ['chart', 'verm', 'pink', 'cobalt', 'chart', 'verm', 'pink', 'cobalt', 'chart'] as const;

function cousinLine(id: string, t: TFunction): string {
  switch (id) {
    case 'birch-caviar':
      return t('home.max.cousinBirch', { defaultValue: 'Mimas, 396 km across, is to Titan, 5,150 km, as this 2 mm pearl is to the 26 mm rye air. Both are 1 to 13.' });
    case 'rye-espuma':
      return t('home.max.cousinRye', { defaultValue: 'Pluto, 2,377 km, is to the Moon, 3,475 km, as the rye air is to the 38 mm rutabaga. Both are 0.684 to 1.' });
    case 'oyster-reverse':
      return t('home.max.cousinOyster', { defaultValue: 'Earth, 12,742 km, is to the Moon as the oyster is to the 6 mm marrow pearls. Both are 11 to 3.' });
    case 'rutabaga-400':
      return t('home.max.cousinRutabaga', { defaultValue: 'The Moon is to Europa, 3,122 km, as the rutabaga is to the 34 mm reindeer smoke, within half a per cent.' });
    case 'cod-nitro':
      return t('home.max.cousinCod', { defaultValue: 'Europa is to Triton, 2,705 km, as the cod is to the 26 mm rye air. Both are 15 to 13.' });
    case 'marrow-pearls':
      return t('home.max.cousinMarrow', { defaultValue: 'Io, 3,643 km, is to Charon, 1,212 km, as a marrow pearl is to a birch pearl. Both are 3 to 1.' });
    case 'reindeer-smoke':
      return t('home.max.cousinReindeer', { defaultValue: 'Titan is to Charon as the reindeer smoke is to the 8 mm gravel. Both are 17 to 4.' });
    case 'cloudberry-frozen':
      return t('home.max.cousinCloudberry', { defaultValue: 'Enceladus, 504 km, is to Mimas as the cloudberry is to the 22 mm oyster. Both are 14 to 11.' });
    default:
      return t('home.max.cousinGravel', { defaultValue: 'Uranus, 50,724 km, is to Jupiter, 139,822 km, as the gravel is to the oyster. Both are 4 to 11.' });
  }
}

function bodyName(b: Body, t: TFunction): string {
  switch (b) {
    case 'Mimas':
      return t('home.max.bodyMimas', { defaultValue: 'Mimas, a moon of Saturn' });
    case 'Pluto':
      return t('home.max.bodyPluto', { defaultValue: 'Pluto, a dwarf planet' });
    case 'Earth':
      return t('home.max.bodyEarth', { defaultValue: 'Earth' });
    case 'Moon':
      return t('home.max.bodyMoon', { defaultValue: 'The Moon, in false colour' });
    case 'Europa':
      return t('home.max.bodyEuropa', { defaultValue: 'Europa, a moon of Jupiter' });
    case 'Io':
      return t('home.max.bodyIo', { defaultValue: 'Io, a moon of Jupiter' });
    case 'Titan':
      return t('home.max.bodyTitan', { defaultValue: 'Titan, a moon of Saturn' });
    case 'Enceladus':
      return t('home.max.bodyEnceladus', { defaultValue: 'Enceladus, a moon of Saturn' });
    case 'Uranus':
      return t('home.max.bodyUranus', { defaultValue: 'Uranus' });
    default:
      return b;
  }
}

/** The crane rail: nine spheres hang from a trolley track, each on a cable as long as it is wide, at true size. */
function Rail({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [at, setAt] = useState(3);
  const beamTop = useMemo(() => wobbleLine({ seed: 71, x1: 0, y1: 6, x2: 1000, y2: 6, amp: 2.4, step: 8 }), []);
  const beamBottom = useMemo(() => wobbleLine({ seed: 72, x1: 0, y1: 18, x2: 1000, y2: 18, amp: 2, step: 8 }), []);
  const lattice = useMemo(() => {
    const r = rng(73);
    return Array.from({ length: 64 }, (_, i) => {
      const x = i * 15.6 + r() * 5;
      return wobbleLine({ seed: 740 + i, x1: x, y1: 18, x2: x + 6 + r() * 6, y2: 6, amp: 0.8 });
    }).join('');
  }, []);
  return (
    <section className="rp-rail ix-rail" aria-labelledby="rp-courses">
      <Lip seed={706} tone="cobalt" />
      <Blob id="rail-a" seed={707} rough={0.3} spikes={0.05} className="ix-bg ix-bg-rail ix-stretch" register={register} />
      <Cut pic={PICS.eyeRing} className="ix-c-seam ix-c-seam-rail" seed={705} depth={5} sizes="120px" />
      <Cut pic={PICS.stag} className="ix-c-stag" seed={75} depth={6} sizes="160px" />
      <Cut pic={PICS.slag} className="ix-c-slag" seed={76} depth={2} sizes="(min-width: 900px) 20vw, 40vw" />
      <Cut pic={PICS.ladybird} className="ix-c-railbird" seed={77} depth={4} sizes="(min-width: 900px) 16vw, 30vw" />
      <Field seed={77} tone="chart" as="header" className="rp-rail-head ix-rail-head">
        <p className="rp-kicker ix-kicker">{t('home.coursesKicker', { defaultValue: 'The bill of fare' })}</p>
        <h2 id="rp-courses" className="rp-rail-title ix-gloock">
          {t('home.coursesTitle', { defaultValue: 'Nine spheres, from two millimetres to thirty-eight.' })}
          <Mark n={11} />
        </h2>
        <p className="rp-rail-lede">
          {t('home.coursesLede', {
            defaultValue:
              'Each course is drawn at the size it arrives. The smallest is a birch-sap pearl you take three hundred of on one spoon; the largest is a single ravioli of 400-day rutabaga that holds until it reaches 62 °C.',
          })}
        </p>
        <p className="ix-rail-cousins">
          {t('home.max.cousinsLede', {
            defaultValue:
              'Under each sphere hangs a cousin from the solar system, chosen so that two bodies stand in the same proportion as two spheres.',
          })}
          <Mark n={12} />
        </p>
      </Field>
      <div className="rp-rail-scroll ix-rail-scroll" tabIndex={-1}>
        <div className="rp-rail-track ix-rail-track" style={{ ['--at' as string]: at }}>
          <div className="rp-rail-beam ix-beam" aria-hidden="true">
            <svg viewBox="0 0 1000 24" preserveAspectRatio="none" width="100%" height="24" focusable="false">
              <path d={beamTop} stroke="currentColor" strokeWidth="2.4" fill="none" />
              <path d={beamBottom} stroke="currentColor" strokeWidth="1.4" fill="none" />
              <path d={lattice} stroke="currentColor" strokeWidth="1" fill="none" opacity=".7" />
            </svg>
            <span className="rp-trolley ix-trolley">
              <svg viewBox="0 0 100 100" preserveAspectRatio="none" focusable="false">
                <path d={blobPath({ seed: 78, cx: 50, cy: 50, r: 46, roughness: 0.16, spikes: 0.05, aspect: 1 })} />
              </svg>
            </span>
          </div>
          <ol className="rp-rail-list ix-rail-list">
            {COURSES.map((c, i) => {
              const text = courseText(c.id, t);
              const size = Math.max(8, c.diameterMm * PX_PER_MM);
              const cousin = COUSINS[c.id];
              const pic = BODY_PIC[cousin.body];
              return (
                <li key={c.id} className={`rp-hang ix-hang ix-hang-${i}`} onMouseEnter={() => setAt(i)} onFocus={() => setAt(i)}>
                  <RrLink to={`/rebar-rutabaga/menu/${c.id}`} className="rp-hang-link ix-hang-link">
                    <span className="rp-cable ix-cable" style={{ blockSize: `${28 + size}px` }} aria-hidden="true">
                      <svg viewBox="0 0 4 100" preserveAspectRatio="none" focusable="false">
                        <path d={wobbleLine({ seed: 800 + i, x1: 2, y1: 0, x2: 2, y2: 100, amp: 1.2 })} />
                      </svg>
                    </span>
                    <span className={`rp-sphere ix-sphere ix-t-${SPHERE_TONES[i]}`} aria-hidden="true" style={{ inlineSize: size, blockSize: size }}>
                      <svg viewBox="0 0 100 100" focusable="false">
                        <path
                          className="ix-sphere-body"
                          data-morph={`sphere-${i}`}
                          ref={register(`sphere-${i}`, { seed: 900 + i, r: 50, rough: 0.16, spikes: 0.04, speed: 0.12 })}
                          d={blobPath({ seed: 900 + i, cx: 50, cy: 50, r: 50, roughness: 0.16, spikes: 0.04 })}
                        />
                        <path className="ix-sphere-shine" d={blobPath({ seed: 950 + i, cx: 34, cy: 30, r: 11, roughness: 0.3, spikes: 0.05 })} />
                      </svg>
                    </span>
                    <span className="ix-hang-label">
                      <span className="ix-hang-label-bg" aria-hidden="true" style={{ clipPath: jitterPolygonCss({ seed: 840 + i, tear: 3, perSide: 16 }) }} />
                      <span className="rp-hang-no">{String(c.no).padStart(2, '0')}</span>
                      <span className="rp-hang-name">{text.name}</span>
                      <span className="rp-hang-spec">
                        <bdi>
                          {t('site.course.mm', { defaultValue: '{{mm}} mm', mm: c.diameterMm })} ·{' '}
                          {t('site.course.temp', { defaultValue: '{{temp}} °C', temp: c.tempC })}
                        </bdi>
                      </span>
                    </span>
                  </RrLink>
                  <div className="ix-cousin">
                    {pic ? (
                      <span className="ix-cousin-pic" aria-hidden="true">
                        <img
                          src={`${DIR}/${pic}-180.webp`}
                          srcSet={`${DIR}/${pic}-180.webp 180w, ${DIR}/${pic}-360.webp 360w`}
                          sizes="120px"
                          width={360}
                          height={360}
                          alt=""
                          loading="lazy"
                          decoding="async"
                          suppressHydrationWarning
                          style={{ clipPath: polygonCss({ seed: 960 + i, roughness: 0.15, spikes: 0.04 }) }}
                        />
                      </span>
                    ) : null}
                    <p className="ix-cousin-name">
                      {bodyName(cousin.body, t)}
                      <span className="ix-cousin-km">
                        {' '}
                        <bdi>{t('home.max.km', { defaultValue: '{{km}} km', km: Math.round(BODY_KM[cousin.body]).toLocaleString('en') })}</bdi>
                      </span>
                    </p>
                    <p className="ix-cousin-line">{cousinLine(c.id, t)}</p>
                  </div>
                </li>
              );
            })}
          </ol>
        </div>
      </div>
    </section>
  );
}

// ── the figures ───────────────────────────────────────────────────────

function Figures({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const notes = [
    t('home.fig1963', { defaultValue: 'The year the hall was poured. The floor is the original slab.' }),
    t('home.figLight', { defaultValue: 'Twenty-four tungsten bulbs, dimmed to nine per cent of forty watts.' }),
    t('home.figCovers', { defaultValue: 'Covers a seating, and never one more. There is no bar to wait at.' }),
    t('home.figDays', { defaultValue: 'Days the signature rutabaga spends in salt before it is a sphere.' }),
  ];
  return (
    <section className="rp-figures ix-figures" aria-labelledby="rp-figures">
      <Blob id="figures" seed={1010} rough={0.26} spikes={0.07} speed={0.07} className="ix-bg ix-bg-figures ix-stretch" register={register} />
      <Lip seed={1009} tone="chart" />
      <Cut pic={PICS.navet} className="ix-c-seam ix-c-seam-figures" seed={1008} depth={5} sizes="120px" />
      <Cut pic={PICS.eyePlate} className="ix-c-eyeplate" seed={81} depth={3} sizes="(min-width: 900px) 40vw, 90vw" />
      <Cut pic={PICS.crystal} className="ix-c-crystal" seed={88} depth={5} sizes="120px" />
      <Cut pic={PICS.bessemer} className="ix-c-figsteel" seed={89} depth={2} sizes="(min-width: 900px) 24vw, 44vw" />
      <Field seed={82} tone="chart" className="ix-fig-kicker">
        <h2 id="rp-figures" className="rp-kicker ix-kicker">
          {t('home.figuresTitle', { defaultValue: 'The house in four figures' })}
        </h2>
      </Field>
      <Field seed={83} tone="verm" className="ix-sentence-field">
        <p className="rp-sentence ix-sentence">
          {t('home.sentPoured', { defaultValue: 'Poured in' })} <em>1963</em>
          <Mark n={1} />. {t('home.sentLit', { defaultValue: 'Lit at' })} <em>9&nbsp;%</em>
          <Mark n={2} />. <em>22</em>
          <Mark n={3} /> {t('home.sentCovers', { defaultValue: 'covers, never one more.' })} <em>400</em>
          <Mark n={4} /> {t('home.sentDays', { defaultValue: 'days in salt.' })}
        </p>
      </Field>
      <ol className="rp-notes ix-notes">
        {notes.map((n, i) => (
          <Field key={i} as="li" seed={84 + i} tone={(['paper', 'pink', 'cobalt', 'paper'] as const)[i]!} id={`rp-note-${i + 1}`} className={`ix-note ix-note-${i}`}>
            <span className="ix-note-n" aria-hidden="true">
              {i + 1}
            </span>{' '}
            {n}
          </Field>
        ))}
      </ol>
    </section>
  );
}

// ── the doors ─────────────────────────────────────────────────────────

function Doors({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const doors = [
    {
      to: '/rebar-rutabaga/rooms' as const,
      title: t('home.doorRooms', { defaultValue: 'The rooms' }),
      body: t('home.doorRoomsBody', {
        defaultValue: 'A working weighbridge at the door, a hall thirty-one metres long, the calcium bath behind glass, and a private room hung with the foundry’s bending templates.',
      }),
      note: 13,
      pic: PICS.market,
      tone: 'pink',
    },
    {
      to: '/rebar-rutabaga/kitchen' as const,
      title: t('home.doorKitchen', { defaultValue: 'The kitchen' }),
      body: t('home.doorKitchenBody', {
        defaultValue: 'Nine cooks for twenty-two guests, six ways to set a liquid, and eleven producers within a day’s drive, plus one family in Norrbotten who will not say where the cloudberries grow.',
      }),
      note: 14,
      pic: PICS.screen,
      tone: 'chart',
    },
    {
      to: '/rebar-rutabaga/cellar' as const,
      title: t('home.doorCellar', { defaultValue: 'The cellar' }),
      body: t('home.doorCellarBody', {
        defaultValue: 'Eight pours for nine courses (the first needs nothing), a juice pairing pressed that afternoon, and 1,400 bottles in the old oil store at eleven degrees.',
      }),
      note: 15,
      pic: PICS.slag,
      tone: 'verm',
    },
  ];
  return (
    <section className="rp-doors ix-doors" aria-labelledby="rp-doors">
      <Blob id="doors" seed={1111} rough={0.3} spikes={0.05} className="ix-bg ix-bg-doors ix-stretch" register={register} />
      <Lip seed={1110} tone="ox" />
      <Cut pic={PICS.carved} className="ix-c-seam ix-c-seam-doors" seed={1113} depth={5} sizes="140px" />
      <Cut pic={PICS.eyePlate} className="ix-c-doorsteel" seed={1114} depth={2} sizes="(min-width: 900px) 15vw, 30vw" />
      <Cut pic={PICS.insects} className="ix-c-doorbugs" seed={1112} depth={3} sizes="(min-width: 900px) 30vw, 60vw" />
      <Field seed={91} tone="cobalt" className="ix-doors-head">
        <h2 id="rp-doors" className="rp-kicker ix-wet ix-doors-title">
          {t('home.doorsTitle', { defaultValue: 'Three doors off the hall.' })}
        </h2>
      </Field>
      <ul className="ix-door-list">
        {doors.map((d, i) => (
          <li key={d.to} className={`ix-door-li ix-door-li-${i}`}>
            <Blob id={`door-${i}`} seed={1200 + i} r={46} rough={0.18} spikes={0.04} speed={0.06} className={`ix-door-shape ix-t-${d.tone} ix-stretch`} register={register} />
            <Cut pic={d.pic} className={`ix-c-door ix-c-door-${i}`} seed={1300 + i} depth={(i + 2) as 2 | 3 | 4} sizes="(min-width: 900px) 18vw, 40vw" />
            <Link to={d.to} className={`rp-door ix-door ix-t-${d.tone}`}>
              <span className="rp-door-name">{d.title}</span>
              <span className="rp-door-body">{d.body}</span>
              <span className="rp-door-go">{t('home.doorMore', { defaultValue: 'Go in' })} →</span>
            </Link>
            <span className="ix-door-note">
              <Mark n={d.note} />
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}

// ── the footnotes and the catalogue ───────────────────────────────────

function Footnotes({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const notes: [number, string][] = [
    [5, t('home.max.note5', { defaultValue: 'Two stars. The first came in 2023, the second in 2025, and the inspector’s only note was about the chairs.' })],
    [6, t('home.max.note6', { defaultValue: 'Wednesday to Saturday, doors at 17:15 and 20:30. Tuesdays the hall is booked for private dining; on Sunday and Monday it is dark. Closed all July, the week of midsummer and 22 December to 7 January.' })],
    [7, t('home.max.note7', { defaultValue: 'The menu is 1,450 kronor a guest. The wine pairing is 950 more and the juice pairing 650.' })],
    [8, t('home.max.note8', { defaultValue: 'The foundry cut and bent reinforcing bar from 1963 to 1998, thirty-five years, then stood empty for twenty-one before it opened as a dining room in 2021.' })],
    [9, t('home.max.note9', { defaultValue: 'Spherification was documented by Unilever in the 1950s and taken into modern kitchens by Ferran and Albert Adrià’s team at El Bulli.' })],
    [10, t('home.max.note10', { defaultValue: 'In direct spherification the skin keeps thickening inward until the whole ball is jelly, which is why a sphere is eaten at once. Reverse spheres keep for hours.' })],
    [11, t('home.max.note11', { defaultValue: 'Diameters as served, across the sphere. The rail draws them at 3.78 screen pixels to the millimetre, the 96 dpi reference pixel, so on most screens they are life size.' })],
    [12, t('home.max.note12', { defaultValue: 'Sizes of the bodies are mean diameters, twice the mean radius in NASA JPL’s tables of planets and satellites. Every pair agrees with its two spheres to within half a per cent. The pictures are not to scale with one another.' })],
    [13, t('home.max.note13', { defaultValue: 'The hall measures thirty-one by fourteen metres under one crane rail, which carries nothing now.' })],
    [14, t('home.max.note14', { defaultValue: 'Nine cooks for twenty-two guests is a cook for every two and a half chairs.' })],
    [15, t('home.max.note15', { defaultValue: 'The oil store sits below the hall floor, where the foundry kept the oil for its bending machines.' })],
    [16, t('home.max.note16', { defaultValue: 'Seatings at 17:30 and 20:45, each two hours and fifty minutes at the table.' })],
    [17, t('home.max.note17', { defaultValue: 'So tables for March open on 1 January at 09:00 Stockholm time, and tables for April on 1 February.' })],
    [18, t('home.max.note18', { defaultValue: 'Every picture on this page is in the public domain or is NASA media. Each is listed below with its maker and its museum.' })],
    [19, t('home.max.note19', { defaultValue: 'Astronomical seasons, from the instants of the equinoxes and solstices by Jean Meeus’s formulas in Astronomical Algorithms, to within the hour.' })],
    [20, t('home.max.note20', { defaultValue: 'Sunrise to sunset at Gustaf Adolfs torg, by the solar position method the US NOAA publishes, with the sun’s upper edge and refraction counted.' })],
    [21, t('home.max.note21', { defaultValue: 'The Moon’s mean age since the new moon of 6 January 2000, over a mean month of 29.53 days. The real Moon can run half a day either side.' })],
    [22, t('home.max.note22', { defaultValue: 'From Wikipedia’s articles Rutabaga and Kålrot, and Merriam-Webster for the first English use. The cross of cabbage and turnip is the Triangle of U, published by Woo Jang-choon in 1935.' })],
  ];
  // a seeded scatter: each note its own width, tilt and drop, so the notes read as slips pinned up by hand
  const r = rng(1499);
  const shape = notes.map(() => ({
    '--fw': `${Math.round(24 + r() * 18)}%`,
    '--fr': `${((r() * 2 - 1) * 3.2).toFixed(2)}deg`,
    '--fy': `${Math.round(r() * 30)}px`,
    '--fx': `${Math.round(r() * 14)}%`,
  }));
  // pictures threaded between the slips, after these notes
  const threads: Record<number, { pic: Pic; seed: number; depth: 1 | 2 | 3 | 4 | 5 | 6 }> = {
    7: { pic: PICS.eyeRing, seed: 1431, depth: 5 },
    10: { pic: PICS.carved, seed: 1432, depth: 3 },
    14: { pic: PICS.navet, seed: 1433, depth: 6 },
    18: { pic: PICS.ladybird, seed: 1434, depth: 4 },
    21: { pic: PICS.stag, seed: 1435, depth: 5 },
  };
  return (
    <section className="ix-footnotes" aria-labelledby="ix-footnotes-title">
      <Lip seed={1400} tone="cobalt" />
      <Blob id="fn-a" seed={1404} rough={0.3} spikes={0.07} speed={0.06} className="ix-bg ix-bg-fn-a ix-stretch" register={register} />
      <Blob id="fn-b" seed={1405} rough={0.34} spikes={0.08} speed={0.09} className="ix-bg ix-bg-fn-b ix-stretch" register={register} />
      <Blob id="fn-c" seed={1406} rough={0.28} spikes={0.06} speed={0.05} className="ix-bg ix-bg-fn-c ix-stretch" register={register} />
      <Cut pic={PICS.octopus} className="ix-c-octopus" seed={1402} depth={2} sizes="(min-width: 900px) 22vw, 44vw" rough={0.2} />
      <Cut pic={PICS.nautilus} className="ix-c-nautilus" seed={1403} depth={4} sizes="160px" />
      <Cut pic={PICS.slag} className="ix-c-fnslag" seed={1407} depth={1} sizes="(min-width: 900px) 26vw, 60vw" />
      <Cut pic={PICS.screen} className="ix-c-fnscreen" seed={1408} depth={2} sizes="(min-width: 900px) 34vw, 80vw" />
      <Field seed={1401} tone="chart" className="ix-fn-head">
        <h2 id="ix-footnotes-title" className="ix-wet">
          {t('home.max.notesTitle', { defaultValue: 'Notes on every figure' })}
        </h2>
      </Field>
      <ol className="ix-fn-list">
        {notes.map(([n, text], i) => {
          const thread = threads[n];
          return [
            <Field key={n} as="li" id={`rp-note-${n}`} seed={1410 + n} tone={(['paper', 'pink', 'paper', 'cobalt', 'paper', 'verm'] as const)[i % 6]!} className="ix-fn" style={shape[i] as CSSProperties}>
              <span className="ix-note-n">{n}</span> {text}
            </Field>,
            thread ? (
              <li key={`p${n}`} className="ix-fn-pic" aria-hidden="true">
                <Cut pic={thread.pic} className="ix-cut-flow" seed={thread.seed} depth={thread.depth} sizes="160px" />
              </li>
            ) : null,
          ];
        })}
      </ol>
      <Catalogue />
    </section>
  );
}

function Catalogue() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const at = (p: Pic) => ({ src: srcOf(p, p.widths[0]!), w: p.w, h: p.h, cut: 'cut' in p && p.cut === true });
  const items: [ReturnType<typeof at>, string][] = [
    [at(PICS.wave), t('home.max.picWave', { defaultValue: 'Katsushika Hokusai, Under the Wave off Kanagawa, woodblock print, about 1830 to 1832. The Metropolitan Museum of Art.' })],
    [at(PICS.bessemer), t('home.max.picBessemer', { defaultValue: 'Alfred T. Palmer, a Bessemer converter blowing iron into steel, Republic Steel, Youngstown, Ohio, November 1941. Library of Congress.' })],
    [at(PICS.slag), t('home.max.picSlag', { defaultValue: 'Alfred T. Palmer, slag run off an open-hearth furnace, Republic Steel, Youngstown. Library of Congress.' })],
    [at(PICS.navet), t('home.max.picNavet', { defaultValue: 'Adolphe Millot, navet jaune, the yellow turnip, from the Larousse pour tous. Wikimedia Commons.' })],
    [at(PICS.eyeRing), t('home.max.picEyeRing', { defaultValue: 'A lover’s eye, a British eye miniature painted on ivory. The Metropolitan Museum of Art.' })],
    [at(PICS.eyePlate), t('home.max.picEyePlate', { defaultValue: 'Johann Georg Heck, plate 131 of the Iconographic Encyclopaedia, the anatomy of the eye. Wikimedia Commons.' })],
    [at(PICS.ladybird), t('home.max.picLadybird', { defaultValue: 'House of Fabergé, workmaster Mikhail Perkhin, ladybird pillbox in gold, enamel and diamonds, St Petersburg, 1896 to 1903. Cleveland Museum of Art.' })],
    [at(PICS.stag), t('home.max.picStag', { defaultValue: 'Pierre Joseph Redouté, A Stag Beetle, watercolour on vellum. The Metropolitan Museum of Art.' })],
    [at(PICS.carved), t('home.max.picCarved', { defaultValue: 'Cabbage and Beetle, carved wood, China, Qing dynasty, mid-1700s. Cleveland Museum of Art.' })],
    [at(PICS.section), t('home.max.picSection', { defaultValue: 'Cross section of a red cabbage with a beetle and a caterpillar, from a French florilegium of 1608. Cleveland Museum of Art.' })],
    [at(PICS.insects), t('home.max.picInsects', { defaultValue: 'Johannes Bronckhorst, Studies of Insects, watercolour, the Netherlands, about 1665 to 1727. Cleveland Museum of Art.' })],
    [at(PICS.market), t('home.max.picMarket', { defaultValue: 'Keystone View Company, The central market at Gothenburg, Sweden, stereograph, 1906. Library of Congress.' })],
    [at(PICS.screen), t('home.max.picScreen', { defaultValue: 'Flowering Plants and Vegetables of the Four Seasons, a pair of six-panel screens, Japan, early 1700s. The Metropolitan Museum of Art.' })],
    [at(PICS.nautilus), t('home.max.picNautilus', { defaultValue: 'Franchi and Son, a nautilus shell in gilt mounts, 1800s, after an original of the early 1600s. The Metropolitan Museum of Art.' })],
    [at(PICS.octopus), t('home.max.picOctopus', { defaultValue: 'Red-figure fish plate with octopi, mullet and bream, Paestum, South Italy, about 340 to 330 BCE. Cleveland Museum of Art.' })],
    [at(PICS.crystal), t('home.max.picCrystal', { defaultValue: 'Mounted rock crystal in gold with almandine, Byzantium, 500s to 600s. Cleveland Museum of Art.' })],
    [{ src: `${DIR}/io-180.webp`, w: 180, h: 180, cut: false }, t('home.max.picPlanets', { defaultValue: 'Mimas and Titan by Cassini, Enceladus and Uranus by Voyager 2, Pluto by New Horizons, Earth by the EPIC camera on DSCOVR, and the Moon, Europa and Io by Galileo. NASA.' })],
    [{ src: '/images/rebar-rutabaga/hall-1600.webp', w: 1600, h: 900, cut: false }, t('home.max.picHall', { defaultValue: 'The hall, a fabrication hall with an overhead crane, standing in for ours.' })],
  ];
  const r = rng(1599);
  const tones = ['paper', 'pink', 'chart', 'paper', 'verm', 'cobalt'] as const;
  return (
    <div className="ix-cat">
      <Field seed={1501} tone="cobalt" className="ix-cat-head">
        <h3 className="ix-gloock">{t('home.max.catTitle', { defaultValue: 'The cabinet, item by item' })}</h3>
        <p>{t('home.max.catLede', { defaultValue: 'Colours are ours. The pictures were recoloured, cut out and torn for this page.' })}</p>
      </Field>
      <ul className="ix-cat-list">
        {items.map(([pic, text], i) => {
          const style = {
            '--cw': `${Math.round(26 + r() * 20)}%`,
            '--cr': `${((r() * 2 - 1) * 2.6).toFixed(2)}deg`,
            '--cy': `${Math.round(r() * 24)}px`,
            '--tw': `${Math.round(56 + r() * 40)}px`,
          } as CSSProperties;
          return (
            <Field key={i} as="li" seed={1510 + i} tone={tones[i % tones.length]!} className={`ix-cat-item${i % 2 ? ' ix-cat-flip' : ''}`} style={style}>
              <Thumb src={pic.src} w={pic.w} h={pic.h} cut={pic.cut} seed={1530 + i} />
              <span className="ix-cat-text">{text}</span>
            </Field>
          );
        })}
      </ul>
    </div>
  );
}

// ── the close ─────────────────────────────────────────────────────────

function Close({ register }: { register: Register }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rp-close ix-close" aria-labelledby="rp-close">
      <Blob id="close" seed={1616} rough={0.3} spikes={0.07} speed={0.08} className="ix-bg ix-bg-close ix-stretch" register={register} />
      <Lip seed={1615} tone="pink" />
      <Cut pic={PICS.stag} className="ix-c-seam ix-c-seam-close" seed={1614} depth={5} sizes="140px" />
      <Cut pic={PICS.market} className="ix-c-closemarket" seed={1613} depth={3} sizes="(min-width: 900px) 19vw, 40vw" />
      <Cut pic={PICS.wave} className="ix-c-wave2" seed={1617} depth={1} sizes="(min-width: 900px) 50vw, 100vw" rough={0.26} />
      <Letters seed={1618} className="ix-letters ix-letters-close" />
      <Field seed={1619} tone="chart" className="ix-close-field">
        <p id="rp-close" className="rp-close-line ix-gloock">
          {t('home.closingLine', { defaultValue: 'Two seatings a night. Twenty-two chairs. The candle is already lit.' })}
          <Mark n={16} />
        </p>
        <p className="rp-close-body">
          {t('home.closingBody', { defaultValue: 'Bookings open on the first of each month at 09:00 CET, for the month after next.' })}
          <Mark n={17} />
        </p>
        <Link to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid ix-btn">
          <span className="ix-btn-bg" aria-hidden="true" style={{ clipPath: polygonCss({ seed: 1620, roughness: 0.15, spikes: 0.04 }) }} />
          <span className="ix-btn-label">{t('site.closing.reserve', { defaultValue: 'Take a table' })}</span>
        </Link>
        <p className="ix-pics-note">
          {t('home.max.picsNote', { defaultValue: 'About the pictures' })}
          <Mark n={18} />
        </p>
      </Field>
    </section>
  );
}

export function HomePage() {
  const root = useRef<HTMLDivElement>(null);
  const { register } = useCabinetMotion(root);
  return (
    <div ref={root} className="rp-page rp-p-index ix">
      <Scene register={register} />
      <Ticker />
      <div className="ix-spread">
        <Lip seed={512} tone="verm" />
        <Premise register={register} />
        <Almanac register={register} />
      </div>
      <Rail register={register} />
      <Figures register={register} />
      <Doors register={register} />
      <Close register={register} />
      <Footnotes register={register} />
    </div>
  );
}
