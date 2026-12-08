/**
 * /rmh-research/academy — the institute as a felled tree, one ring per year.
 *
 *   1. head          the title over the cross-section's quarter, the year of the first appointment
 *   2. charter       what the academy is for, and its four figures as a ledger line
 *   3. the hall      the cross-section held at the inline start (a ring for each year, thick where the archive
 *                    grew, cut into an arc for each division, cracked where a field opened, notched where a fellow
 *                    was appointed) while the eras scroll at the inline end; the era in the reading band lights its
 *                    rings and the caption writes the figures of the year inspected
 *   4. the annals    every year in one table, for reading and for screen readers
 *
 * Every figure comes from lib/rmh-research/history.ts; the ring geometry from lib/rmh-research/rings.ts.
 * Without script, or with reduced motion, every ring is drawn, every era is listed and nothing steps.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ARCHIVE_STATS, AUTHORS } from '@/lib/rmh-research/catalog';
import { FIELDS } from '@/lib/rmh-research/fields';
import { chronicle, eras } from '@/lib/rmh-research/history';
import { arcPath, at, buildRings, crackAngle, DIVISION_ORDER, outerRadius, outlinePath, PITH } from '@/lib/rmh-research/rings';
import type { DivisionId } from '@/lib/rmh-research/types';
import { roman } from './ornament';
import { Arrow, Crumbs, cssVars, PaperLink, SectionLink, useFieldLabels, useNumber } from './shared';

const HATCH: Record<DivisionId, string> = { formal: 'url(#ac-h-formal)', physical: 'url(#ac-h-physical)', life: 'url(#ac-h-life)', human: 'url(#ac-h-human)' };

type YearRow = ReturnType<typeof chronicle>[number];

/** The founding years with no papers read as one row ("2008–10"), not three that repeat each other. */
function collapseFounding(rows: YearRow[]): (YearRow & { through?: number })[] {
  let k = 0;
  while (k < rows.length && rows[k]!.papers === 0) k++;
  if (k < 2) return rows;
  const head = rows.slice(0, k);
  const merged: YearRow & { through?: number } = {
    ...head[0]!,
    joined: head.reduce((a, r) => a + r.joined, 0),
    opened: head.flatMap((r) => r.opened),
    through: head[k - 1]!.year,
  };
  return [merged, ...rows.slice(k)];
}

export default function AcademyPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const rows = useMemo(() => chronicle(), []);
  const groups = useMemo(() => eras(rows), [rows]);
  const rings = useMemo(() => buildRings(rows), [rows]);
  const founded = rows[0]?.year ?? ARCHIVE_STATS.from;
  const crossings = rows.reduce((a, r) => a + r.crossings, 0);
  const references = rows.reduce((a, r) => a + r.references, 0);
  const share = references ? Math.round((crossings / references) * 100) : 0;
  const pct = (a: number, b: number) => (b ? Math.round((a / b) * 100) : 0);

  const [era, setEra] = useState(groups.length - 1);
  const [pinned, setPinned] = useState<number | null>(null);
  const [motion, setMotion] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const fig = useRef<HTMLElement>(null);

  // The era in the reading band lights its rings; stepping is for readers who have not asked for stillness.
  useEffect(() => {
    const el = root.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    setMotion(true);
    setEra(0);
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries)
          if (e.isIntersecting) {
            setEra(Number((e.target as HTMLElement).dataset.era));
            setPinned(null);
          }
      },
      { rootMargin: '-48% 0px -42% 0px' },
    );
    el.querySelectorAll('[data-era]').forEach((b) => io.observe(b));
    const draw = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          fig.current?.setAttribute('data-in', '');
          draw.disconnect();
        }
      },
      { threshold: 0.15 },
    );
    if (fig.current) draw.observe(fig.current);
    return () => {
      io.disconnect();
      draw.disconnect();
    };
  }, []);

  const g = groups[era] ?? groups[groups.length - 1];
  const from = g?.from ?? founded;
  const to = g?.to ?? founded;
  const inspected = rows.find((r) => r.year === (pinned ?? to)) ?? rows[rows.length - 1]!;
  const R = (rings[rings.length - 1]?.outer ?? 200) * 1.14 + 26;
  const opened = FIELDS.map((f, i) => ({ f, i, year: rows.find((r) => r.opened.includes(f.id))?.year })).filter((x): x is { f: (typeof FIELDS)[number]; i: number; year: number } => x.year !== undefined);

  return (
    <div className="ac" ref={root} data-motion={motion ? '' : undefined}>
      <header className="ac-head">
        <Crumbs items={[{ label: t('nav-academy', { defaultValue: 'The Academy' }) }]} />
        <p className="kicker ac-kicker">{t('acad-kicker', { defaultValue: 'Founded {{year}}', year: founded })}</p>
        <h1 className="ac-h1 settle-title">{t('acad-title-ring', { defaultValue: 'An academy, ring by ring' })}</h1>
        <span className="folio-rule" aria-hidden="true" />
        <p className="ac-lede">
          {t('acad-lede', {
            defaultValue: 'A history of RMH Research in the only record it keeps: the archive. Who joined, when each field opened, and which results travelled.',
          })}
        </p>
        <dl className="ac-ledger">
          <div>
            <dt>{t('acad-stat-years', { defaultValue: 'Years of record' })}</dt>
            <dd className="num">{n(ARCHIVE_STATS.to - founded + 1)}</dd>
          </div>
          <div>
            <dt>{t('acad-stat-fellows', { defaultValue: 'Fellows appointed' })}</dt>
            <dd className="num">{n(AUTHORS.length)}</dd>
          </div>
          <div>
            <dt>{t('acad-stat-papers', { defaultValue: 'Papers and reports' })}</dt>
            <dd className="num">{n(ARCHIVE_STATS.papers)}</dd>
          </div>
          <div>
            <dt>{t('acad-stat-crossings', { defaultValue: 'References that cross a field' })}</dt>
            <dd className="num">{`${n(share)}%`}</dd>
          </div>
        </dl>
      </header>

      <div className="ac-strip">
        <figure className="folio-print">
          <span className="folio-mat">
            <img src="/images/rmh-research/academy-rings.webp" alt="" width={1400} height={396} loading="lazy" decoding="async" suppressHydrationWarning />
          </span>
          <figcaption className="folio-cap">
            <b>{t('fig-no', { defaultValue: 'Fig. {{no}}', no: 'I' })}</b>
            {t('acad-band-cap-v2', { defaultValue: 'Growth rings of a pine stump, one ring a year, printed in ink and vellum.' })}
          </figcaption>
          <p className="folio-src">{t('acad-band-src', { defaultValue: 'Arpingstone · Wikimedia Commons · public domain' })}</p>
        </figure>
      </div>

      <section className="ac-charter" aria-labelledby="acad-charter">
        <p className="kicker ac-label">{t('acad-charter-label', { defaultValue: 'The charter' })}</p>
        <h2 className="ac-h2" id="acad-charter">
          {t('acad-charter-title', { defaultValue: 'An academy in the old sense' })}
        </h2>
        <div className="ac-charter-text">
          <p className="ac-p ac-p--first initial">
            {t('acad-charter-p1', {
              defaultValue:
                'The first learned academies were built on a simple rule: a claim counts when someone outside your circle can check it and use it. RMH Research keeps that rule and puts a number on it. A paper enters the archive with its references, every citation it receives is sifted, and the measure of the work is how far it travelled from the people who wrote it.',
            })}
          </p>
          <p className="ac-p">
            {t('acad-charter-p2', {
              defaultValue:
                'The academy publishes in twelve fields under one roof because the interesting citations cross a field. A thermal model from the physics bench used in a datacentre paper, a result in behavioural science picked up by economists: the r-index counts those twice, and this history shows how often they happened.',
            })}
          </p>
        </div>
      </section>

      <div className="ac-band walnut">
      <section className="ac-hall" aria-labelledby="acad-hall-h">
        <h2 className="ac-sr" id="acad-hall-h">
          {t('acad-hall-title', { defaultValue: 'The years, one plate at a time' })}
        </h2>
        <figure className="ac-fig" ref={fig}>
          <svg className="ac-svg" viewBox={`${-R} ${-R} ${R * 2} ${R * 2}`} role="group" aria-label={t('ac-fig-label', { defaultValue: 'Cross-section of the archive: one ring for each year from {{from}} to {{to}}, thicker where more papers were published. Choose a ring to read its year.', from: rows[0]?.year, to: rows[rows.length - 1]?.year })}>
            <defs>
              {DIVISION_ORDER.map((d, k) => (
                <pattern key={d} id={`ac-h-${d}`} width="6" height="6" patternUnits="userSpaceOnUse" patternTransform={`rotate(${[45, 0, 90, 135][k]})`}>
                  {k === 1 ? <circle cx="3" cy="3" r="1.1" className="ac-hatch" /> : <path d="M0 3H6" className="ac-hatch" />}
                </pattern>
              ))}
            </defs>
            {rings.map((ring, i) => {
              const row = rows[i]!;
              const on = ring.year >= from && ring.year <= to;
              const sel = ring.year === inspected.year;
              return (
                <g
                  key={ring.year}
                  className={`ac-ring${on ? ' is-on' : ''}${sel ? ' is-sel' : ''}`}
                  style={cssVars({ '--i': i })}
                  role="button"
                  tabIndex={0}
                  aria-pressed={sel}
                  aria-label={`${ring.year}: ${t('acad-year-papers', { count: row.papers, formatted: n(row.papers), defaultValue_one: '{{formatted}} paper', defaultValue: '{{formatted}} papers' })}`}
                  onClick={() => setPinned(ring.year)}
                  onKeyDown={(e) => {
                    if (e.key === 'Enter' || e.key === ' ') {
                      e.preventDefault();
                      setPinned(ring.year);
                    }
                  }}
                >
                  {ring.arcs.map((a, k) => (
                    <g key={k}>
                      <path d={arcPath(rings, i, a)} className={`ac-arc is-${a.division ?? 'none'}`} />
                      {a.division ? <path d={arcPath(rings, i, a)} fill={HATCH[a.division]} /> : null}
                    </g>
                  ))}
                  <path d={outlinePath(ring)} className="ac-line" pathLength={1} />
                </g>
              );
            })}
            {rows.map((row, i) => {
              if (row.joined === 0) return null;
              const ring = rings[i]!;
              const th = (((row.year * 47) % 360) * Math.PI) / 180;
              const r = outerRadius(ring, th);
              const a = at(r + 1, th);
              const b = at(r - 7, th - 0.05);
              const c = at(r - 7, th + 0.05);
              return <path key={`n${row.year}`} d={`M${a.x.toFixed(1)} ${a.y.toFixed(1)} L${b.x.toFixed(1)} ${b.y.toFixed(1)} L${c.x.toFixed(1)} ${c.y.toFixed(1)} Z`} className="ac-notch" />;
            })}
            {opened.map(({ f, i, year }) => {
              const ringIdx = rows.findIndex((r) => r.year === year);
              const th = crackAngle(i);
              const inner = at((rings[ringIdx]?.inner ?? PITH) + 1, th);
              const bark = at(rings[rings.length - 1]!.outer + 8, th);
              const lab = at(rings[rings.length - 1]!.outer + 24, th);
              return (
                <g key={f.id} className="ac-crack">
                  <path d={`M${inner.x.toFixed(1)} ${inner.y.toFixed(1)} L${bark.x.toFixed(1)} ${bark.y.toFixed(1)}`} />
                  <text x={lab.x.toFixed(1)} y={(lab.y + 4).toFixed(1)} textAnchor="middle">
                    {f.code}
                  </text>
                </g>
              );
            })}
            <circle r={PITH - 5} className="ac-pith" />
          </svg>
          <figcaption className="ac-cap" role="status" aria-live="polite">
            <span className="ac-cap-year num">{inspected.year}</span>
            <span className="ac-cap-facts">
              {inspected.papers > 0
                ? t('acad-year-papers', { count: inspected.papers, formatted: n(inspected.papers), defaultValue_one: '{{formatted}} paper', defaultValue: '{{formatted}} papers' })
                : t('acad-year-none', { defaultValue: 'No papers yet' })}
              {inspected.joined > 0 ? ` · ${t('acad-year-joined', { count: inspected.joined, formatted: n(inspected.joined), defaultValue_one: '{{formatted}} fellow appointed', defaultValue: '{{formatted}} fellows appointed' })}` : ''}
              {inspected.references > 0 ? ` · ${t('acad-year-crossed', { defaultValue: '{{pct}}% of references crossed a field', pct: n(pct(inspected.crossings, inspected.references)) })}` : ''}
              {inspected.opened.length > 0 ? ` · ${t('acad-year-opened', { defaultValue: 'Opened: {{fields}}', fields: inspected.opened.map((f) => labels.name(f)).join(', ') })}` : ''}
            </span>
            {inspected.lead ? (
              <PaperLink paper={inspected.lead} className="ac-cap-lead">
                {inspected.lead.title}
              </PaperLink>
            ) : null}
          </figcaption>
          <ul className="ac-key" aria-label={t('ac-key-label', { defaultValue: 'How to read the rings' })}>
            {DIVISION_ORDER.map((d) => (
              <li key={d}>
                <svg viewBox="0 0 22 14" aria-hidden="true">
                  <rect x="1" y="1" width="20" height="12" className={`ac-arc is-${d}`} />
                  <rect x="1" y="1" width="20" height="12" fill={HATCH[d]} />
                </svg>
                {labels.division(d)}
              </li>
            ))}
            <li>
              <svg viewBox="0 0 22 14" aria-hidden="true">
                <path d="M11 14V2" className="ac-crack-key" />
              </svg>
              {t('ac-key-crack', { defaultValue: 'Crack: a field opened (its code)' })}
            </li>
            <li>
              <svg viewBox="0 0 22 14" aria-hidden="true">
                <path d="M11 1L5 13H17Z" className="ac-notch" />
              </svg>
              {t('ac-key-notch', { defaultValue: 'Notch: a fellow appointed' })}
            </li>
          </ul>
        </figure>

        <div className="ac-eras">
          {groups.map((grp, i) => (
            <article key={grp.from} className={`ac-era${i === era ? ' is-now' : ''}`} data-era={i}>
              <p className="ac-era-no">{roman(i + 1)}</p>
              <h3 className="ac-era-years num">{grp.from === grp.to ? grp.from : `${grp.from}–${grp.to}`}</h3>
              <ol className="ac-years">
                {collapseFounding(grp.rows).map((r) => (
                  <li key={r.year} className="ac-year">
                    <button type="button" className="ac-year-n num" onClick={() => setPinned(r.year)} aria-pressed={r.year === inspected.year} aria-label={t('ac-inspect', { defaultValue: 'Show the ring for {{year}}', year: r.year })}>
                      {r.year}
                      {r.through ? <span className="ac-year-to">–{String(r.through).slice(-2)}</span> : null}
                    </button>
                    <span className="ac-year-body">
                      <span className="ac-year-facts">
                        {r.papers > 0
                          ? t('acad-year-papers', { count: r.papers, formatted: n(r.papers), defaultValue_one: '{{formatted}} paper', defaultValue: '{{formatted}} papers' })
                          : t('acad-year-none', { defaultValue: 'No papers yet' })}
                        {r.joined > 0 ? ` · ${t('acad-year-joined', { count: r.joined, formatted: n(r.joined), defaultValue_one: '{{formatted}} fellow appointed', defaultValue: '{{formatted}} fellows appointed' })}` : ''}
                        {r.references > 0 ? ` · ${t('acad-year-crossed', { defaultValue: '{{pct}}% of references crossed a field', pct: n(pct(r.crossings, r.references)) })}` : ''}
                      </span>
                      {r.opened.length > 0 ? <span className="ac-year-opened">{t('acad-year-opened', { defaultValue: 'Opened: {{fields}}', fields: r.opened.map((f) => labels.name(f)).join(', ') })}</span> : null}
                      {r.lead ? (
                        <PaperLink paper={r.lead} className="ac-year-lead">
                          {r.lead.title}
                        </PaperLink>
                      ) : null}
                    </span>
                  </li>
                ))}
              </ol>
            </article>
          ))}
        </div>
      </section>
      </div>

      <section className="ac-annals" aria-labelledby="acad-annals">
        <p className="kicker ac-label">{t('acad-annals-label', { defaultValue: 'The annals' })}</p>
        <h2 className="ac-h2" id="acad-annals">
          {t('acad-annals-title', { defaultValue: 'Every year in one table' })}
        </h2>
        <p className="ac-p">{t('acad-annals-lede', { defaultValue: 'The same record as the hall, read straight down. The leading paper of each year is the one with the highest resonance.' })}</p>
        <div className="ac-table-wrap">
          <table className="ac-table">
            <thead>
              <tr>
                <th scope="col">{t('acad-col-year', { defaultValue: 'Year' })}</th>
                <th scope="col" className="num-col">{t('acad-col-papers', { defaultValue: 'Papers' })}</th>
                <th scope="col" className="num-col">{t('acad-col-total', { defaultValue: 'To date' })}</th>
                <th scope="col" className="num-col">{t('acad-col-fellows', { defaultValue: 'Appointed' })}</th>
                <th scope="col" className="num-col">{t('acad-col-crossed', { defaultValue: 'Crossed' })}</th>
                <th scope="col">{t('acad-col-lead', { defaultValue: 'Leading paper' })}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.year}>
                  <th scope="row" className="num">{r.year}</th>
                  <td className="num num-col">{n(r.papers)}</td>
                  <td className="num num-col">{n(r.total)}</td>
                  <td className="num num-col">{n(r.joined)}</td>
                  <td className="num num-col">{r.references ? `${n(pct(r.crossings, r.references))}%` : '—'}</td>
                  <td>{r.lead ? <PaperLink paper={r.lead}>{r.lead.title}</PaperLink> : <span className="mute">—</span>}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div className="ac-next">
          <SectionLink section="methods" className="btn">
            {t('acad-next-methods', { defaultValue: 'How a paper is admitted' })}
          </SectionLink>
          <Link className="btn-text" to="/rmh-research/archive">
            {t('acad-next-archive', { defaultValue: 'Search the archive' })} <Arrow />
          </Link>
        </div>
      </section>
    </div>
  );
}
