/**
 * The banquet site's own error and not-found pages (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Error and not-found"): the pearl has rolled off the end of the bar into a pinball machine. A lumpy pearl bounces
 * through a playfield of wobbling bumpers and cut-outs from unrelated worlds (marbles and paperweights, comets and
 * nebulae, Haeckel's sea creatures, a bismuth crystal, a nautilus cup, a scarab, a runaway elephant), while the message
 * and the way out sit on their own flat field. Below it, every page of the house with a line on each, so a lost guest
 * can go anywhere, and the notes and captions of the machine.
 *
 * Faces: Bungee Spice (the shout and the wave), Rubik Puddles (the notes' head), Rubik Maze (the machine's score and
 * its tilt), the house's Bagel filled with the 1782 fireworks (the list's head); every line a reader parses is Alegreya,
 * or the house's mono on the index card. Palette: the loudest on the site, scoped to `.rps` in pages/rr-status.css.
 *
 * Server HTML is the still composition: the pearl rests on the left flipper. Scripts add the bouncing, played ahead a
 * segment at a time and shown by compositor animations (motion/pinball.ts), so the main thread does nothing while it
 * plays; the pearl's outline boils only on the full tier, drawn by the boil worker where the browser can.
 *
 * "Try again" reloads the route before resetting the boundary: a loader error stays on the match, so a bare reset
 * would only re-throw it.
 */
import { useCallback, useEffect, useRef } from 'react';
import { preload } from 'react-dom';
import type { CSSProperties, ReactNode } from 'react';
import { Link, useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { reportClientError } from '@/lib/client-errors';
import { orFallback } from '@/lib/errors/settle';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import {
  arrowPath,
  blobPath,
  rng,
  splatCss,
  starburstCss,
  tapeCss,
  tornRectPath,
  wobbleLine,
} from '@/lib/rebar-rutabaga/organic';
import { Mark, useRebarPages } from './Chrome';
import { CHROME_PICS, type ChromePic } from './chrome-pics';
import { STATUS_PICS, type StatusPic } from './status-pics';
import { useLiveLoop, useMotionTier } from './motion/useLiveLoop';
import { BoilContext, useBoil, useBoilItem, useBoilWorker } from './motion/useBoil';
import { BoilPatch } from './motion/BoilPatch';
import { boilMargin, type BoilSpec } from './motion/boil-geometry';
import {
  FLIP_DEG,
  PEARL_R,
  PIN_H,
  PIN_REST,
  PIN_W,
  SCORE_DIGITS,
  pearlTranslate,
  pinStart,
  pinballKeyframes,
  playPinball,
} from './motion/pinball';
import spiceLatin from '@/app/fonts/vendor/@fontsource/bungee-spice/files/bungee-spice-latin-400-normal.woff2?url';
import mazeLatin from '@/app/fonts/vendor/@fontsource/rubik-maze/files/rubik-maze-latin-400-normal.woff2?url';
import puddlesLatin from '@/app/fonts/vendor/@fontsource/rubik-puddles/files/rubik-puddles-latin-400-normal.woff2?url';

const PIC = '/rebar-rutabaga/collage/status';
const CHROME_PIC = '/rebar-rutabaga/collage/chrome';

/* ── the playfield, in a 1000 x 640 box ────────────────────────────────── */

const W = PIN_W;
const H = PIN_H;

interface Bumper {
  x: number;
  y: number;
  r: number;
  seed: number;
  ink: string;
}

const BUMPERS: readonly Bumper[] = [
  { x: 250, y: 190, r: 52, seed: 2101, ink: 'var(--rps-pink)' },
  { x: 480, y: 130, r: 44, seed: 2102, ink: 'var(--rps-lime)' },
  { x: 720, y: 210, r: 58, seed: 2103, ink: 'var(--rps-orange)' },
  { x: 380, y: 340, r: 38, seed: 2104, ink: 'var(--rps-lemon)' },
  { x: 610, y: 370, r: 46, seed: 2105, ink: 'var(--rps-cyan)' },
  { x: 860, y: 400, r: 34, seed: 2106, ink: 'var(--rps-pink)' },
  { x: 140, y: 420, r: 32, seed: 2107, ink: 'var(--rps-lime)' },
];

const BUMPER_PATHS = BUMPERS.map((b) =>
  blobPath({ seed: b.seed, cx: b.x, cy: b.y, r: b.r, roughness: 0.2, spikes: 0.07, points: 110 }),
);
const BUMPER_RINGS = BUMPERS.map((b) =>
  blobPath({ seed: b.seed + 50, cx: b.x, cy: b.y, r: b.r * 1.32, roughness: 0.28, spikes: 0.12, points: 120 }),
);

/** The flippers: long lumps pinned at their pivots. */
const FLIP_L = blobPath({ seed: 2201, cx: 0, cy: 0, r: 26, aspect: 3.1, roughness: 0.09, spikes: 0.03, points: 100 });
const FLIP_R = blobPath({ seed: 2202, cx: 0, cy: 0, r: 26, aspect: 3.1, roughness: 0.09, spikes: 0.03, points: 100 });
const FLIP = { l: { x: 330, y: 570 }, r: { x: 670, y: 570 } } as const;
const FLIP_DOWN = { l: `rotate(${FLIP_DEG.l.down})`, r: `rotate(${FLIP_DEG.r.down})` } as const;

/** The guide rails and the starburst of lanes, every one a wobbling stroke. */
const RAILS = [
  wobbleLine({ seed: 2301, x1: 30, y1: 470, x2: 300, y2: 590, amp: 24 }),
  wobbleLine({ seed: 2302, x1: 970, y1: 470, x2: 700, y2: 590, amp: 24 }),
  wobbleLine({ seed: 2303, x1: 60, y1: 40, x2: 40, y2: 460, amp: 30 }),
  wobbleLine({ seed: 2304, x1: 940, y1: 40, x2: 960, y2: 460, amp: 30 }),
].join('');
const LANES = Array.from({ length: 11 }, (_, i) => {
  const a = (i / 11) * Math.PI * 2 + 0.2;
  return wobbleLine({
    seed: 2400 + i,
    x1: 500 + Math.cos(a) * 40,
    y1: 270 + Math.sin(a) * 40,
    x2: 500 + Math.cos(a) * (150 + (i % 3) * 40),
    y2: 270 + Math.sin(a) * (110 + (i % 4) * 30),
    amp: 14,
  });
}).join('');

const BACKBOARD = blobPath({
  seed: 2501,
  cx: W / 2,
  cy: H / 2,
  r: 330,
  aspect: 1.5,
  roughness: 0.12,
  spikes: 0.025,
  points: 180,
});

const pearlPath = (t: number) =>
  blobPath({ seed: 2601, cx: 0, cy: 0, r: PEARL_R, roughness: 0.3, spikes: 0.09, points: 96, t });
const PEARL_STILL = pearlPath(0);
const PEARL_SHINE = blobPath({ seed: 2602, cx: -5, cy: -6, r: 5, roughness: 0.2, spikes: 0.04, points: 96 });

/* ── the pictures ─────────────────────────────────────────────────────── */

/** In the machine: placed by class in rr-status.css. */
const MACHINE: readonly StatusPic[] = [
  'crab-herschel',
  'comet-orbit',
  'paperweight',
  'marbles-macro',
  'bismuth',
  'nautilus',
  'dog',
  'bell',
  'insect-bell',
  'comet-hubble',
  'spyroidea',
  'scarab',
  'medusa',
];
/** Beside the notes. */
const NOTES: readonly StatusPic[] = ['pinball-1941', 'marbles-card', 'fireworks', 'elephant', 'marble-hand'];
/** One picture on each door, from as many worlds as there are doors. */
const DOOR_PICS: readonly StatusPic[] = [
  'billiards',
  'magic-lantern',
  'octopus',
  'juggler',
  'crazy-quilt',
  'saturn',
  'agate-head',
  'circuit-quilt',
  'jupiter-pole',
];

function Cut({
  name,
  className,
  eager = false,
  sizes = '220px',
}: {
  name: StatusPic;
  className?: string;
  eager?: boolean;
  sizes?: string;
}) {
  const [w, h, big] = STATUS_PICS[name];
  return (
    <span className={`rps-pic rps-pic-${name} ${className ?? ''}`.trim()} aria-hidden="true">
      <img
        src={`${PIC}/${name}-${w}.webp`}
        srcSet={`${PIC}/${name}-${w}.webp ${w}w, ${PIC}/${name}-${big}.webp ${big}w`}
        sizes={sizes}
        width={w}
        height={h}
        alt=""
        loading={eager ? undefined : 'lazy'}
        decoding="async"
        suppressHydrationWarning
      />
    </span>
  );
}

/** A loose picture over a seam or an edge: never over words, never in the way of the pointer. */
const Pin = ({ name, className }: { name: StatusPic; className: string }) => (
  <Cut name={name} className={`rps-pin ${className}`} sizes="(max-width: 640px) 90px, 160px" />
);

/** A sheet of paper behind a slip of text, from the nav and footer's papers, multiplied over a light sheet. */
function Paper({ name }: { name: ChromePic | 'paper-butterfly-wide' }) {
  const [w, h, big] = name === 'paper-butterfly-wide' ? STATUS_PICS[name] : CHROME_PICS[name];
  const dir = name === 'paper-butterfly-wide' ? PIC : CHROME_PIC;
  return (
    <span className="rps-paper" aria-hidden="true">
      <img
        src={`${dir}/${name}-${w}.webp`}
        srcSet={`${dir}/${name}-${w}.webp ${w}w, ${dir}/${name}-${big}.webp ${big}w`}
        sizes="(max-width: 640px) 90vw, 480px"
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

/** A large toned picture behind a whole band of the page, torn at its edges. */
const Back = ({ name, className, eager = false }: { name: StatusPic; className: string; eager?: boolean }) => (
  <Cut name={name} className={`rps-back ${className}`} eager={eager} sizes="(max-width: 640px) 100vw, 1280px" />
);

/** A line set word by word, every word cut from a different page (the ransom note). */
function Ransom({ text }: { text: string }) {
  const words = text.split(/\s+/).filter(Boolean);
  return (
    <>
      {words.map((w, i) => (
        <span key={i}>
          <span className={`rps-rw rps-rw-${i % 6}`}>{w}</span>{' '}
        </span>
      ))}
    </>
  );
}

/** The wave the "Also in the machine" heading rides, and the stamp, tag and note outlines. */
const WAVE = (() => {
  const r = rng(2701);
  let d = 'M 10 80';
  for (let x = 16; x <= 590; x += 6) d += ` L ${x} ${(80 - Math.sin(x / 70) * 34 + (r() - 0.5) * 3).toFixed(1)}`;
  return d;
})();
const STAMP_OUT = tornRectPath({ seed: 2702, w: 400, h: 150, tear: 6, perSide: 30 });
const STAMP_IN = tornRectPath({ seed: 2703, w: 380, h: 130, tear: 5, perSide: 30 });
const NOTE_ARROW = arrowPath({ seed: 2704, x1: 90, y1: 70, x2: 14, y2: 12, w: 5 });
const CARD_RULE = wobbleLine({ seed: 2705, x1: 4, y1: 0, x2: 4, y2: 300, amp: 2 });
const BURST = starburstCss({ seed: 2706, rays: 18, inner: 0.72, jitter: 0.2 });
const SPLAT = splatCss({ seed: 2707, fingers: 9 });
const TAG_EYE = blobPath({ seed: 2711, cx: 10, cy: 10, r: 7, roughness: 0.16, spikes: 0.04, points: 60 });
const TAPE = [tapeCss({ seed: 2708 }), tapeCss({ seed: 2709 }), tapeCss({ seed: 2710 })];

/* ── the machine ──────────────────────────────────────────────────────── */

/** The pearl's boiling outline for the boil worker, in its 100-unit box (twice the pearl's 50-unit box). */
const PEARL_SHAPE = { seed: 2601, r: PEARL_R * 2, rough: 0.3, spikes: 0.09, speed: 1.4, points: 96 };
const PEARL_SHINE_BOX = blobPath({ seed: 2602, cx: 40, cy: 38, r: 10, roughness: 0.2, spikes: 0.04, points: 96 });

function pearlSpec(svg: SVGSVGElement): BoilSpec | null {
  const body = svg.querySelector('path:not(.rps-pearl-shine)');
  const shine = svg.querySelector('.rps-pearl-shine');
  if (!body || !shine) return null;
  const bs = getComputedStyle(body);
  const stroke = (parseFloat(bs.strokeWidth) || 0) * 2;
  return {
    shape: PEARL_SHAPE,
    margin: boilMargin(PEARL_SHAPE, stroke),
    fill: bs.fill,
    fps: 30,
    stroke: { color: bs.stroke, px: stroke, user: true },
    extras: [{ d: PEARL_SHINE_BOX, fill: getComputedStyle(shine).fill, alpha: 1 }],
  };
}

const BUMPER_GEO = BUMPERS.map(({ x, y, r }) => ({ x, y, r }));
const DIGIT_GLYPHS = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
/** Seconds of play worked out at a time. */
const SEGMENT = 30;

function Machine() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const root = useRef<HTMLDivElement>(null);
  const idle = useRef<HTMLDivElement>(null);
  const pearl = useRef<HTMLSpanElement>(null);
  const pearlSvg = useRef<SVGSVGElement>(null);
  const pearlBody = useRef<SVGPathElement>(null);
  const flipL = useRef<SVGGElement>(null);
  const flipR = useRef<SVGGElement>(null);
  const bumpers = useRef<(SVGGElement | null)[]>([]);
  const digits = useRef<(HTMLSpanElement | null)[]>([]);
  const tier = useMotionTier();
  // The pearl's outline boils (full tier): drawn by the page's boil worker where the browser can, else on the main thread.
  const boil = useBoil();
  const boilBox = useRef<HTMLSpanElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  useBoilItem(boil, boilBox, canvas, pearlSvg, pearlSpec);
  useLiveLoop(
    tier === 'full' && !boil ? root : idle,
    (s) => {
      pearlBody.current?.setAttribute('d', pearlPath(s * 1.4));
    },
    { fps: 30, onStill: () => pearlBody.current?.setAttribute('d', PEARL_STILL) },
  );

  // The play itself (motion/pinball.ts): a segment of play worked out ahead, shown by compositor animations, and the
  // next one started as it ends. It pauses while the machine is out of sight: an animation off screen has nothing to
  // show, so Chrome runs it on the main thread, and these are SVG shapes, whose every restyle is a layout (measured:
  // 14 main frames a second with the machine scrolled away). Under Still the machine stands with the pearl at rest.
  useEffect(() => {
    const host = root.current;
    const p = pearl.current;
    const fl = flipL.current;
    const fr = flipR.current;
    if (tier === 'still' || !host || !p || !fl || !fr || typeof p.animate !== 'function') return;
    const st = pinStart();
    const work = () => pinballKeyframes(playPinball(st, BUMPER_GEO, SEGMENT));
    let ready: ReturnType<typeof work> | null = null;
    let cur: Animation[] = [];
    let seen = true;
    let done = false;
    let prep = 0;
    const start = () => {
      const kf = ready ?? work();
      ready = null;
      const opts: KeyframeAnimationOptions = { duration: SEGMENT * 1000, fill: 'forwards' };
      const anims = [p.animate(kf.pearl, opts), fl.animate(kf.flipL, opts), fr.animate(kf.flipR, opts)];
      kf.bumpers.forEach((k, i) => {
        const el = bumpers.current[i];
        if (el) anims.push(el.animate(k, opts));
      });
      kf.digits.forEach((k, j) => {
        const el = digits.current[j];
        if (el) anims.push(el.animate(k, opts));
      });
      for (const a of cur) a.cancel();
      cur = anims;
      if (!seen) for (const a of anims) a.pause();
      // the next segment is worked out well before it is needed, so the change-over does no more than start it
      prep = window.setTimeout(() => {
        ready ??= work();
      }, 2000);
      anims[0]!.finished.then(
        () => {
          if (!done && cur === anims) start();
        },
        // cancelled: the next segment or the page took over
        () => undefined,
      );
    };
    const io = new IntersectionObserver(
      (entries) => {
        seen = entries.some((e) => e.isIntersecting);
        for (const a of cur) {
          if (seen) a.play();
          else a.pause();
        }
      },
      { rootMargin: '120px' },
    );
    io.observe(host);
    start();
    return () => {
      done = true;
      io.disconnect();
      window.clearTimeout(prep);
      for (const a of cur) a.cancel();
    };
  }, [tier]);

  return (
    <div ref={root} className="rps-machine" aria-hidden="true">
      {/* Each moving layer is its own element, so the spin and the throb are composited and the still parts are
          never repainted for them. */}
      <svg className="rps-field" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="xMidYMid meet" focusable="false">
        <defs>
          <clipPath id="rps-backboard-clip">
            <path d={BACKBOARD} />
          </clipPath>
        </defs>
        <path className="rps-backboard" d={BACKBOARD} />
        {/* The bathers on the Sumida, faint under the playfield, so the machine's back is a picture, not a fill. */}
        <image
          className="rps-backboard-pic"
          href={`${PIC}/bg-sumida-1280.webp`}
          x="0"
          y="60"
          width={W}
          height="520"
          preserveAspectRatio="xMidYMid slice"
          clipPath="url(#rps-backboard-clip)"
        />
      </svg>
      <svg
        className="rps-field rps-lanes-spin"
        viewBox={`0 0 ${W} ${H}`}
        preserveAspectRatio="xMidYMid meet"
        focusable="false"
      >
        <path className="rps-lanes" d={LANES} />
      </svg>
      {BUMPERS.map((b, i) => {
        const R = b.r * 2;
        return (
          <svg
            key={b.seed}
            className="rps-ring"
            viewBox={`${b.x - R} ${b.y - R} ${2 * R} ${2 * R}`}
            focusable="false"
            style={
              {
                insetInlineStart: `${((b.x - R) / W) * 100}%`,
                insetBlockStart: `${((b.y - R) / H) * 100}%`,
                inlineSize: `${((2 * R) / W) * 100}%`,
                blockSize: `${((2 * R) / H) * 100}%`,
                ['--ink' as string]: b.ink,
              } as CSSProperties
            }
          >
            <path className="rps-bumper-ring" d={BUMPER_RINGS[i]} />
          </svg>
        );
      })}
      <svg className="rps-field" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="xMidYMid meet" focusable="false">
        <path className="rps-rails" d={RAILS} />
        {BUMPERS.map((b, i) => (
          <g
            key={b.seed}
            ref={(el) => {
              bumpers.current[i] = el;
            }}
            className="rps-bumper"
            style={{ ['--ink' as string]: b.ink, transformOrigin: `${b.x}px ${b.y}px` } as CSSProperties}
          >
            <path className="rps-bumper-body" d={BUMPER_PATHS[i]} />
          </g>
        ))}
        <g transform={`translate(${FLIP.l.x} ${FLIP.l.y})`}>
          <g ref={flipL} className="rps-flip rps-flip-l" transform={FLIP_DOWN.l}>
            <path d={FLIP_L} transform="translate(64 0)" />
          </g>
        </g>
        <g transform={`translate(${FLIP.r.x} ${FLIP.r.y})`}>
          <g ref={flipR} className="rps-flip rps-flip-r" transform={FLIP_DOWN.r}>
            <path d={FLIP_R} transform="translate(-64 0)" />
          </g>
        </g>
      </svg>
      {MACHINE.map((p, i) => (
        <Cut key={p} name={p} eager={i < 4} sizes="(max-width: 640px) 30vw, 200px" />
      ))}
      <div className="rps-field rps-top">
        <span ref={pearl} className="rps-pearl" style={{ transform: pearlTranslate(PIN_REST.x, PIN_REST.y) }}>
          <svg ref={pearlSvg} className="rps-pearl-svg" viewBox="-25 -25 50 50" focusable="false">
            <path ref={pearlBody} d={PEARL_STILL} />
            <path className="rps-pearl-shine" d={PEARL_SHINE} />
          </svg>
          {boil && (
            <span ref={boilBox} className="rr-boil rr-boil-fill">
              <canvas ref={canvas} />
            </span>
          )}
        </span>
      </div>
      <p className="rps-score">
        <span className="rps-score-k">{t('status.max.score', { defaultValue: 'Score' })}</span>{' '}
        {/* six strips of digits, each moved to its digit by the play's animations */}
        <span className="rps-digits" dir="ltr">
          {Array.from({ length: SCORE_DIGITS }, (_, j) => (
            <span key={j} className="rps-digit">
              <span
                ref={(el) => {
                  digits.current[j] = el;
                }}
                className="rps-digit-run"
              >
                {DIGIT_GLYPHS.map((c) => (
                  <span key={c}>{c}</span>
                ))}
              </span>
            </span>
          ))}
        </span>
      </p>
    </div>
  );
}

/* ── the pages ────────────────────────────────────────────────────────── */

/** The three faces are `font-display: optional`, so they are preloaded from the page that needs them (React hoists
 * the link into the head) rather than from the shell route, which would fetch them on every page. */
function usePreloadFaces() {
  for (const href of [spiceLatin, mazeLatin, puddlesLatin]) {
    preload(href, { as: 'font', type: 'font/woff2', crossOrigin: 'anonymous' });
  }
}

/** A button's lump: morphs in the page's boil worker where it can (motion/BoilPatch.tsx). */
function BtnField() {
  return <BoilPatch boil={useBoil()} className="rps-btn-field" boxClassName="rps-btn-box" />;
}

function Shared({
  title,
  line,
  actions,
  alert = false,
}: {
  title: string;
  line: string;
  actions: ReactNode;
  alert?: boolean;
}) {
  usePreloadFaces();
  const { t } = useTranslation('c-rebar-rutabaga');
  const pages = useRebarPages();
  const notes = [
    t('status.max.notePinball', { defaultValue: 'New York City banned pinball from the early 1940s until 1976.' }),
    t('status.max.noteComet', {
      defaultValue: 'Comet Hale–Bopp stayed visible to the naked eye for a record eighteen months.',
    }),
    t('status.max.notePearl', {
      defaultValue: 'The pearl on the bar outside is the house’s mark. It has never rolled off before.',
    }),
  ];
  const captions: Record<string, string> = {
    'crab-herschel': t('status.max.capCrab', {
      defaultValue: 'The Crab Nebula, as seen by Herschel and Hubble. NASA, ESA',
    }),
    'comet-orbit': t('status.max.capOrbit', {
      defaultValue: 'Comet Hale–Bopp photographed from the orbiter Columbia, 1997. NASA',
    }),
    paperweight: t('status.max.capPaperweight', { defaultValue: 'Paperweight, New England Glass Company, 1850–60' }),
    'marbles-macro': t('status.max.capMarbles', { defaultValue: 'Marbles, photographed by Glenda Green' }),
    bismuth: t('status.max.capBismuth', { defaultValue: 'A bismuth crystal, photographed by Micha L. Rieser' }),
    nautilus: t('status.max.capNautilus', { defaultValue: 'Nautilus Cup, Cornelis Jansz van der Burch, Delft' }),
    dog: t('status.max.capDog', { defaultValue: 'Dog-shaped Paperweight, Cleveland Museum of Art' }),
    bell: t('status.max.capBell', { defaultValue: 'Buddhist Ritual Bell, Cleveland Museum of Art' }),
    'insect-bell': t('status.max.capInsectBell', { defaultValue: 'Insect Bell Pendant, Cleveland Museum of Art' }),
    'comet-hubble': t('status.max.capHubble', {
      defaultValue: 'Comet Hale–Bopp seen by the Hubble Space Telescope, 1995 to 1996',
    }),
    spyroidea: t('status.max.capSpyroidea', { defaultValue: 'Spyroidea, from Kunstformen der Natur, Ernst Haeckel' }),
    scarab: t('status.max.capScarab', { defaultValue: 'Scarab with Papyrus and Beetle, Egypt, ca. 1550–1300 BCE' }),
    medusa: t('status.max.capMedusa', { defaultValue: 'Discomedusae, from Kunstformen der Natur, Ernst Haeckel' }),
    'pinball-1941': t('status.max.capPinball', {
      defaultValue: 'Pinball machine in the Catholic Sokol Club, Ambridge, Pennsylvania. John Vachon',
    }),
    'marbles-card': t('status.max.capCard', {
      defaultValue: 'Marbles, from the Terrors of America cards, W. Duke, Sons & Co., 1888–89',
    }),
    fireworks: t('status.max.capFireworks', { defaultValue: 'Fireworks at Ryōgoku Bridge, Utagawa Hiroshige, 1858' }),
    elephant: t('status.max.capElephant', {
      defaultValue: 'Rao Ram Singh I’s Elephant Gone Amok, Cleveland Museum of Art',
    }),
    'marble-hand': t('status.max.capHand', { defaultValue: 'A glass marble in a hand, photographed by Dewang Gupta' }),
  };

  const [note1, note2, note3] = notes;
  // one boil worker for the page (full tier): the pinball's pearl and the buttons' lumps
  const boil = useBoilWorker(useMotionTier());

  return (
    <BoilContext.Provider value={boil}>
    <section className="rrx-status rps">
      <div className="rps-stage">
        <div className="rps-backs" aria-hidden="true">
          <Back name="bg-carina" className="rps-back-carina" eager />
          <Back name="bg-aurora" className="rps-back-aurora" />
        </div>
        <Machine />
        <Pin name="leopard" className="rps-pin-leopard" />
        <Pin name="peep-show" className="rps-pin-peep" />
        <div className="rps-tilt" aria-hidden="true">
          <span>
            {t('status.max.tilt', {
              defaultValue: 'TILT · LOST BALL · EXTRA PEARL · TILT · LOST BALL · EXTRA PEARL ·',
            })}
          </span>
        </div>
        <div className="rps-message" role={alert ? 'alert' : undefined}>
          <Back name="bg-sumida" className="rps-message-back" eager />
          <Mark pearlX={44} />
          <h1>{title}</h1>
          <p>{line}</p>
          <div className="rps-actions">{actions}</div>
          <p className="rps-stamp">
            <svg className="rps-stamp-rim" viewBox="0 0 400 150" preserveAspectRatio="none" aria-hidden="true" focusable="false">
              <path d={STAMP_OUT} />
              <path d={STAMP_IN} transform="translate(10 10)" />
            </svg>
            <span>{t('status.max.stamp', { defaultValue: 'Free play' })}</span>
          </p>
          <Pin name="coin-zeus" className="rps-pin-zeus" />
          <Pin name="dice-beaker" className="rps-pin-beaker" />
        </div>
      </div>

      <section className="rps-pages" aria-labelledby="rps-pages-h">
        <div className="rps-backs" aria-hidden="true">
          <Back name="bg-bewitched-mill" className="rps-back-mill" />
          <Back name="bg-minnie-clyde" className="rps-back-minnie" />
          <Back name="bg-aurora" className="rps-back-doors-aurora" />
          <Back name="bg-carina" className="rps-back-doors-carina" />
        </div>
        <Pin name="acrobats-ladder" className="rps-pin-ladder" />
        <h2 id="rps-pages-h" className="rps-h rps-h-filled">
          <span className="rps-fill">{t('status.max.everyPage', { defaultValue: 'Every room in the house' })}</span>
        </h2>
        <p className="rps-sub">
          <Ransom
            text={t('status.max.everyPageLine', {
              defaultValue: 'Nine doors, all of them open. Pick one and the pearl follows.',
            })}
          />
        </p>
        <ol className="rps-list">
          {pages.map((p, i) => (
            <li key={p.key} style={{ ['--i' as string]: i } as CSSProperties}>
              <Link to={p.path as '/rebar-rutabaga'} className="rps-door">
                <span className="rps-door-field" aria-hidden="true" />
                <Paper name={(['paper-sheet-music', 'paper-sketches', 'paper-snails'] as const)[i % 3]} />
                <Cut name={DOOR_PICS[i % DOOR_PICS.length]} className="rps-door-pic" sizes="110px" />
                <span className="rps-door-no" aria-hidden="true">
                  {String(i + 1).padStart(2, '0')}
                </span>
                <span className="rps-door-name">{p.name}</span>
                <span className="rps-door-line">{p.line}</span>
                <span className="rps-door-tease">{p.teaser}</span>
              </Link>
            </li>
          ))}
        </ol>
        <Pin name="star-tile" className="rps-pin-star" />
      </section>

      <section className="rps-notes" aria-labelledby="rps-notes-h">
        <div className="rps-backs" aria-hidden="true">
          <Back name="bg-fireworks-1782" className="rps-back-fireworks" />
          <Back name="bg-sumida" className="rps-back-sumida" />
          <Back name="bg-bewitched-mill" className="rps-back-notes-mill" />
        </div>
        <h2 id="rps-notes-h" className="rps-h rps-h-puddles">
          {t('status.max.notes', { defaultValue: 'Notes from inside the machine' })}
        </h2>
        <ul className="rps-facts">
          <li className="rps-card">
            <Paper name="paper-snails" />
            <svg className="rps-card-rule" viewBox="0 0 8 300" preserveAspectRatio="none" aria-hidden="true" focusable="false">
              <path d={CARD_RULE} />
            </svg>
            {note1}
            <Pin name="dice-goblet" className="rps-pin-goblet" />
          </li>
          <li className="rps-note">
            <Paper name="paper-sketches" />
            <svg className="rps-note-arrow" viewBox="0 0 100 80" aria-hidden="true" focusable="false">
              <path d={NOTE_ARROW} />
            </svg>
            {note2}
            <Pin name="spacewalk" className="rps-pin-spacewalk" />
          </li>
          <li className="rps-balloon">
            <Paper name="paper-butterfly-wide" />
            {note3}
            <Pin name="easter-egg" className="rps-pin-egg" />
          </li>
        </ul>
        <div className="rps-gallery">
          {NOTES.map((p, i) => (
            <figure key={p} className={`rps-fig rps-fig-${p}`}>
              <span className="rps-tape" aria-hidden="true" style={{ clipPath: TAPE[i % 3] }} />
              <Cut name={p} sizes="(max-width: 640px) 70vw, 280px" />
              <figcaption className="rps-tag">
                <svg className="rps-tag-eye" viewBox="0 0 20 20" aria-hidden="true" focusable="false">
                  <path d={TAG_EYE} />
                </svg>
                {captions[p]}
              </figcaption>
            </figure>
          ))}
          <div className="rps-also">
            <h3 className="rps-h3">
              <svg className="rps-wave" viewBox="0 0 600 130" focusable="false">
                <path id="rps-wave-path" d={WAVE} />
                <text>
                  <textPath href="#rps-wave-path" startOffset="50%" textAnchor="middle">
                    {t('status.max.inMachine', { defaultValue: 'Also in the machine' })}
                  </textPath>
                </text>
              </svg>
            </h3>
            <ul className="rps-caps">
              {MACHINE.map((p) => (
                <li key={p}>{captions[p]}</li>
              ))}
            </ul>
            <span className="rps-burst" aria-hidden="true" style={{ clipPath: BURST }} />
            <span className="rps-splat" aria-hidden="true" style={{ clipPath: SPLAT }} />
            <Pin name="armillary-glass" className="rps-pin-armillary" />
            <Pin name="coin-cleopatra" className="rps-pin-cleo" />
            <Pin name="frog-man" className="rps-pin-frog" />
            <Pin name="twelve-star-tile" className="rps-pin-twelve" />
            <Pin name="snuff-egrets" className="rps-pin-egrets" />
          </div>
        </div>
      </section>
    </section>
    </BoilContext.Provider>
  );
}

export function RebarErrorPage({ error, reset }: { error: unknown; reset?: () => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  const retry = useCallback(() => {
    void orFallback(() => router.invalidate(), undefined, { source: 'rebar-rutabaga:retry' }).then(() =>
      resetRef.current?.(),
    );
  }, [router]);

  useEffect(() => {
    reportClientError(error, { source: 'route-error' });
    if (isStaleBuildError(error)) reloadForStaleBuild();
  }, [error]);

  return (
    <Shared
      alert
      title={t('site.status.errorTitle', { defaultValue: 'Something fell off the pass.' })}
      line={t('site.status.errorLine', {
        defaultValue: 'This page did not reach the table. Try again, or go back to the front of the house.',
      })}
      actions={
        <>
          <button type="button" className="rrx-btn" onClick={retry}>
            <BtnField />
            <span className="rps-btn-label">{t('site.status.retry', { defaultValue: 'Try again' })}</span>
          </button>
          <Link to="/rebar-rutabaga" className="rrx-btn rrx-btn-line">
            <BtnField />
            <span className="rps-btn-label">{t('site.status.home', { defaultValue: 'Front of the house' })}</span>
          </Link>
        </>
      }
    />
  );
}

export function RebarNotFoundPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <Shared
      title={t('site.status.notFoundTitle', { defaultValue: 'Not on tonight’s menu.' })}
      line={t('site.status.notFoundLine', {
        defaultValue:
          'There is no page at this address. The nine courses, the rooms and the book are all one step away.',
      })}
      actions={
        <>
          <Link to="/rebar-rutabaga/menu" className="rrx-btn">
            <BtnField />
            <span className="rps-btn-label">{t('site.status.menu', { defaultValue: 'Read the menu' })}</span>
          </Link>
          <Link to="/rebar-rutabaga" className="rrx-btn rrx-btn-line">
            <BtnField />
            <span className="rps-btn-label">{t('site.status.home', { defaultValue: 'Front of the house' })}</span>
          </Link>
        </>
      }
    />
  );
}
