import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/session/session-context';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { MedCohortBasis, MedSchoolFlowsRes } from '../medschools.contract';
import { cohortQuery, flowsQuery } from '../medschools.queries';
import { FlowSankey } from './charts/FlowSankey';
import { CATEGORY_COLOR } from './charts/chartColors';
import { OtherSchoolsCard } from './OtherSchoolsCard';

/** The data a view draws: the public flows, or the signed-in viewer's nearest members (which adds `mode` and `basis`). */
export type FlowsViewData = MedSchoolFlowsRes & { mode?: 'you' | 'school'; basis?: MedCohortBasis[] };

/** The Sankey draws at most this many destinations; the card beside it lists every one. */
const SANKEY_MAX = 8;

/**
 * "People like you" on the Interviews overview. Signed in with tracker data it is the nearest Admit members to the viewer
 * who interviewed at this school (`me/cohort`, aggregates only); otherwise the public cohort of everyone who did. The
 * public query always runs (it is the same for everyone and is cached), so nothing flickers while the private one lands.
 * Nothing renders while loading or when a request fails.
 */
export function FlowsSection({ slug }: { slug: string }) {
  const { data: session } = useSession();
  const pub = useQuery(flowsQuery(slug, {}));
  const mine = useQuery({ ...cohortQuery(slug, {}), enabled: !!session });
  const data: FlowsViewData | undefined = mine.data && mine.data.mode === 'you' ? mine.data : pub.data;
  return data ? <FlowsView data={data} /> : null;
}

export function FlowsView({ data }: { data: FlowsViewData }) {
  const { t } = useTranslation('medschools');
  const { locale, date } = useLocaleFormat();
  const nf = new Intl.NumberFormat(locale);
  const pf = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 0 });
  const pctText = (pct: number): string => pf.format(pct / 100);
  const you = data.mode === 'you';
  const heading = you
    ? t('flows-you-heading', { defaultValue: 'People like you' })
    : t('flows-heading', { defaultValue: 'Where else these members interviewed' });
  const source = t('flows-source', { defaultValue: 'Reported by Admit.org members, not all applicants.' });
  const outcomeLabel = (type: MedSchoolFlowsRes['outcomes'][number]['eventType']): string =>
    type === 'ACCEPTANCE'
      ? t('flows-outcome-accepted', { defaultValue: 'Accepted' })
      : type === 'WAITLIST'
        ? t('flows-outcome-waitlisted', { defaultValue: 'Waitlisted' })
        : t('flows-outcome-rejected', { defaultValue: 'Rejected' });
  const signal = (b: MedCohortBasis): string =>
    b === 'schools'
      ? t('flows-signal-schools', { defaultValue: 'schools' })
      : b === 'program'
        ? t('flows-signal-program', { defaultValue: 'program' })
        : b === 'timing'
          ? t('flows-signal-timing', { defaultValue: 'interview timing' })
          : t('flows-signal-stats', { defaultValue: 'GPA and MCAT' });

  if (data.base === null) {
    return (
      <section aria-labelledby="medschools-flows" className="medapp-section medapp-section--panel medapp-flowsection">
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
    <section aria-labelledby="medschools-flows" className="medapp-section medapp-section--panel medapp-flowsection">
      <h2 id="medschools-flows" className="medapp-h2">
        {heading}
      </h2>
      <p className="medapp-meta">
        {source}{' '}
        {you
          ? t('flows-you-basis', {
              n: nf.format(data.base),
              signals: new Intl.ListFormat(locale, { style: 'long', type: 'conjunction' }).format(
                (data.basis ?? []).map(signal),
              ),
              defaultValue: 'Closest {{n}} members who interviewed here, ranked on your {{signals}}.',
            })
          : t('flows-base', {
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
          {t('flows-no-edges', { defaultValue: 'No other school has enough reports yet to show.' })}
        </p>
      ) : (
        <div className="medapp-flowlayout">
          <FlowSankey
            edges={data.edges.slice(0, SANKEY_MAX)}
            pctText={pctText}
            label={t('flows-chart-label', {
              defaultValue: 'Share of members who interviewed here and also reported an interview at each school',
            })}
          />
          <OtherSchoolsCard edges={data.edges} />
        </div>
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
