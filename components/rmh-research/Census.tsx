/**
 * The census: the four domains as trees, each field a measured stroke whose length is its count of articles in the
 * pulse window, all 26 on one linear scale (one division by the largest count). A field with no count draws the stub
 * and its words, never a length. Each field is a link to its concept page. Shared by the fields page and, in phase B,
 * the home page.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { useFieldNames } from './labels';
import { Branch, formatFigure, Measure, Tee, Tree } from './notation';

export function Census({ counts, headingLevel = 'h3' }: { counts: ReadonlyMap<number, number> | null; headingLevel?: 'h2' | 'h3' }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  const fig = (n: number) => formatFigure(n, i18n.language);
  const base = Math.max(1, ...(counts ? counts.values() : []));
  const H = headingLevel;
  const half = Math.ceil(DOMAINS.length / 2);
  const columns = [DOMAINS.slice(0, half), DOMAINS.slice(half)];
  let order = 0;

  return (
    <div className="fl-census">
      {columns.map((col, ci) => (
        <div key={ci} className="fl-census-col">
          {col.map((d) => {
            const fields = fieldsInDomain(d.id)
              .slice()
              .sort((a, b) => (counts?.get(b.id) ?? -1) - (counts?.get(a.id) ?? -1));
            const sum = counts ? fields.reduce((n, f) => n + (counts.get(f.id) ?? 0), 0) : null;
            return (
              <section key={d.id} className="fl-census-dom" aria-labelledby={`fl-census-${d.id}`}>
                <H id={`fl-census-${d.id}`} className="fl-census-head">
                  <Tee />
                  <span>{names.domain(d.id)}</span>
                  {sum ? (
                    <small className="rr-num">
                      {t('rr-census-sum', { defaultValue: '{{n}} (sum of its fields)', n: fig(sum) })}
                    </small>
                  ) : null}
                </H>
                <Tree className="rr-draw" aria-labelledby={`fl-census-${d.id}`}>
                  {fields.map((f) => {
                    const n = counts?.get(f.id);
                    const name = names.field(f.id);
                    const i = order++;
                    return (
                      <Branch key={f.id} order={i}>
                        <Link
                          to="/rmh-research/fields/$fieldId"
                          params={{ fieldId: f.slug }}
                          className="fl-census-row"
                        >
                          <bdi className="fl-census-name" dir="auto">
                            {name}
                          </bdi>
                          <Measure
                            value={n ?? null}
                            base={base}
                            label={name}
                            showValue={false}
                            uncounted={t('rr-census-uncounted', { defaultValue: 'not counted' })}
                            order={i}
                          />
                          {n != null ? <span className="rr-num fl-census-n">{fig(n)}</span> : null}
                        </Link>
                      </Branch>
                    );
                  })}
                </Tree>
              </section>
            );
          })}
        </div>
      ))}
    </div>
  );
}
