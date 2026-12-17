/**
 * The menu, maximalist (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Menu"): a seed
 * catalogue crashes into a chemistry lab, an apothecary's shelf, a mineral cabinet, the deep sea and an orbiting space
 * station. Turquoise, mustard, magenta, moss and tangerine fight across torn fields; every picture is cut out or
 * masked by a blob; nothing is a straight rule or a circle.
 *
 * It keeps everything the plain menu had: the calibration plate (Plate.tsx, true size), the ledger of courses (a real
 * table, its rows now torn strips), the three bath drawings (redrawn by hand, bubbling at rest), the prices with the
 * pairings (leaders are a trail of seeds) and every course link. It adds, for each course, a specimen label (the
 * ingredients' binomials, a true "the size of…", the bath as chemistry in one sentence), a margin glossary of the
 * techniques and a caption on every picture. Sources: `sources/menu.md`.
 *
 * Motion: CSS only at rest (jars bob, radiolaria turn, bubbles rise, the binomial strip crawls), CSS scroll-driven
 * animations for the scroll (the title's words break away, pictures sit at four parallax depths, labels peel in,
 * ledger rows slide in from alternating sides, the plate's ground swings), with an `@supports` fallback that leaves the
 * finished pose. One `useLiveLoop` reads scroll speed and leans the specimen board by it (one style write a frame,
 * full tier only), and the plate boils its strokes (Plate.tsx). Under Still nothing moves and nothing is hidden.
 */
import { useMemo, useRef, useState } from 'react';
import type { ReactNode, RefObject } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { COURSES, JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/menu';
import { blobPath, jitterPolygonCss, polygonCss, rng, tornRectPath, wobbleLine } from '@/lib/rebar-rutabaga/organic';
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
} as const;
type PicName = keyof typeof PICS;

/** A cut-out or blob-masked picture with its caption on a flat torn tag. The picture itself is decorative. */
function Pic({
  name,
  seed,
  caption,
  className,
  sizes = '(max-width: 800px) 46vw, 26vw',
  eager = false,
}: {
  name: PicName;
  seed: number;
  caption?: string;
  className: string;
  sizes?: string;
  eager?: boolean;
}) {
  const p = PICS[name];
  const big = p.w[p.w.length - 1]!;
  const srcSet = p.w.map((w) => `${DIR}/${name}-${w}.webp ${w}w`).join(', ');
  const mask = p.cut ? undefined : polygonCss({ seed, roughness: 0.16, spikes: 0.03 });
  return (
    <figure className={`rm-pic ${p.cut ? 'rm-pic-cut ' : ''}${className}`}>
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
        <figcaption className="rm-cap" style={{ ['--rm-tear' as string]: jitterPolygonCss({ seed: seed + 5, tear: 5, perSide: 16 }) }}>
          {caption}
        </figcaption>
      ) : null}
    </figure>
  );
}

/** A colour field under content: a blob or a torn sheet, never a box. Decorative. */
function Slab({ seed, className, torn = false }: { seed: number; className: string; torn?: boolean }) {
  const clip = torn ? jitterPolygonCss({ seed, tear: 4, perSide: 22 }) : polygonCss({ seed, roughness: 0.2, spikes: 0.035 });
  return <div aria-hidden="true" className={`rm-slab ${className}`} style={{ clipPath: clip }} />;
}

/** The torn field behind a block of text: on a child, so links and focus rings inside are never clipped. */
function Field({ seed, tear = 2.4 }: { seed: number; tear?: number }) {
  return <span aria-hidden="true" className="rm-field" style={{ clipPath: jitterPolygonCss({ seed, tear, perSide: 20 }) }} />;
}

// ── the head ──────────────────────────────────────────────────────────────

function Head() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const cap = menuCaptions(t);
  const title = t('menu.pageTitle', { defaultValue: 'Nine courses. All of them spheres.' });
  const words = title.split(' ');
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
      <div className="rm-collage rm-collage-head">
        <Pic name="maule" seed={21} caption={cap.maule} className="rm-p-maule rm-depth-2" eager sizes="(max-width: 800px) 46vw, 22vw" />
        <Pic name="iss-sphere" seed={22} caption={cap.issSphere} className="rm-p-iss rm-depth-3" eager sizes="(max-width: 800px) 40vw, 18vw" />
        <Pic name="jar-deer" seed={23} caption={cap.jarDeer} className="rm-p-jardeer rm-bob rm-depth-1" eager sizes="(max-width: 800px) 36vw, 16vw" />
        <Pic name="crystal-ball" seed={24} caption={cap.crystal} className="rm-p-crystal rm-bob rm-depth-4" eager sizes="(max-width: 800px) 26vw, 10vw" />
        <Pic name="insects" seed={25} caption={cap.insects} className="rm-p-insects rm-crawler" eager sizes="(max-width: 800px) 70vw, 34vw" />
        <Pic name="cloudberry" seed={26} caption={cap.cloudberry} className="rm-p-cloud rm-depth-3" sizes="(max-width: 800px) 30vw, 14vw" />
      </div>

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
        <p className="rm-lede">
          <Field seed={33} />
          <span>
            {t('menu.lede', {
              defaultValue:
                'One menu a night, the same for every table, in the same order. It runs from cold to hot to cold again, and from a pearl of two millimetres to a ravioli of thirty-eight. Tell us about allergies when you book.',
            })}
          </span>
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
        <Pic name="spumellaria" seed={42} caption={cap.spumellaria} className="rm-p-spum rm-spin rm-depth-1" />
        <Pic name="lavoisier-gas" seed={43} caption={cap.lavoisier} className="rm-p-lavgas rm-depth-3" sizes="(max-width: 800px) 80vw, 40vw" />
        <Pic name="geode" seed={44} caption={cap.geode} className="rm-p-geode rm-depth-2" />
      </div>
      <div className="rm-sheet">
        <Field seed={45} tear={1.4} />
        <Plate hot={hot} onHot={onHot} />
      </div>
    </section>
  );
}

// ── the specimen labels and the margin glossary ──────────────────────────

const LABEL_SKINS = ['mustard', 'turq', 'magenta', 'tang', 'lime', 'cream', 'moss', 'turq', 'mustard'] as const;

function TrueSize({ mm, seed }: { mm: number; seed: number }) {
  const r = (mm * PLATE_PX_PER_MM) / 2;
  const s = Math.ceil(r * 2 + 8);
  return (
    <svg className="rm-truesize" width={s} height={s} viewBox={`${-s / 2} ${-s / 2} ${s} ${s}`} aria-hidden="true">
      <path d={discPath(r, seed)} fill="currentColor" />
    </svg>
  );
}

function Labels({ hot, onHot, boardRef }: { hot: string | null; onHot: (id: string | null) => void; boardRef: RefObject<HTMLDivElement | null> }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const cap = menuCaptions(t);
  const gloss = glossary(t);
  return (
    <section className="rm-labels" aria-labelledby="rm-labels-h">
      <Slab seed={51} className="rm-slab-labels-a" torn />
      <Slab seed={52} className="rm-slab-labels-b" />
      <Slab seed={59} className="rm-slab-labels-c" />
      <Slab seed={60} className="rm-slab-labels-d" torn />
      <Slab seed={62} className="rm-slab-labels-e" />
      {/* the glossary's terms crawl behind the board: decorative, the glossary itself is below */}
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
      <div className="rm-collage rm-collage-labels">
        <Pic name="jar-green" seed={53} caption={cap.jarGreen} className="rm-p-jargreen rm-bob rm-depth-2" sizes="(max-width: 800px) 34vw, 13vw" />
        <Pic name="burpee" seed={55} caption={cap.burpee} className="rm-p-burpee rm-depth-1" sizes="(max-width: 800px) 44vw, 20vw" />
        <Pic name="burpee-ad" seed={64} className="rm-p-burpeead rm-depth-3" sizes="(max-width: 800px) 70vw, 26vw" />
      </div>
      <div className="rm-labels-head">
        <h2 id="rm-labels-h" className="rm-h2">
          <Field seed={57} tear={4} />
          <span>{t('menu.max.labelsTitle', { defaultValue: 'Nine specimens, labelled' })}</span>
        </h2>
        <p className="rm-labels-lede">
          <Field seed={58} />
          <span>
            {t('menu.max.labelsLede', {
              defaultValue: 'What each sphere is made of, by its Latin name; something you own that is the same width; and what the bath does to it.',
            })}
          </span>
        </p>
      </div>
      <div className="rm-board-wrap">
        <div className="rm-board" ref={boardRef}>
          {COURSES.map((c, i) => {
            const text = courseText(c.id, t);
            const spec = specimenText(c.id, t);
            return (
              <article
                key={c.id}
                className={`rm-label rm-skin-${LABEL_SKINS[i]}`}
                data-specimen={c.id}
                data-hot={hot === c.id ? 'true' : 'false'}
                style={{ ['--k' as string]: i }}
                onMouseEnter={() => onHot(c.id)}
                onMouseLeave={() => onHot(null)}
              >
                <Field seed={600 + i * 13} tear={3.2} />
                <p className="rm-label-no">
                  {t('menu.max.labelNo', { defaultValue: 'Specimen {{no}} of 9', no: String(c.no).padStart(2, '0') })} · {techniqueText(c.technique, t).name}
                </p>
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
          })}
          <aside className="rm-gloss" aria-labelledby="rm-gloss-h">
            <Field seed={70} tear={2} />
            <h2 id="rm-gloss-h" className="rm-gloss-h">
              {t('menu.max.glossTitle', { defaultValue: 'Glossary of the bath' })}
            </h2>
            <dl>
              {gloss.map((g) => (
                <div key={g.term}>
                  <dt>{g.term}</dt>
                  <dd>{g.body}</dd>
                </div>
              ))}
            </dl>
          </aside>
          <p className="rm-note rm-note-true">
            <Field seed={65} tear={3} />
            <span>{t('menu.max.trueNote', { defaultValue: 'Every disc on these tags is drawn to the plate’s scale: one millimetre of sphere is 3.78 pixels, a CSS millimetre.' })}</span>
          </p>
          <p className="rm-note rm-note-order">
            <Field seed={66} tear={3} />
            <span>{t('menu.max.orderNote', { defaultValue: 'Pinned in the order they are served, cold to hot to cold.' })}</span>
          </p>
          <div className="rm-collage rm-collage-board">
            <Pic name="flask" seed={67} caption={cap.flask} className="rm-p-flask rm-bob" sizes="(max-width: 800px) 30vw, 9vw" />
            <Pic name="jar-orciuolo" seed={54} caption={cap.orciuolo} className="rm-p-orc rm-bob" sizes="(max-width: 800px) 40vw, 14vw" />
            <Pic name="quartz" seed={56} caption={cap.quartz} className="rm-p-quartz rm-spin-slow" sizes="(max-width: 800px) 30vw, 10vw" />
            <Pic name="seedcat" seed={63} caption={cap.seedcat} className="rm-p-seedcat" sizes="(max-width: 800px) 62vw, 26vw" />
            <Pic name="seedcorn" seed={68} caption={cap.seedcorn} className="rm-p-seedcorn" sizes="(max-width: 800px) 46vw, 16vw" />
          </div>
        </div>
      </div>
    </section>
  );
}

// ── the ledger: a real table, its rows torn strips ───────────────────────

const ROW_SKINS = [M.cream, M.mustard, M.lime, M.turq, M.tang, M.cream, M.mustard, M.lime, M.turq];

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
      </div>
      <h2 id="rp-bill" className="rm-ledger-h">
        <Field seed={83} tear={4} />
        <span>
          {t('menu.billTitle', { defaultValue: 'The bill of fare' })} · {t('menu.billKicker', { defaultValue: 'Winter, as served' })}
        </span>
      </h2>
      <table className="rp-table rm-table" aria-label={t('menu.globeList', { defaultValue: 'The nine courses' })}>
        <thead>
          <tr style={{ backgroundImage: stripBg(799, M.plum) }}>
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
                style={{ backgroundImage: isHot ? hotBg[i] : bgs[i], ['--k' as string]: i }}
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
      skin: 'turq',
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
      skin: 'tang',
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
  return (
    <section className="rp-bath rm-bath" aria-labelledby="rp-bath">
      <Slab seed={90} className="rm-slab-bath" />
      <div className="rm-collage rm-collage-bath">
        <Pic name="lavoisier-bench" seed={91} caption={c.bench} className="rm-p-bench rm-depth-1" sizes="(max-width: 800px) 90vw, 46vw" />
        <Pic name="kuttrolf" seed={92} caption={c.kuttrolf} className="rm-p-kutt rm-bob rm-depth-3" sizes="(max-width: 800px) 30vw, 12vw" />
        <Pic name="iss-fizz" seed={93} caption={c.issFizz} className="rm-p-fizz rm-depth-4" sizes="(max-width: 800px) 36vw, 15vw" />
      </div>
      <div className="rm-bath-head">
        <h2 id="rp-bath" className="rm-h2">
          <Field seed={94} tear={4} />
          <span>{t('menu.bathTitle', { defaultValue: 'Every course starts in the same bath.' })}</span>
        </h2>
        <p className="rm-kicker rm-kick-bath">
          <Field seed={95} tear={6} />
          <span>{t('menu.bathKicker', { defaultValue: 'Behind the glass' })}</span>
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
            <p>{s.body}</p>
          </li>
        ))}
      </ol>
    </section>
  );
}

// ── what it costs: the price list, its leaders a trail of seeds ──────────

const SEED_INKS = [M.magenta, M.plum, M.teal, M.tang, M.moss, M.ink];

/** An organic leader: a wandering stroke strewn with seeds of different shapes and colours, cropped to its width. */
function Leader({ seed }: { seed: number }) {
  const next = rng(seed);
  const seeds: ReactNode[] = [];
  for (let x = 10; x < 590; x += 14 + next() * 12) {
    const s = 2.2 + next() * 2.4;
    seeds.push(<path key={x} d={blobPath({ seed: seed + Math.round(x), cx: x, cy: 7 + (next() - 0.5) * 4, r: s, points: 96, roughness: 0.25, spikes: 0.06, aspect: 1.3 + next() * 0.5 })} fill={SEED_INKS[Math.floor(next() * SEED_INKS.length)]} />);
  }
  return (
    <svg className="rm-leader" viewBox="0 0 600 14" preserveAspectRatio="xMinYMid slice" aria-hidden="true">
      <path d={wobbleLine({ seed, x1: 0, y1: 7, x2: 600, y2: 7, amp: 2.5, step: 8 })} fill="none" stroke={M.ink} strokeWidth="1" strokeDasharray="2 5" />
      {seeds}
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
    [t('book.wine', { defaultValue: 'Wine pairing' }), kr(WINE_PAIRING_SEK)],
    [t('book.juice', { defaultValue: 'Juice pairing' }), kr(JUICE_PAIRING_SEK)],
    [t('book.atTable', { defaultValue: 'At table' }), t('book.atTableValue', { defaultValue: '2 h 50 min' })],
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
      </div>
      <div className="rm-cost-head">
        <Field seed={1107} tear={3} />
        <p className="rm-kicker rm-kick-cost">{t('menu.priceKicker', { defaultValue: 'One menu, one price' })}</p>
        <h2 id="rp-price" className="rm-h2 rm-h2-cost">
          {t('menu.priceTitle', { defaultValue: 'What it costs' })}
        </h2>
        <p className="rm-bigprice" aria-hidden="true">
          <bdi>{kr(MENU_PRICE_SEK)}</bdi>
        </p>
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
      <dl className="rm-leaders">
        <Field seed={1108} tear={2} />
        {rows.map(([k, v], i) => (
          <div key={k}>
            <dt>{k}</dt>
            <Leader seed={1300 + i * 37} />
            <dd>
              <bdi>{v}</bdi>
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

export function MenuPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [hot, setHot] = useState<string | null>(null);
  const rootRef = useRef<HTMLDivElement | null>(null);
  const boardRef = useRef<HTMLDivElement | null>(null);
  const lastY = useRef<number | null>(null);
  const lean = useRef(0);
  // Scroll speed leans the specimen board, and it springs back when the scroll stops.
  const tier = useLiveLoop(
    rootRef,
    (_s, dt) => {
      const board = boardRef.current;
      if (!board || tier !== 'full') return;
      const y = window.scrollY;
      const v = lastY.current === null || dt === 0 ? 0 : (y - lastY.current) / dt;
      lastY.current = y;
      const target = Math.max(-6, Math.min(6, v / 260));
      const next = lean.current + (target - lean.current) * Math.min(1, dt * 6);
      if (Math.abs(next - lean.current) < 0.005 && Math.abs(next) < 0.01) return;
      lean.current = next;
      board.style.transform = `skewY(${next.toFixed(2)}deg)`;
    },
    { onStill: () => boardRef.current?.style.removeProperty('transform') },
  );
  return (
    <div className="rp-page rp-p-menu" ref={rootRef} data-tier={tier}>
      <Head />
      <PlateZone hot={hot} onHot={setHot} />
      <Labels hot={hot} onHot={setHot} boardRef={boardRef} />
      <Ledger hot={hot} onHot={setHot} />
      <Bath />
      <Cost />
      <div className="rm-close">
        <Slab seed={1400} className="rm-slab-close" />
        <p className="rp-menu-close rm-close-line">
          <Field seed={1401} tear={5} />
          <span>{t('menu.closingLine', { defaultValue: 'Course three has been in the bath since you parked.' })}</span>
        </p>
      </div>
    </div>
  );
}
