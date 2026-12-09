/**
 * /rmh-datacenter/facilities — the estate as a flat-file drawer of six plan sheets.
 *
 * Every sheet is drawn at ONE scale (1 viewBox unit = 1 metre), so Ashburn's hall is visibly larger than São Paulo's.
 * The plan shows the rack rows with the committed share hatched; the isometric is `hallWireframe`'s projection of the
 * real lofted hull, scaled by its own `scale` so it sits at the same metres-per-unit as the plan. The sort rail reorders
 * the sheets with a FLIP (skipped under reduced motion). The server HTML is complete: every sheet fully drawn and
 * every title-block row in the page.
 */
import { useId, useLayoutEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { CAMPUSES, TOTAL_HALLS, TOTAL_LAND_BANK_MW, TOTAL_MW, type Campus } from '@/lib/datacenter/campuses';
import { hallWireframe } from '@/lib/datacenter/hall-hull';
import { accentVar, planRows } from '@/lib/datacenter/campus-model';
import { DcLink, PanelHead } from './chrome';
import { useCampusNames } from './useCampusNames';
import { useCampusCopy, useCoolingLabels, useSupplyLabels } from './campus-copy';

type SortKey = 'size' | 'pue' | 'opened' | 'committed';

const SORTS: Record<SortKey, (a: Campus, b: Campus) => number> = {
  size: (a, b) => b.megawatts - a.megawatts,
  pue: (a, b) => a.pue - b.pue,
  opened: (a, b) => a.opened - b.opened,
  committed: (a, b) => b.committed - a.committed,
};

/** Sheet drawing area in metres: the plan on top, the isometric under it. */
const SHEET_W = 130;
const SHEET_H = 104;
const PLAN_TOP = 9;
const ISO_BOTTOM = 100;

const wireCache = new Map<string, ReturnType<typeof hallWireframe>>();
function wireOf(c: Campus) {
  let w = wireCache.get(c.id);
  if (!w) {
    w = hallWireframe(c.hall, { bayEvery: 4, runEvery: 4 });
    wireCache.set(c.id, w);
  }
  return w;
}

function HallSheetDrawing({ c, label }: { c: Campus; label: string }) {
  const uid = useId().replace(/:/g, '');
  const wf = wireOf(c);
  const rows = useMemo(() => planRows(c), [c]);
  const [vx, vy, vw, vh] = wf.viewBox.split(/\s+/).map(Number) as [number, number, number, number];
  const isoW = vw * wf.scale;
  const isoH = vh * wf.scale;
  const px = (SHEET_W - c.hall.length) / 2;
  return (
    <svg className="fs-draw" viewBox={`0 0 ${SHEET_W} ${SHEET_H}`} role="img" aria-label={label}>
      <defs>
        <pattern id={`h${uid}`} width="1.6" height="1.6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <line x1="0" y1="0" x2="0" y2="1.6" className="fs-hatch" />
        </pattern>
      </defs>
      <g transform={`translate(${px} ${PLAN_TOP})`}>
        <rect className="fs-wall fs-line" x="0" y="0" width={c.hall.length} height={c.hall.width} pathLength={1} />
        {rows.map((r, i) => (
          <g key={i}>
            <rect className="fs-row fs-line" x={r.x} y={r.y - 0.7} width={r.length} height="1.4" pathLength={1} />
            <rect className="fs-fill" x={r.x} y={r.y - 0.7} width={r.lit} height="1.4" fill={`url(#h${uid})`} />
          </g>
        ))}
        <text className="fs-dim" x={c.hall.length / 2} y={c.hall.width + 5} textAnchor="middle">
          {c.hall.length} m
        </text>
        <text className="fs-dim" x={-2.4} y={c.hall.width / 2} textAnchor="middle" transform={`rotate(-90 -2.4 ${c.hall.width / 2})`}>
          {c.hall.width} m
        </text>
      </g>
      <svg
        x={(SHEET_W - isoW) / 2}
        y={ISO_BOTTOM - isoH}
        width={isoW}
        height={isoH}
        viewBox={`${vx} ${vy} ${vw} ${vh}`}
        overflow="visible"
      >
        {wf.wires.map((w, i) => (
          <polyline
            key={i}
            className="fs-line fs-iso"
            pathLength={1}
            points={w.points}
            fill="none"
            strokeWidth={(0.75 / wf.scale).toFixed(2)}
            strokeOpacity={(w.kind === 'major' ? 1 : 0.7 + 0.3 * w.depth).toFixed(2)}
          />
        ))}
      </svg>
    </svg>
  );
}

/** Arm the draw-in only for a sheet that is below the fold when the page arrives; once, on first entry. */
function useDrawIn(ref: React.RefObject<HTMLElement | null>) {
  const [state, setState] = useState<'drawn' | 'armed' | 'in'>('drawn');
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    if (el.getBoundingClientRect().top < window.innerHeight) return;
    setState('armed');
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setState('in');
          io.disconnect();
        }
      },
      { rootMargin: '0px 0px -10% 0px' },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [ref]);
  return state;
}

function Sheet({ c, n, total }: { c: Campus; n: number; total: number }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const copy = useCampusCopy();
  const cooling = useCoolingLabels();
  const supply = useSupplyLabels();
  const ref = useRef<HTMLLIElement>(null);
  const draw = useDrawIn(ref);
  const pct = Math.round(c.committed * 100);
  return (
    <li ref={ref} id={c.id} className="fs-sheet" data-campus={c.id} data-draw={draw} style={{ '--fs-accent': accentVar(c.id) } as CSSProperties}>
      <DcLink to={`/rmh-datacenter/facilities/${c.id}`} className="fs-link" aria-label={t('fac-open-campus', { defaultValue: 'Open the {{name}} campus', name: names[c.id] })}>
        <span className="fs-head">
          <span className="fs-sheetno">{t('fac-sheet-n', { defaultValue: 'Sheet {{n}} / {{of}}', n: String(n).padStart(2, '0'), of: String(total).padStart(2, '0') })}</span>
          <span className="fs-region">{c.region}</span>
        </span>
        <span className="fs-title">{c.code}</span>
        <span className="fs-city">{names[c.id]}</span>
        <span className="fs-art">
          <HallSheetDrawing
            c={c}
            label={t('fac-hall-label', {
              defaultValue: '{{code}}: a hall {{length}} m long, {{width}} m across and {{height}} m to the roof.',
              code: c.code,
              length: c.hall.length,
              width: c.hall.width,
              height: c.hall.height,
            })}
          />
          <span className="fs-stamp" aria-hidden="true">
            {t('fac-stamp', { defaultValue: 'Committed {{pct}}%', pct })}
          </span>
        </span>
        <span className="fs-block">
          <span className="fs-cell">
            <span className="fs-k">{t('spec-power', { defaultValue: 'Contracted power' })}</span>
            <span className="fs-v">{c.megawatts} MW</span>
          </span>
          <span className="fs-cell">
            <span className="fs-k">{t('spec-pue', { defaultValue: 'PUE (TTM)' })}</span>
            <span className="fs-v">{c.pue.toFixed(2)}</span>
          </span>
          <span className="fs-cell">
            <span className="fs-k">{t('campus-opened', { defaultValue: 'Opened' })}</span>
            <span className="fs-v">{c.opened}</span>
          </span>
          <span className="fs-cell">
            <span className="fs-k">{t('spec-halls', { defaultValue: 'Halls' })}</span>
            <span className="fs-v">{c.halls}</span>
          </span>
        </span>
        <span className="fs-more">
          <span className="fs-more-in">
            <span className="fs-row-spec">
              <span className="fs-k">{t('spec-tier', { defaultValue: 'Design standard' })}</span>
              <span>{c.tier}</span>
            </span>
            <span className="fs-row-spec">
              <span className="fs-k">{t('spec-cooling', { defaultValue: 'Cooling' })}</span>
              <span>{cooling[c.cooling]}</span>
            </span>
            <span className="fs-row-spec">
              <span className="fs-k">{t('campus-supply', { defaultValue: 'Power supply' })}</span>
              <span>{supply[c.supply]}</span>
            </span>
            <span className="fs-row-spec">
              <span className="fs-k">{t('campus-stat-carriers', { defaultValue: 'Carriers' })}</span>
              <span>{c.carriers}</span>
            </span>
            <span className="fs-row-spec">
              <span className="fs-k">{t('spec-certs', { defaultValue: 'Attestations' })}</span>
              <span>{c.certs}</span>
            </span>
            <span className="fs-desc">{copy[c.id].desc}</span>
          </span>
        </span>
      </DcLink>
    </li>
  );
}

/** The section through the five layers between the road and a cabinet. */
function SectionView({ labels }: { labels: string[] }) {
  const bands = labels.length;
  const h = 44;
  return (
    <svg className="fs-section" viewBox={`0 0 600 ${bands * h + 16}`} aria-hidden="true">
      {labels.map((label, i) => {
        const inset = i * 52;
        return (
          <g key={label} transform={`translate(0 ${8 + i * h})`}>
            <rect className="fs-band fs-line" x={inset} y="0" width={600 - inset * 2} height={h - 4} pathLength={1} />
            <line className="fs-door" x1="300" y1={-4} x2="300" y2={h - 4} />
            <text className="fs-band-n" x={inset + 14} y={h / 2 + 3}>{`0${i + 1}`}</text>
            <text className="fs-band-t" x="300" y={h / 2 + 3} textAnchor="middle">
              {label}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

function useLayers() {
  const { t } = useTranslation('c-rmh-datacenter');
  return [
    { code: 'L1 · L2', name: t('sec-perimeter-name', { defaultValue: 'Perimeter and lobby' }), desc: t('sec-perimeter-desc', { defaultValue: 'Anti-ram fencing, vehicle traps and a staffed lobby where every visit is against a named ticket raised at least 24 hours ahead.' }) },
    { code: 'L3', name: t('sec-mantrap-name', { defaultValue: 'Mantrap' }), desc: t('sec-mantrap-desc', { defaultValue: 'A single-occupancy interlock with weight and badge agreement — the door behind you closes before the one in front opens, and tailgating is a physical impossibility rather than a policy.' }) },
    { code: 'L4 · L5', name: t('sec-cage-name', { defaultValue: 'Hall and cage' }), desc: t('sec-cage-desc', { defaultValue: 'Biometric at the hall door and again at your cage, with a 90-day retained camera record covering every aisle and a per-cabinet electronic lock log you can export.' }) },
  ];
}

export default function FacilitiesPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const layers = useLayers();
  const [sort, setSort] = useState<SortKey>('size');
  const list = useRef<HTMLOListElement>(null);
  const rects = useRef(new Map<string, DOMRect>());

  const ordered = useMemo(() => [...CAMPUSES].sort(SORTS[sort]), [sort]);

  // FLIP: remember where each sheet was, and after the reorder play it from there to where it is.
  useLayoutEffect(() => {
    const el = list.current;
    if (!el) return;
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const next = new Map<string, DOMRect>();
    for (const child of Array.from(el.children) as HTMLElement[]) {
      const id = child.dataset.campus!;
      const now = child.getBoundingClientRect();
      next.set(id, now);
      const before = rects.current.get(id);
      if (!reduced && before && (before.left !== now.left || before.top !== now.top) && child.animate) {
        child.animate(
          [{ transform: `translate(${before.left - now.left}px, ${before.top - now.top}px)` }, { transform: 'none' }],
          { duration: 240, easing: 'cubic-bezier(0.2, 0, 0, 1)' },
        );
      }
    }
    rects.current = next;
  }, [ordered]);

  const sorts: { key: SortKey; label: string }[] = [
    { key: 'size', label: t('fac-sort-size', { defaultValue: 'Size' }) },
    { key: 'pue', label: t('fac-sort-pue', { defaultValue: 'PUE' }) },
    { key: 'opened', label: t('fac-sort-opened', { defaultValue: 'Opened' }) },
    { key: 'committed', label: t('fac-sort-committed', { defaultValue: 'Committed' }) },
  ];
  const bandLabels = [
    t('fac-band-perimeter', { defaultValue: 'Perimeter' }),
    t('fac-band-building', { defaultValue: 'Building' }),
    t('fac-band-hall', { defaultValue: 'Hall' }),
    t('fac-band-cage', { defaultValue: 'Cage' }),
    t('fac-band-cabinet', { defaultValue: 'Cabinet' }),
  ];

  return (
    <div className="fs-page">
      <header className="fs-drawer">
        <PanelHead id="facilities" />
        <h1 className="fs-h1">{t('fac-title', { defaultValue: 'Facilities' })}</h1>
        <p className="fs-lede">{t('fac-description', { defaultValue: 'Six campuses we own — halls, power, cooling and committed capacity.' })}</p>
        <dl className="fs-label-line">
          <div>
            <dt>{t('fac-stat-sites', { defaultValue: 'Campuses' })}</dt>
            <dd>{CAMPUSES.length}</dd>
          </div>
          <div>
            <dt>{t('fac-stat-halls', { defaultValue: 'Halls' })}</dt>
            <dd>{TOTAL_HALLS}</dd>
          </div>
          <div>
            <dt>{t('fac-stat-power', { defaultValue: 'Contracted' })}</dt>
            <dd>{TOTAL_MW} MW</dd>
          </div>
          <div>
            <dt>{t('fac-stat-expansion', { defaultValue: 'Land banked' })}</dt>
            <dd>{TOTAL_LAND_BANK_MW} MW</dd>
          </div>
        </dl>
      </header>

      <div className="fs-body">
        <div className="fs-rail" role="group" aria-label={t('fac-sort-label', { defaultValue: 'Order the sheets by' })}>
          <span className="fs-rail-k" aria-hidden="true">
            {t('fac-sort-label', { defaultValue: 'Order the sheets by' })}
          </span>
          {sorts.map((s) => (
            <button key={s.key} type="button" className="fs-sort" aria-pressed={sort === s.key} onClick={() => setSort(s.key)}>
              {s.label}
            </button>
          ))}
          <p className="fs-scale">{t('fac-scale', { defaultValue: 'Every sheet is drawn at the same scale, 1:1000.' })}</p>
        </div>
        <ol ref={list} className="fs-grid">
          {ordered.map((c) => (
            <Sheet key={c.id} c={c} n={CAMPUSES.indexOf(c) + 1} total={CAMPUSES.length} />
          ))}
        </ol>
      </div>

      <section className="fs-security" aria-labelledby="fs-sec-h">
        <div className="fs-sec-copy">
          <p className="dc-label fs-kicker">{t('fac-sec-kicker', { defaultValue: 'Getting in' })}</p>
          <h2 id="fs-sec-h" className="fs-h2">
            {t('fac-sec-heading', { defaultValue: 'Five layers between the road and your cage' })}
          </h2>
          <ol className="fs-layers">
            {layers.map((l) => (
              <li key={l.code}>
                <span className="fs-layer-code">{l.code}</span>
                <h3>{l.name}</h3>
                <p>{l.desc}</p>
              </li>
            ))}
          </ol>
          <p className="fs-note">
            {t('spec-access-value', { defaultValue: 'Five layers, mantrap, biometric at the cage, escorted remote hands 24/7' })}
          </p>
        </div>
        <figure className="fs-fig">
          <SectionView labels={bandLabels} />
          <figcaption>{t('fac-section-caption', { defaultValue: 'Section through the site, road at the top, your cabinet at the bottom.' })}</figcaption>
        </figure>
      </section>

      <section className="fs-cta" aria-labelledby="fs-cta-h">
        <p className="dc-label fs-kicker">{t('fac-cta-kicker', { defaultValue: 'Site tour' })}</p>
        <h2 id="fs-cta-h" className="fs-h2">
          {t('fac-cta-heading', { defaultValue: 'Walk the hall before you sign for it' })}
        </h2>
        <p className="fs-cta-body">
          {t('fac-cta-body', {
            defaultValue:
              'Tours run on weekday mornings at every campus, escorted by the engineer who runs that floor rather than by a salesperson.',
          })}
        </p>
        <div className="fs-actions">
          <DcLink to="/rmh-datacenter/contact" intent="Site tour" className="fs-btn is-solid">
            {t('book-a-tour', { defaultValue: 'Book a tour' })}
          </DcLink>
          <DcLink to="/rmh-datacenter/tour" className="fs-btn">
            {t('fac-tour-online', { defaultValue: 'Take the tour from here first' })}
          </DcLink>
        </div>
      </section>
    </div>
  );
}
