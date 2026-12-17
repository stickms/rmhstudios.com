/**
 * One course, as a specimen in its own world (the maximalist redesign,
 * docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md, "Course"). Nine pages, one template, and
 * none of them looks like another: each course brings its own palette (`lib/rebar-rutabaga/theme.ts`, a ground that
 * fights the stage it always had) and its own swarm of pictures from unrelated worlds, keyed to its ingredient
 * (`lib/rebar-rutabaga/course-field.ts`).
 *
 * What it keeps: the pinned sphere at its true scale that you can bite (its outline is now a breathing blob), the
 * name set at a size that is the diameter and a weight that is the temperature (in Climate Crisis, whose YEAR axis
 * carries the weight), the datasheet, both pairings, the producer, the bath dial and the neighbours. What it adds:
 * field notes, all real and sourced in `sources/course.md` (the ingredient's names, its season and whether today is
 * in it, the distance it travelled computed from the producer's place, a use from history, and an object from a
 * museum collection with its true caption).
 *
 * Motion: the specimen breathes; its world swarms round the stage and scatters as you scroll; the datasheet rows slide
 * in on torn strips; the ground's colour lumps drift; a strip of facts crawls; the ghost numeral melts down Climate
 * Crisis's years as you scroll; the route on the little map marches. All of it is CSS (compositor transforms and
 * scroll-driven animations) except the specimen's outline and the bath dial's clock. Server HTML is the still
 * composition, whole; under Still nothing moves and nothing is hidden.
 */
import { useEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { stockholmNow } from '@/lib/rebar-rutabaga/hours';
import type { TFunction } from 'i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import type { CourseId } from '@/lib/rebar-rutabaga/course-ids';
import { courseThemeVars } from '@/lib/rebar-rutabaga/theme';
import { hashId, lumpPath, titleSize, weightAxis, yearAxis } from '@/lib/rebar-rutabaga/specimen';
import { COURSE_FIELD, COURSE_LAYERS, HOUSE, bearingDeg, compass, greatCircleKm, kmToCacaoBelt, pictureSrc, roadKm, seasonNow } from '@/lib/rebar-rutabaga/course-field';
import { blobPath, jitterPolygonCss, polygonCss, rng, wobbleLine } from '@/lib/rebar-rutabaga/organic';
import { motionStill } from '@/lib/appearance/prefs';
import { courseText, juicePairing, techniqueText } from './copy';
import { courseNotes } from './course-notes';
import { RrLink } from './shared';
import { Specimen } from './Specimen';
import { useMotionTier } from './motion/useLiveLoop';
import { Backdrop, Cut, Frags, Mid, Ransom, Shape, Wavy, WorldImg, balloonCss, tagCss, type ShapeKind } from './course-layers';

/** Where each course's main ingredient comes from. Keys match `Course.id`. */
function origin(id: CourseId, t: TFunction): string {
  switch (id) {
    case 'birch-caviar':
      return t('c-rebar-rutabaga:origin.birch-caviar', {
        defaultValue: 'A stand of 140 birches north of Alingsås, 45 km away, tapped for eleven days each April. Forty litres of sap reduce to one of syrup.',
      });
    case 'rye-espuma':
      return t('c-rebar-rutabaga:origin.rye-espuma', {
        defaultValue: 'Rye stone-milled in Västergötland; butter churned in the kitchen every Tuesday from cream that left the farm on Monday.',
      });
    case 'oyster-reverse':
      return t('c-rebar-rutabaga:origin.oyster-reverse', {
        defaultValue: 'Flat oysters from the Bohuslän coast, 150 km north, lifted by hand and here within the day. October to April only.',
      });
    case 'rutabaga-400':
      return t('c-rebar-rutabaga:origin.rutabaga-400', {
        defaultValue: 'Swedes from one field outside Varberg, buried in grey salt in the foundry’s old oil store. Each batch is started 400 days before it is served.',
      });
    case 'cod-nitro':
      return t('c-rebar-rutabaga:origin.cod-nitro', {
        defaultValue: 'Line-caught Skagerrak cod, bought whole at the Göteborg fish auction; the collars are the part we ask for. Barley koji grown in the kitchen.',
      });
    case 'marrow-pearls':
      return t('c-rebar-rutabaga:origin.marrow-pearls', {
        defaultValue: 'Marrow bones from a Halland butcher who keeps them back for us on Wednesdays; lingonberries picked in Dalsland and frozen in September.',
      });
    case 'reindeer-smoke':
      return t('c-rebar-rutabaga:origin.reindeer-smoke', {
        defaultValue: 'Reindeer from a Sámi herding family near Sarek, 1,100 km north, aged twenty-one days in our own room. Juniper cut on the west coast.',
      });
    case 'cloudberry-frozen':
      return t('c-rebar-rutabaga:origin.cloudberry-frozen', {
        defaultValue: 'Cloudberries from one family in Norrbotten who pick in August and will not tell us where. They arrive frozen, by bus.',
      });
    default:
      return t('c-rebar-rutabaga:origin.gravel', {
        defaultValue: 'Chocolate made from the bean in Göteborg; buckwheat and black malt from the brewery that also pours the pilsner.',
      });
  }
}

/** m:ss */
const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, '0')}`;

/** A torn-paper outline for a text field, as the custom property its `::before` reads (the words are never clipped). */
const tear = (seed: number, depth = 1.6): CSSProperties => ({ '--tear': jitterPolygonCss({ seed, tear: depth, perSide: 22 }) }) as CSSProperties;

/**
 * The bath as a lumpy dial that fills as you scroll past it, its clock counting the seconds up. It listens to scroll
 * only while it is on screen (no frame loop: the browser fires scroll at most once a frame); under Still it is drawn
 * full and says its time.
 */
function BathDial({ sec, seed }: { sec: number; seed: number }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const box = useRef<HTMLDivElement>(null);
  const arc = useRef<SVGPathElement>(null);
  const label = useRef<HTMLSpanElement>(null);
  const shape = useMemo(() => ({ ring: blobPath({ seed, cx: 60, cy: 60, r: 50, points: 130, roughness: 0.24, spikes: 0.06 }), core: blobPath({ seed: seed + 1, cx: 60, cy: 60, r: 36, points: 110, roughness: 0.3, spikes: 0.06 }) }), [seed]);
  useEffect(() => {
    const el = box.current;
    const ring = arc.current;
    const clockEl = label.current;
    if (!el || sec === 0 || motionStill()) return;
    const paint = () => {
      const r = el.getBoundingClientRect();
      const p = Math.min(1, Math.max(0, (window.innerHeight - r.top) / (window.innerHeight * 0.75)));
      ring?.setAttribute('stroke-dashoffset', String(1 - p));
      if (clockEl) clockEl.textContent = clock(sec * p);
    };
    const io = new IntersectionObserver(([e]) => {
      if (e?.isIntersecting) {
        window.addEventListener('scroll', paint, { passive: true });
        paint();
      } else window.removeEventListener('scroll', paint);
    });
    io.observe(el);
    return () => {
      io.disconnect();
      window.removeEventListener('scroll', paint);
      ring?.setAttribute('stroke-dashoffset', '0');
      if (clockEl) clockEl.textContent = clock(sec);
    };
  }, [sec]);
  return (
    <div ref={box} className="rp-ring">
      <svg viewBox="0 0 120 120" width="132" height="132" aria-hidden="true">
        <path d={shape.core} fill="var(--c-hot3)" />
        <path d={shape.ring} fill="none" stroke="var(--c-field-ink)" strokeOpacity="0.35" strokeWidth="7" />
        <path ref={arc} d={shape.ring} fill="none" stroke="var(--c-hot2)" strokeWidth="7" pathLength={1} strokeDasharray="1" strokeDashoffset="0" />
      </svg>
      <span ref={label} className="rp-ring-n">
        {sec === 0 ? '·' : clock(sec)}
      </span>
      <span className="rp-ring-k">
        {sec === 0
          ? t('course.noBath', { defaultValue: 'No bath: set by cold or folded in' })
          : t('course.bathTime', { defaultValue: 'Time in the bath: {{time}}', time: clock(sec) })}
      </span>
    </div>
  );
}

/** Four hundred days in salt, a tick a day, the last fourteen lit: each tick a hand-drawn stroke. */
function SaltStrip() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const d = useMemo(() => {
    const r = rng(400);
    const old: string[] = [];
    const fresh: string[] = [];
    // the ticks hang from a baseline that rolls like a strip of salt crust, never a ruled line
    const base = (x: number) => 10.5 + 5 * Math.sin(x / 61) + 3 * Math.sin(x / 23 + 1.3) + 1.2 * Math.sin(x / 7.3);
    for (let i = 0; i < 400; i++) {
      const x = i * 2 + 1;
      const y0 = base(x);
      const h = i % 10 === 0 ? 16 : 9 + r() * 3;
      const lean = (r() - 0.5) * 1.6;
      (i >= 386 ? fresh : old).push(`M${x} ${y0.toFixed(2)}L${(x + lean / 2).toFixed(2)} ${(y0 + h / 2).toFixed(2)}L${(x + lean).toFixed(2)} ${(y0 + h).toFixed(2)}`);
    }
    return { old: old.join(''), fresh: fresh.join('') };
  }, []);
  return (
    <figure className="rp-salt">
      <svg viewBox="0 0 800 46" preserveAspectRatio="none" aria-hidden="true" width="100%" height="46">
        <path d={d.old} stroke="var(--c-field-ink)" strokeOpacity="0.55" strokeWidth="1" fill="none" />
        <path d={d.fresh} stroke="var(--c-hot2)" strokeWidth="2" fill="none" />
      </svg>
      <figcaption>{t('course.salt', { defaultValue: '400 days in salt, a tick a day. The last fourteen are lit.' })}</figcaption>
    </figure>
  );
}

/** The month strip: twelve lumps, the ingredient's months filled and marked, each named for a screen reader. */
function SeasonStrip({ months, seed, lang, now }: { months: readonly number[]; seed: number; lang: string; now: number }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const fmt = useMemo(() => new Intl.DateTimeFormat(lang || 'en', { month: 'short', timeZone: 'UTC' }), [lang]);
  return (
    <ol className="rc-months">
      {Array.from({ length: 12 }, (_, i) => {
        const m = i + 1;
        const on = months.includes(m);
        const name = fmt.format(new Date(Date.UTC(2026, i, 15)));
        return (
          <li key={m} data-on={on ? 'true' : 'false'} data-now={m === now ? 'true' : 'false'} aria-label={on ? t('course.max.monthIn', { defaultValue: '{{month}}, in its months', month: name }) : name}>
            {/* the lump spins on a span: an animated <svg> cannot run on the compositor */}
            <span className="rc-mo" aria-hidden="true">
              <svg viewBox="-20 -20 40 40">
                <path d={lumpPath(0, 0, on ? 16 : 12, seed + m * 13, 11, 0.22)} />
              </svg>
            </span>
            <span aria-hidden="true">
              {on ? '✱ ' : ''}
              {name}
            </span>
          </li>
        );
      })}
    </ol>
  );
}

/** The route home on a scrawled map: Göteborg, the place, a wobbling road between, its length on a log scale. */
function RouteScrawl({ seed, bearing, km, place, home }: { seed: number; bearing: number; km: number; place: string; home: string }) {
  const g = useMemo(() => {
    const r = 18 + 92 * (Math.log10(1 + km) / Math.log10(5000));
    const a = (bearing * Math.PI) / 180;
    const ox = 130;
    const oy = 96;
    const x = ox + Math.sin(a) * r * 1.05;
    const y = oy - Math.cos(a) * r * 0.62;
    return {
      x,
      y,
      ox,
      oy,
      road: wobbleLine({ seed, x1: ox, y1: oy, x2: x, y2: y, amp: 9, step: 3 }),
      home: lumpPath(ox, oy, 7, seed + 1, 11, 0.3),
      there: lumpPath(x, y, 9, seed + 2, 11, 0.35),
      coast: wobbleLine({ seed: seed + 3, x1: 8, y1: 10, x2: 70, y2: 186, amp: 14, step: 3 }),
      // The two labels never share a row: when the place lies south of the house its name goes below it and the
      // house's above; otherwise the house's goes below and the place's above.
      down: y > oy + 4,
    };
  }, [seed, bearing, km]);
  /** Centre a label on `x` but keep it inside the map: about 7.8 units a character at 13 px Syne Mono. */
  const fit = (x: number, label: string) => {
    const half = Math.min(124, (label.length * 7.8) / 2);
    return Math.min(256 - half, Math.max(4 + half, x));
  };
  return (
    <svg className="rc-scrawl" viewBox="0 0 260 192" aria-hidden="true">
      <path className="rc-coast" d={g.coast} fill="none" />
      <path className="rc-road" d={g.road} fill="none" />
      <path d={g.home} className="rc-home" />
      <path d={g.there} className="rc-there" />
      <text x={fit(g.ox, home)} y={g.down ? g.oy - 14 : g.oy + 24} textAnchor="middle" className="rc-scrawl-t">
        {home}
      </text>
      <text x={fit(g.x, place)} y={g.down ? g.y + 26 : g.y - 16} textAnchor="middle" className="rc-scrawl-t">
        {place}
      </text>
    </svg>
  );
}

/**
 * Where the swarm sits round the stage, and how far each piece swings out and back as you scroll: seven slots round the sphere
 * (kept clear of the thermometer on the inline-start side and the scale bar below), each nudged by the course's seed.
 */
const SLOTS: readonly [number, number][] = [
  [70, 10],
  [93, 31],
  [91, 63],
  [80, 86],
  [40, 88],
  [42, 9],
  [97, 47],
];
function swarmLayout(seed: number, n: number) {
  const r = rng(seed ^ 0x51ab);
  return Array.from({ length: n }, (_, i) => {
    const [sx, sy] = SLOTS[i % SLOTS.length]!;
    const x = sx + (r() - 0.5) * 6;
    const y = sy + (r() - 0.5) * 6;
    const size = 20 + r() * 12;
    // fly outward, away from the sphere's centre (56 %, 47 %)
    const a = Math.atan2(y - 47, x - 56);
    return {
      '--x': `${(x - size / 2).toFixed(1)}%`,
      '--y': `${(y - size / 2).toFixed(1)}%`,
      '--w': `${size.toFixed(1)}%`,
      '--rot': `${Math.round((r() - 0.5) * 40)}deg`,
      // how far it swings out and back as the page scrolls, in its own widths, so it stays round the stage
      '--sx': `${Math.round(Math.cos(a) * (28 + r() * 36))}%`,
      '--sy': `${Math.round(Math.sin(a) * (28 + r() * 36))}%`,
      '--spin': `${Math.round((r() - 0.5) * 300)}deg`,
      '--dur': `${(7 + r() * 9).toFixed(1)}s`,
      '--delay': `${(-r() * 10).toFixed(1)}s`,
    } as CSSProperties;
  });
}

/** The ground's drifting colour lumps: big, few, each its own outline and speed. */
function groundLumps(seed: number) {
  const r = rng(seed ^ 0x9e37);
  const hues = ['var(--c-hot1)', 'var(--c-hot2)', 'var(--c-hot3)', 'var(--c-field2)', 'var(--c-bg)'];
  return Array.from({ length: 9 }, (_, i) => ({
    clip: polygonCss({ seed: seed + i * 101, points: 120, roughness: 0.24, spikes: 0.05 }),
    style: {
      '--gx': `${Math.round(-12 + r() * 88)}%`,
      '--gy': `${Math.round((i / 9) * 92 + r() * 6)}%`,
      '--gs': `${Math.round(26 + r() * 34)}vw`,
      '--gdur': `${(14 + r() * 16).toFixed(1)}s`,
      '--grot': `${Math.round((r() - 0.5) * 50)}deg`,
      '--gc': hues[i % hues.length],
      '--depth': `${(0.2 + r() * 0.8).toFixed(2)}`,
    } as CSSProperties,
  }));
}

export function CoursePage({ id }: { id: CourseId }) {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const [bitten, setBitten] = useState(false);
  const tier = useMotionTier();
  // The restaurant's month, in Stockholm time on server and client alike; refreshed after mount in case the page sat open.
  const [month, setMonth] = useState(() => stockholmNow(new Date()).m);
  useEffect(() => setMonth(stockholmNow(new Date()).m), []);
  const index = COURSES.findIndex((c) => c.id === id);
  const course = COURSES[index]!;
  const text = courseText(id, t);
  const tech = techniqueText(course.technique, t);
  const notes = courseNotes(id, t);
  const field = COURSE_FIELD[id];
  const prev = COURSES[index - 1];
  const next = COURSES[index + 1];
  const size = titleSize(course.diameterMm);
  const wght = weightAxis(course.tempC);
  const year = yearAxis(course.tempC);
  const seed = hashId(id);
  const season = seasonNow(field.months, month);
  const monthName = new Intl.DateTimeFormat(i18n.language || 'en', { month: 'long', timeZone: 'UTC' }).format(new Date(Date.UTC(2026, month - 1, 15)));
  const crow = Math.round(greatCircleKm(HOUSE, field.from) * 10) / 10;
  const bearing = Math.round(bearingDeg(HOUSE, field.from));
  const road = roadKm(id);
  const cacao = id === 'gravel' ? kmToCacaoBelt() : 0;
  const swarm = useMemo(() => swarmLayout(seed, field.pictures.length), [seed, field.pictures.length]);
  const ground = useMemo(() => groundLumps(seed), [seed]);
  const stageBlob = useMemo(() => polygonCss({ seed: seed + 5, points: 120, roughness: 0.1, spikes: 0.02 }), [seed]);
  // three pieces of the world reappear down the sheet, at its section edges
  const strays = [field.pictures[1]!, field.pictures[3]!, field.pictures[field.pictures.length - 1]!];
  const museumSrc = pictureSrc(id, 'museum', field.museum.w);
  // the second pass: three toned pictures under the ground, two paper scans under the words, and ten more pieces of
  // the world: the cut-outs pin the slips' corners, the rest stand on shelves of colour between them
  const layers = COURSE_LAYERS[id];
  const corners = layers.more.filter((p) => p.cut).slice(0, 6);
  const shelf = layers.more.filter((p) => !corners.includes(p));
  const shelfA = shelf.slice(0, Math.ceil(shelf.length / 2));
  const shelfB = shelf.slice(shelfA.length);
  const SHELF_SHAPES: readonly (readonly [ShapeKind, ShapeKind])[] = [
    ['splat', 'starburst'],
    ['lump', 'tape'],
    ['starburst', 'lump'],
    ['tape', 'splat'],
  ];
  // small pictures set into the long passages, between their fragments, each from the course's world
  const inset = (k: number, n: number) =>
    Array.from({ length: n }, (_, i) => {
      const p = field.pictures[(k + i) % field.pictures.length]!;
      return <WorldImg key={`${k}-${i}`} id={id} p={p} seed={seed + 300 + k * 7 + i} className={`rc-frag-pic rc-frag-pic-${(k + i) % 2}`} sizes="120px" />;
    });
  const balloon = useMemo(() => [balloonCss(seed + 3, 12), balloonCss(seed + 4, 80)], [seed]);
  const tag = useMemo(() => tagCss(seed + 5), [seed]);
  const rootStyle = {
    ...courseThemeVars(id),
    '--rc-paper1': `url(${pictureSrc(id, layers.papers[0], 800, true)})`,
    '--rc-paper2': `url(${pictureSrc(id, layers.papers[1], 800, true)})`,
    '--rc-stagepic': `url(${pictureSrc(id, layers.back[1]!.name, 640)})`,
    '--rc-giantpic': `url(${pictureSrc(id, layers.back[2]!.name, 640)})`,
  } as CSSProperties;

  const facts: [string, string][] = [
    [t('course.technique', { defaultValue: 'Technique' }), tech.name],
    [t('course.diameter', { defaultValue: 'Diameter' }), t('site.course.mm', { defaultValue: '{{mm}} mm', mm: course.diameterMm })],
    [t('course.served', { defaultValue: 'Served at' }), t('site.course.temp', { defaultValue: '{{temp}} °C', temp: course.tempC })],
    [t('course.bath', { defaultValue: 'The bath' }), text.bath],
    [t('course.wine', { defaultValue: 'In the glass' }), text.pairing],
    [t('course.juice', { defaultValue: 'Juice pairing' }), juicePairing(id, t)],
    [t('course.allergens', { defaultValue: 'Allergens' }), text.allergens],
  ];
  const crawl = [notes.latin, notes.local, `${course.diameterMm} mm`, `${course.tempC} °C`, tech.name, text.bath, `${road} km`, notes.histTitle, notes.mTitle].join('  ✱  ');

  return (
    <div className={`rp-page rc rc-${id}`} data-frozen={course.technique === 'frozen-reverse' ? 'true' : 'false'} data-tier={tier} style={rootStyle}>
      <div className="rc-ground" aria-hidden="true">
        <Backdrop id={id} back={layers.back} seed={seed + 200} />
        {ground.map((g, i) => (
          <span key={i} className="rc-lump" style={g.style}>
            <span style={{ clipPath: g.clip }} />
          </span>
        ))}
      </div>

      <div className="rp-course rc-course">
        <aside className="rp-stage rc-stage" aria-label={t('course.stage', { defaultValue: 'Specimen' })}>
          <div className="rc-stage-scene" style={{ '--b0': stageBlob } as CSSProperties}>
            <span className="rc-stage-blob" aria-hidden="true" />
            <div className="rc-swarm" aria-hidden="true">
              {field.pictures.map((p, i) => (
                <span key={p.name} className="rc-bug" style={swarm[i]}>
                  <span className="rc-bug-fly">
                    <WorldImg id={id} p={p} seed={seed + 70 + i} eager={i < 4} className="rc-bug-img" />
                  </span>
                </span>
              ))}
            </div>
            <Specimen id={id} technique={course.technique} diameterMm={course.diameterMm} tempC={course.tempC} bitten={bitten} grain={pictureSrc(id, layers.papers[0], 800, true)} />
          </div>
          <div className="rp-stage-foot rc-stage-foot rc-f" style={tear(seed + 33, 2.4)}>
            <button type="button" className="rp-btn rp-bite rc-bite" aria-pressed={bitten} onClick={() => setBitten((b) => !b)}>
              <span className="rc-bite-skin" aria-hidden="true" style={{ clipPath: polygonCss({ seed: seed + 31, points: 100, roughness: 0.12, spikes: 0.03 }) }} />
              <span className="rc-bite-label">{bitten ? t('course.biteBack', { defaultValue: 'Put it back' }) : t('course.bite', { defaultValue: 'Bite' })}</span>
            </button>
            <p className="rp-bite-note rc-balloon" aria-live="polite" style={{ '--balloon': balloon[0] } as CSSProperties}>
              {bitten
                ? t('course.bitten', { defaultValue: 'The skin gives at {{temp}} °C and the middle is liquid again.', temp: course.tempC })
                : t('course.intact', { defaultValue: 'Intact. It holds for about four minutes at the table.' })}
            </p>
          </div>
        </aside>

        <article className="rp-sheet rc-sheet" aria-labelledby="rp-course-title">
          <div className="rc-crawl rc-f" style={tear(seed + 40, 3)} aria-hidden="true">
            <span className="rc-crawl-run">
              <span>{crawl}</span>
              <span>{crawl}</span>
            </span>
          </div>

          <header className="rp-sheet-head rc-head rc-f" style={tear(seed + 41)}>
            <Shape kind="starburst" seed={seed + 210} className="rc-head-burst" />
            {corners[0] ? <Cut id={id} p={corners[0]} seed={seed + 211} className="rc-cut-head" /> : null}
            <span className="rp-ghost-no rc-ghost" aria-hidden="true">
              {String(course.no).padStart(2, '0')}
            </span>
            <p className="rp-kicker rc-kicker">
              <Wavy text={t('course.kicker', { defaultValue: 'Course {{no}} of nine', no: course.no })} seed={seed + 212} uid={`rc-wk-${id}`} />
            </p>
            <h1
              id="rp-course-title"
              className="rp-course-title rc-title"
              style={{ fontSize: `max(26px, min(${size}px, ${((size / 96) * 10.5).toFixed(2)}vw, 10.5cqi))`, fontWeight: wght, fontVariationSettings: `'YEAR' ${year}` }}
            >
              {text.name}
            </h1>
            <p className="rp-axes">
              {t('course.axes2', { defaultValue: 'Type size from the {{mm}} mm sphere · weight {{wt}} from {{temp}} °C', wt: wght, mm: course.diameterMm, temp: course.tempC })}
            </p>
            <p className="rp-axes rc-year">
              {t('course.max.yearAxis', {
                defaultValue: 'Set in Climate Crisis at year {{year}} on its axis. The hotter the course, the earlier the year and the heavier the letters.',
                year,
              })}
            </p>
            <p className="rc-margin rc-margin-size">
              <Shape kind="arrow" seed={seed + 213} className="rc-margin-arrow" />
              <span>{t('course.max.noteSize', { defaultValue: 'The stage draws it at its true size.' })}</span>
            </p>
            {course.signature ? <p className="rp-flag rc-flag rc-stamp">{t('menu.signature', { defaultValue: 'The one on the sign' })}</p> : null}
            {course.signature ? <SaltStrip /> : null}
            <Frags text={text.blurb} className="rp-lede" between={inset(0, 3)} />
          </header>

          <div className="rc-facts-wrap">
            <Shape kind="tape" seed={seed + 220} className="rc-tape rc-tape-a" />
            <Shape kind="tape" seed={seed + 221} className="rc-tape rc-tape-b" />
            {corners[1] ? <Cut id={id} p={corners[1]} seed={seed + 222} className="rc-cut-facts" /> : null}
            <dl className="rp-facts rc-facts">
            {facts.map(([k, v], i) => (
              <div key={k} className="rc-strip rc-f" style={{ ...tear(seed + 50 + i, 3.2), '--i': i } as CSSProperties}>
                <dt>{k}</dt>
                <dd>{v}</dd>
              </div>
            ))}
            </dl>
          </div>

          <div className="rc-shelf rc-shelf-a" aria-hidden="true">
            <Shape kind="confetti" seed={seed + 230} className="rc-confetti" />
            {shelfA.map((p, i) => (
              <Mid key={p.name} id={id} p={p} seed={seed + 231 + i * 9} className={`rc-shelf-item rc-shelf-item-${i}`} shapes={SHELF_SHAPES[i % SHELF_SHAPES.length]} />
            ))}
          </div>

          <section className="rc-notes" aria-labelledby="rc-notes-h">
            {corners[2] ? <Cut id={id} p={corners[2]} seed={seed + 240} className="rc-cut-notes" /> : null}
            <WorldImg id={id} p={strays[0]} seed={seed + 90} className="rc-stray rc-stray-a" />
            <header className="rc-notes-head rc-f" style={tear(seed + 60, 2.6)}>
              <p className="rp-kicker rc-kicker">{t('course.max.fieldKicker', { defaultValue: 'What the plate leaves out' })}</p>
              <h2 id="rc-notes-h" className="rp-h2 rc-h2">
                <span className="rc-vh">{t('course.max.fieldNotes', { defaultValue: 'Field notes' })}</span>
                <span className="rc-ransom" aria-hidden="true">
                  <Ransom text={t('course.max.fieldNotes', { defaultValue: 'Field notes' })} />
                </span>
              </h2>
            </header>

            <div className="rc-note rc-names rc-f" style={tear(seed + 61)}>
              <h3 className="rc-h3">{t('course.max.namesTitle', { defaultValue: 'Its names' })}</h3>
              <p className="rc-latin">{notes.latin}</p>
              <p>{t('course.max.local', { defaultValue: 'In Swedish, {{word}}', word: notes.local })}</p>
            </div>

            <div className="rc-note rc-season rc-f" style={tear(seed + 62)}>
              <h3 className="rc-h3">{t('course.max.seasonTitle', { defaultValue: 'Season' })}</h3>
              <SeasonStrip months={field.months} seed={seed + 63} lang={i18n.language} now={month} />
              <p className="rc-margin rc-margin-months">
                <Shape kind="arrow" seed={seed + 64} className="rc-margin-arrow" />
                <span>{t('course.max.noteMonths', { defaultValue: 'Its months are the filled lumps, named in bold.' })}</span>
              </p>
              <p>{notes.season}</p>
              <p className="rc-now rc-stamp" data-in={season.inSeason ? 'true' : 'false'} suppressHydrationWarning>
                {season.inSeason
                  ? t('course.max.seasonIn', { defaultValue: '✱ In its months now, in {{month}}.', month: monthName })
                  : season.monthsUntil === 1
                    ? t('course.max.seasonOutOne', { defaultValue: '○ Out of its months in {{month}}. Back next month.', month: monthName })
                    : t('course.max.seasonOut', { defaultValue: '○ Out of its months in {{month}}. Back in {{n}} months.', month: monthName, n: season.monthsUntil })}
              </p>
            </div>

            <Mid id={id} p={field.pictures[2]!} seed={seed + 93} className="rc-fill-a" shapes={['lump', 'splat']} />

            <div className="rc-note rc-distance rc-f" style={tear(seed + 64)}>
              <h3 className="rc-h3">{t('course.max.distanceTitle', { defaultValue: 'Distance travelled' })}</h3>
              <RouteScrawl seed={seed + 65} bearing={id === 'gravel' ? 180 : bearing} km={id === 'gravel' ? cacao : Math.max(crow, 1)} place={id === 'gravel' ? t('course.max.cacaoBelt', { defaultValue: 'The cacao belt' }) : notes.from} home={t('course.max.home', { defaultValue: 'Göteborg' })} />
              {id === 'gravel' ? (
                <p className="rc-km">
                  {t('course.max.cacao', {
                    defaultValue: 'At least {{km}} km as the crow flies, due south to the band 20 degrees either side of the equator, where all cacao grows.',
                    km: cacao.toLocaleString(i18n.language || 'en'),
                  })}
                </p>
              ) : (
                <p className="rc-km">
                  {t('course.max.lies', {
                    defaultValue: '{{place}} lies {{km}} km {{dir}} ({{deg}}°) of the house, as the crow flies.',
                    km: crow.toLocaleString(i18n.language || 'en'),
                    place: notes.from,
                    deg: bearing,
                    dir: compass(bearing),
                  })}
                </p>
              )}
              <p>
                {id === 'gravel'
                  ? t('course.max.roadGravel', { defaultValue: '{{km}} km by road for the malt and the buckwheat, from the brewery.', km: road })
                  : t('course.max.road', { defaultValue: '{{km}} km by road, in the kitchen’s own table.', km: road })}
              </p>
            </div>

            <div className="rc-note rc-where rc-f" style={{ '--tag': tag } as CSSProperties}>
              <span className="rc-tag-hole" aria-hidden="true" style={{ clipPath: polygonCss({ seed: seed + 71, points: 96, roughness: 0.2, spikes: 0.04 }) }} />
              <Shape kind="scribble" seed={seed + 72} className="rc-tag-string" />
              <p className="rp-kicker rc-kicker rc-vert">{t('course.max.whereTitle', { defaultValue: 'Where, exactly' })}</p>
              {id === 'gravel' ? (
                <p>{t('course.max.cacaoEdge', { defaultValue: 'The cacao belt begins at 20° N, about 37.7 degrees of latitude south of the house.' })}</p>
              ) : (
                <p>{t('course.max.coordsThere', { defaultValue: '{{place}}, {{lat}}° N, {{lon}}° E', place: notes.from, lat: field.from.lat.toFixed(2), lon: field.from.lon.toFixed(2) })}</p>
              )}
              <p>{t('course.max.coordsHome', { defaultValue: 'The house, {{lat}}° N, {{lon}}° E', lat: HOUSE.lat.toFixed(2), lon: HOUSE.lon.toFixed(2) })}</p>
              <p className="rc-walk">
                {road / 5 >= 1
                  ? t('course.max.walkHours', { defaultValue: 'On foot at 5 km/h, the road takes about {{h}} hours.', h: Math.round((road / 5) * 10) / 10 })
                  : t('course.max.walkMinutes', { defaultValue: 'On foot at 5 km/h, the road takes about {{m}} minutes.', m: Math.round((road / 5) * 60) })}
              </p>
            </div>

            <Mid id={id} p={field.pictures[4] ?? field.pictures[0]!} seed={seed + 94} className="rc-fill-b" shapes={['starburst', 'lump']} />

            <div className="rc-note rc-history rc-f" style={tear(seed + 66)}>
              <p className="rp-kicker rc-kicker">{t('course.max.historyTitle', { defaultValue: 'From history' })}</p>
              <h3 className="rc-h3">{notes.histTitle}</h3>
              <Frags
                text={notes.hist}
                className="rc-frags-flow"
                lead={
                  corners[3] ? (
                    <WorldImg id={id} p={corners[3]} seed={seed + 241} className="rc-flow" sizes="160px" style={{ shapeOutside: `url(${pictureSrc(id, corners[3].name, 360, true)})` }} />
                  ) : null
                }
              />
            </div>

            <figure className="rc-museum">
              <a className="rc-museum-pic" href={field.museum.url} rel="noopener">
                <img
                  src={museumSrc}
                  srcSet={`${museumSrc} ${field.museum.w}w, ${pictureSrc(id, 'museum', field.museum.w * 2)} ${field.museum.w * 2}w`}
                  sizes="(max-width: 820px) 80vw, 30vw"
                  width={field.museum.w}
                  height={field.museum.h}
                  alt={notes.alt}
                  loading="lazy"
                  decoding="async"
                  suppressHydrationWarning
                  style={field.museum.cut ? undefined : { clipPath: polygonCss({ seed: seed + 67, points: 130, roughness: 0.09, spikes: 0.02 }) }}
                />
              </a>
              <figcaption className="rc-f rc-card" style={tear(seed + 68, 1.2)}>
                <span className="rp-kicker rc-kicker rc-vert">{t('course.max.museumTitle', { defaultValue: 'In a museum' })}</span>
                <cite className="rc-mtitle">{notes.mTitle}</cite>
                <span>{notes.mDate}</span>
                <span>{notes.mWho}</span>
                <span>{notes.mMedium}</span>
                <span>{notes.mMuseum}</span>
                <a className="rc-link" href={field.museum.url} rel="noopener">
                  {t('course.max.museumLink', { defaultValue: 'See it in the collection' })}
                </a>
              </figcaption>
            </figure>

            <div className="rc-note rc-world rc-f" style={tear(seed + 69)}>
              <p className="rp-kicker rc-kicker">{t('course.max.worldTitle', { defaultValue: 'Its world' })}</p>
              <Frags text={notes.world} className="rc-world-frags" max={24} lead={inset(1, 1)[0]} between={inset(5, 3)} />
            </div>
          </section>

          <section className="rp-block rc-block rc-f" style={tear(seed + 80)} aria-labelledby="rp-how">
            <WorldImg id={id} p={strays[1]} seed={seed + 91} className="rc-stray rc-stray-b" />
            {corners[4] ? <Cut id={id} p={corners[4]} seed={seed + 250} className="rc-cut-block" /> : null}
            <Shape kind="bolt" seed={seed + 251} className="rc-bolt" />
            <p className="rc-giant" aria-hidden="true">
              {t('site.course.mm', { defaultValue: '{{mm}} mm', mm: course.diameterMm })}
            </p>
            <p className="rp-kicker rc-kicker">{t('course.howKicker', { defaultValue: 'How it is set' })}</p>
            <h2 id="rp-how" className="rp-h2 rc-h2">
              {tech.name}
            </h2>
            <div className="rp-how">
              <BathDial sec={course.bathSec} seed={seed + 81} />
              <div>
                <Frags text={tech.body} between={inset(2, 3)} />
                <p>
                  <RrLink to="/rebar-rutabaga/kitchen" className="rp-textlink rc-link">
                    {t('course.kitchenLink', { defaultValue: 'All six techniques, in the kitchen' })}
                  </RrLink>
                </p>
              </div>
            </div>
          </section>

          <section className="rp-block rc-block rc-from rc-f" style={tear(seed + 82)} aria-labelledby="rp-from">
            <p className="rp-kicker rc-kicker">{t('course.fromKicker', { defaultValue: 'Where it comes from' })}</p>
            <h2 id="rp-from" className="rp-h2 rc-h2">
              {t('course.fromTitle', { defaultValue: 'The producer' })}
            </h2>
            <Shape kind="ribbon" seed={seed + 260} className="rc-ribbon" />
            <Frags text={origin(id, t)} between={inset(4, 2)} />
          </section>

          <div className="rc-shelf rc-shelf-b" aria-hidden="true">
            <Shape kind="confetti" seed={seed + 261} className="rc-confetti" />
            {shelfB.map((p, i) => (
              <Mid key={p.name} id={id} p={p} seed={seed + 262 + i * 9} className={`rc-shelf-item rc-shelf-item-${i}`} shapes={SHELF_SHAPES[(i + 2) % SHELF_SHAPES.length]} />
            ))}
          </div>

          <nav className="rp-pn rc-pn" aria-label={t('course.navLabel', { defaultValue: 'Neighbouring courses' })}>
            {prev ? (
              <RrLink to={`/rebar-rutabaga/menu/${prev.id}`} className="rc-ticket" style={tear(seed + 83, 4)}>
                <span className="rp-kicker">{t('course.prev', { defaultValue: 'Before it, course {{no}}', no: prev.no })}</span>
                <span className="rp-pn-name">{courseText(prev.id, t).name}</span>
              </RrLink>
            ) : (
              <RrLink to="/rebar-rutabaga/menu" className="rc-ticket" style={tear(seed + 83, 4)}>
                <span className="rp-kicker">{t('course.start', { defaultValue: 'The first course' })}</span>
                <span className="rp-pn-name">{t('course.backToMenu', { defaultValue: 'Back to the bill of fare' })}</span>
              </RrLink>
            )}
            {next ? (
              <RrLink to={`/rebar-rutabaga/menu/${next.id}`} className="rp-pn-next rc-ticket" style={tear(seed + 84, 4)}>
                <span className="rp-kicker">{t('course.next', { defaultValue: 'After it, course {{no}}', no: next.no })}</span>
                <span className="rp-pn-name">{courseText(next.id, t).name}</span>
              </RrLink>
            ) : (
              <RrLink to="/rebar-rutabaga/cellar" className="rp-pn-next rc-ticket" style={tear(seed + 84, 4)}>
                <span className="rp-kicker">{t('course.end', { defaultValue: 'The last course' })}</span>
                <span className="rp-pn-name">{t('course.toCellar', { defaultValue: 'Then coffee, or the cellar' })}</span>
              </RrLink>
            )}
          </nav>

          <div className="rc-end rc-f" style={tear(seed + 85, 2.4)}>
            <WorldImg id={id} p={strays[2]} seed={seed + 92} className="rc-stray rc-stray-c" />
            {corners[5] ? <Cut id={id} p={corners[5]} seed={seed + 270} className="rc-cut-end" /> : null}
            <Shape kind="scribble" seed={seed + 271} className="rc-end-scribble" />
            <p className="rp-close rc-close rc-balloon" style={{ '--balloon': balloon[1] } as CSSProperties}>
              {t('course.closingLine', { defaultValue: 'It holds for four minutes at the table. Come and see.' })}
            </p>
            <p>
              <RrLink to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid rc-reserve">
                <span className="rc-bite-skin" aria-hidden="true" style={{ clipPath: polygonCss({ seed: seed + 86, points: 100, roughness: 0.1, spikes: 0.03 }) }} />
                <span className="rc-bite-label">{t('site.closing.reserve', { defaultValue: 'Take a table' })}</span>
              </RrLink>
            </p>
          </div>
        </article>
      </div>
    </div>
  );
}
