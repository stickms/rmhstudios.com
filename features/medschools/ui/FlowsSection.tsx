import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { MedSchoolFlowsRes } from '../medschools.contract';
import { flowsQuery } from '../medschools.queries';
import { CATEGORY_COLOR } from './charts/chartColors';
import { DataTable } from './charts/ChartFrame';
import { FlowSankey } from './charts/FlowSankey';

/**
 * The Interviews overview's "also interviewed at" section: a Sankey of where this school's reporting Admit.org members
 * also reported an interview, the same numbers as a table, and when this school's interviews were reported by week.
 * Public and user-independent; the server already hid every pair, base and week under 4 members. Nothing renders
 * while loading or when the request fails.
 */
export function FlowsSection({ slug }: { slug: string }) {
  const q = useQuery(flowsQuery(slug, {}));
  return q.data ? <FlowsView data={q.data} /> : null;
}

export function FlowsView({ data }: { data: MedSchoolFlowsRes }) {
  const { t } = useTranslation('medschools');
  const { locale, date } = useLocaleFormat();
  const nf = new Intl.NumberFormat(locale);
  const pf = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 0 });
  const pctText = (pct: number): string => pf.format(pct / 100);
  const outcomeLabel = (type: MedSchoolFlowsRes['outcomes'][number]['eventType']): string =>
    type === 'ACCEPTANCE'
      ? t('flows-outcome-accepted', { defaultValue: 'Accepted' })
      : type === 'WAITLIST'
        ? t('flows-outcome-waitlisted', { defaultValue: 'Waitlisted' })
        : t('flows-outcome-rejected', { defaultValue: 'Rejected' });
  const heading = t('flows-heading', { defaultValue: 'Where else these members interviewed' });
  const source = t('flows-source', { defaultValue: 'Reported by Admit.org members, not all applicants.' });

  if (data.base === null) {
    return (
      <section aria-labelledby="medschools-flows" className="medapp-section medapp-section--panel">
        <h2 id="medschools-flows" className="medapp-h2">
          {heading}
        </h2>
        <p className="medapp-meta">{source}</p>
        <p className="medapp-text">
          {t('flows-empty', { defaultValue: 'Not enough reports yet to show where members also interviewed.' })}
        </p>
      </section>
    );
  }

  const maxWeek = Math.max(1, ...data.weeks.map((w) => w.people));
  return (
    <section aria-labelledby="medschools-flows" className="medapp-section medapp-section--panel">
      <h2 id="medschools-flows" className="medapp-h2">
        {heading}
      </h2>
      <p className="medapp-meta">
        {source}{' '}
        {t('flows-base', {
          count: data.base,
          n: nf.format(data.base),
          year: String(data.cycleYear),
          defaultValue_one: '{{n}} member reported an interview here in the {{year}} cycle.',
          defaultValue_other: '{{n}} members reported an interview here in the {{year}} cycle.',
          defaultValue: '{{n}} members reported an interview here in the {{year}} cycle.',
        })}
      </p>
      {data.edges.length === 0 ? (
        <p className="medapp-text">
          {t('flows-no-edges', {
            defaultValue: 'No other school has enough reports yet to show.',
          })}
        </p>
      ) : (
        <>
          <FlowSankey
            edges={data.edges}
            pctText={pctText}
            label={t('flows-chart-label', {
              defaultValue: 'Share of members who interviewed here and also reported an interview at each school',
            })}
          />
          <DataTable
            head={[
              t('flows-col-school', { defaultValue: 'School' }),
              t('flows-col-share', { defaultValue: 'Share of members' }),
              t('flows-col-members', { defaultValue: 'Members' }),
              t('flows-col-gap', { defaultValue: 'Median gap in days (negative = earlier)' }),
            ]}
            rows={data.edges.map((e) => [
              e.name,
              pctText(e.pct),
              nf.format(e.people),
              e.medianGapDays === null ? '' : String(e.medianGapDays),
            ])}
          />
        </>
      )}
      {data.outcomes.length > 0 ? (
        <>
          <h3 className="medapp-h3">{t('flows-outcomes-heading', { defaultValue: 'Where these members stand' })}</h3>
          <dl className="medapp-defs">
            {data.outcomes.map((o) => (
              <div key={o.eventType}>
                <dt>{outcomeLabel(o.eventType)}</dt>
                <dd>
                  {t('flows-outcome-value', {
                    defaultValue: '{{n}} members ({{pct}})',
                    n: nf.format(o.people),
                    pct: pctText(o.pct),
                  })}
                </dd>
              </div>
            ))}
          </dl>
        </>
      ) : null}
      {data.weeks.length > 0 ? (
        <>
          <h3 className="medapp-h3">
            {t('flows-weeks-heading', { defaultValue: 'When members here reported interviews' })}
          </h3>
          <ul className="medapp-flow-weeks">
            {data.weeks.map((w) => (
              <li key={w.weekStart}>
                <span>
                  {t('flows-week-of', {
                    defaultValue: 'Week of {{date}}',
                    date: date(new Date(`${w.weekStart}T00:00:00Z`), {
                      month: 'short',
                      day: 'numeric',
                      timeZone: 'UTC',
                    }),
                  })}
                </span>
                <span className="medapp-bar-track" aria-hidden="true">
                  <span
                    style={{
                      inlineSize: `${Math.round((w.people / maxWeek) * 100)}%`,
                      background: CATEGORY_COLOR.INTERVIEW,
                    }}
                  />
                </span>
                <span>{nf.format(w.people)}</span>
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </section>
  );
}
