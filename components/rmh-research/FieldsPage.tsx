/**
 * RMH Research — /fields, drawn as a map of land. Sheet: ./pages/fields.css (`fm-`).
 *
 * Twelve plots, four continents: every field is a rectangle whose area is its
 * share of the archive's papers, grouped inside its division's rectangle by a
 * squarified treemap (lib/rmh-research/treemap.ts, computed once from the
 * catalogue). Each plot is a link, carries its code, name, count and a
 * sparkline of papers per year, and on pointer or focus raises (an outline and a
 * hatch, not colour alone) and writes its most resonant paper into the caption
 * under the map. Under the map the complete list of fields, by division, is the
 * accessible equivalent. On a phone the map becomes a column of plots whose
 * heights follow their paper counts.
 */
import { useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { fieldStats, papersInField, papersPerYear, resonanceOf, topPapers } from '@/lib/rmh-research/catalog';
import { DIVISIONS, FIELDS, fieldsInDivision } from '@/lib/rmh-research/fields';
import { nestedTreemap } from '@/lib/rmh-research/treemap';
import { DIVISION_FILL, FIELD_DEEP } from '@/lib/rmh-research/palette';
import type { FieldId } from '@/lib/rmh-research/types';
import { Arrow, Crumbs, cssVars, useFieldLabels, useNumber } from './shared';

const W = 1000;
const H = 560;
const TOP = 34;
const SIDE = 5;

/** The map, computed once: each division's box, and each field's box inside it. */
const LAYOUT = nestedTreemap(
  DIVISIONS.map((d) => ({ values: fieldsInDivision(d).map((f) => fieldStats(f.id)?.papers ?? 0) })),
  { x: 0, y: 0, w: W, h: H },
  { top: TOP, side: SIDE },
).map((l, i) => {
  const d = DIVISIONS[i]!;
  return {
    division: d,
    box: l.group,
    fields: fieldsInDivision(d).map((f, k) => ({ field: f, box: l.items[k]! })),
  };
});

const SERIES = new Map(FIELDS.map((f) => [f.id, papersPerYear(papersInField(f.id))]));
const YEARS = (() => {
  const all = [...SERIES.values()].flat();
  return { from: Math.min(...all.map((y) => y.year)), to: Math.max(...all.map((y) => y.year)) };
})();
const PEAK = Math.max(1, ...[...SERIES.values()].flat().map((y) => y.count));

function Spark({ id }: { id: FieldId }) {
  const years = new Map((SERIES.get(id) ?? []).map((y) => [y.year, y.count]));
  const n = YEARS.to - YEARS.from + 1;
  return (
    <svg className="fm-spark" viewBox={`0 0 ${n * 6} 20`} preserveAspectRatio="none" aria-hidden="true">
      {Array.from({ length: n }, (_, i) => {
        const c = years.get(YEARS.from + i) ?? 0;
        return c > 0 ? <rect key={i} x={i * 6 + 0.5} y={20 - (c / PEAK) * 20} width="5" height={(c / PEAK) * 20} /> : <rect key={i} x={i * 6 + 0.5} y="19" width="5" height="1" className="is-none" />;
      })}
    </svg>
  );
}

export default function FieldsPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const labels = useFieldLabels();
  const [hot, setHot] = useState<FieldId | null>(null);
  const hotTop = useMemo(() => (hot ? topPapers(1, hot)[0] : undefined), [hot]);

  const BLURBS = {
    formal: t('fm-blurb-formal', { defaultValue: 'Mathematics, computer science and engineering: the fields that write the tools the others use.' }),
    physical: t('fm-blurb-physical', { defaultValue: 'Physics, chemistry, astronomy and the earth: matter and energy from the bench to the planet.' }),
    life: t('fm-blurb-life', { defaultValue: 'Biology, medicine and neuroscience: living systems, from the cell to the whole person.' }),
    human: t('fm-blurb-human', { defaultValue: 'Psychology and the social sciences: why people do what they do, alone and in groups.' }),
  } as const;

  return (
    <div className="fm">
      <header className="fm-head">
        <Crumbs items={[{ label: t('nav-fields', { defaultValue: 'Fields' }) }]} />
        <h1 className="fm-title settle-title">{t('fld-title', { defaultValue: 'Twelve fields' })}</h1>
        <span className="folio-rule" aria-hidden="true" />
        <p className="fm-lede">
          {t('fld-lede', {
            defaultValue: 'RMH Research publishes in the formal, physical, life and human sciences. Every field has its own papers, its own people and its own r-index.',
          })}
        </p>
      </header>

      <section className="fm-stage" aria-labelledby="fm-map-h">
        <h2 className="fm-sr" id="fm-map-h">
          {t('fm-map-h', { defaultValue: 'The map of fields' })}
        </h2>
        <p className="fm-how">{t('fm-how', { defaultValue: 'Area is the number of papers. Each plot opens its field.' })}</p>
        <div className="fm-map" style={cssVars({ '--ar': `${W} / ${H}`, '--top': TOP / 10, '--side': SIDE / 10 })}>
          {LAYOUT.map(({ division, box, fields }) => (
            <div
              key={division}
              className="fm-div"
              style={cssVars({
                '--x': `${(box.x / W) * 100}%`,
                '--y': `${(box.y / H) * 100}%`,
                '--w': `${(box.w / W) * 100}%`,
                '--h': `${(box.h / H) * 100}%`,
                '--dv': DIVISION_FILL[division],
              })}
            >
              <p className="fm-div-name">{labels.division(division)}</p>
              <ul className="fm-plots">
                {fields.map(({ field, box: b }) => {
                  const s = fieldStats(field.id);
                  const papers = s?.papers ?? 0;
                  return (
                    <li
                      key={field.id}
                      className="fm-cell"
                      style={cssVars({
                        '--px': `${((b.x - box.x - SIDE) / (box.w - 2 * SIDE)) * 100}%`,
                        '--py': `${((b.y - box.y - TOP) / (box.h - TOP - SIDE)) * 100}%`,
                        '--pw': `${(b.w / (box.w - 2 * SIDE)) * 100}%`,
                        '--ph': `${(b.h / (box.h - TOP - SIDE)) * 100}%`,
                        '--n': papers,
                        '--fp': FIELD_DEEP[field.id],
                      })}
                    >
                      <Link
                        className="fm-plot"
                        to="/rmh-research/fields/$fieldId"
                        params={{ fieldId: field.id }}
                        onPointerEnter={() => setHot(field.id)}
                        onPointerLeave={() => setHot(null)}
                        onFocus={() => setHot(field.id)}
                        onBlur={() => setHot(null)}
                      >
                        <span className="fm-code">{field.code}</span>
                        <span className="fm-name">{labels.name(field.id)}</span>
                        <span className="fm-count num">{t('fm-count', { count: papers, formatted: n(papers), defaultValue_one: '{{formatted}} paper', defaultValue: '{{formatted}} papers' })}</span>
                        <Spark id={field.id} />
                      </Link>
                    </li>
                  );
                })}
              </ul>
            </div>
          ))}
        </div>
        <p className="fm-caption" role="status" aria-live="polite">
          {hot && hotTop ? (
            <>
              <span className="fm-cap-k">{labels.name(hot)}</span>
              {t('fm-cap-top', { defaultValue: 'Most resonant: {{title}}, resonance {{score}}.', title: hotTop.title, score: n(resonanceOf(hotTop.id).score) })}
            </>
          ) : (
            t('fm-cap-idle', { defaultValue: 'Point at a plot, or Tab to one, to see the paper in it that travelled furthest.' })
          )}
        </p>
      </section>

      <section className="fm-list" aria-labelledby="fld-all">
        <h2 className="fm-h2" id="fld-all">
          {t('fld-all-title', { defaultValue: 'The complete list' })}
        </h2>
        {DIVISIONS.map((d, i) => (
          <div key={d} className="fm-division">
            <div className="fm-division-head" style={cssVars({ '--dv': DIVISION_FILL[d] })}>
              <p className="fm-division-no num" aria-hidden="true">
                {i + 1}
              </p>
              <h3 className="fm-h3">{labels.division(d)}</h3>
              <p className="fm-division-blurb">{BLURBS[d]}</p>
            </div>
            <div className="fm-cols meta" aria-hidden="true">
              <span>{t('fld-col-code', { defaultValue: 'Code' })}</span>
              <span>{t('fld-col-field', { defaultValue: 'Field' })}</span>
              <span>{t('fld-col-papers', { defaultValue: 'Papers' })}</span>
              <span>{t('fld-col-authors', { defaultValue: 'Authors' })}</span>
              <span>{t('fld-col-active', { defaultValue: 'Active' })}</span>
              <span>{t('fld-col-r', { defaultValue: 'r-index' })}</span>
            </div>
            <ul className="fm-rows">
              {fieldsInDivision(d).map((f) => {
                const s = fieldStats(f.id);
                return (
                  <li key={f.id}>
                    <Link className="fm-row" to="/rmh-research/fields/$fieldId" params={{ fieldId: f.id }}>
                      <span className="fm-rcode">{f.code}</span>
                      <span className="fm-rname">
                        <span className="fm-rtitle">{labels.name(f.id)}</span>
                        <span className="fm-rblurb">{labels.blurb(f.id)}</span>
                      </span>
                      <span className="fm-cell-n">
                        <span className="fm-k">{t('fld-col-papers', { defaultValue: 'Papers' })}</span>
                        <b className="num">{n(s?.papers ?? 0)}</b>
                      </span>
                      <span className="fm-cell-n">
                        <span className="fm-k">{t('fld-col-authors', { defaultValue: 'Authors' })}</span>
                        <b className="num">{n(s?.authors ?? 0)}</b>
                      </span>
                      <span className="fm-cell-n">
                        <span className="fm-k">{t('fld-col-active', { defaultValue: 'Active' })}</span>
                        <span className="num">{s?.span ? `${s.span.from}–${s.span.to}` : '—'}</span>
                      </span>
                      <span className="fm-cell-n">
                        <span className="fm-k">{t('fld-col-r', { defaultValue: 'r-index' })}</span>
                        <b className="num">{n(s?.r ?? 0)}</b>
                      </span>
                      <Arrow />
                    </Link>
                  </li>
                );
              })}
            </ul>
          </div>
        ))}
      </section>
    </div>
  );
}
