import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { chartVar } from './charts/chartColors';

export interface FlowListEdge {
  slug: string;
  name: string;
  people: number;
  pct: number;
  medianGapDays: number | null;
}

/**
 * The ranked "also interviewed at" rows: school, share, a proportional bar, then the members and when they interviewed
 * there relative to here, in words. It is the Sankey's text alternative and, under 600px, the whole figure (the Sankey is
 * not drawn on a phone). Every number is in the words; the bar is decoration (`aria-hidden`).
 */
export function FlowList({ edges }: { edges: readonly FlowListEdge[] }) {
  const { t } = useTranslation('medschools');
  const { locale } = useLocaleFormat();
  const nf = new Intl.NumberFormat(locale);
  const pf = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 0 });
  const gap = (days: number | null): string | null => {
    if (days === null) return null;
    if (days === 0) return t('flows-gap-same', { defaultValue: 'same day' });
    const n = nf.format(Math.abs(days));
    return days > 0
      ? t('flows-gap-later', {
          count: days,
          n,
          defaultValue_one: '{{n}} day later',
          defaultValue_other: '{{n}} days later',
          defaultValue: '{{n}} days later',
        })
      : t('flows-gap-earlier', {
          count: -days,
          n,
          defaultValue_one: '{{n}} day earlier',
          defaultValue_other: '{{n}} days earlier',
          defaultValue: '{{n}} days earlier',
        });
  };
  return (
    <ul className="medapp-flowlist">
      {edges.map((e, i) => {
        const members = t('flows-members', {
          count: e.people,
          n: nf.format(e.people),
          defaultValue_one: '{{n}} member',
          defaultValue_other: '{{n}} members',
          defaultValue: '{{n}} members',
        });
        const when = gap(e.medianGapDays);
        return (
          <li key={e.slug} className="medapp-flowrow">
            <span className="medapp-flowrow__name">{e.name}</span>
            <span className="medapp-flowrow__pct">{pf.format(e.pct / 100)}</span>
            <span className="medapp-flowrow__bar" aria-hidden="true">
              <span style={{ inlineSize: `${e.pct}%`, background: chartVar(((i % 5) + 1) as 1 | 2 | 3 | 4 | 5) }} />
            </span>
            <span className="medapp-flowrow__meta">{when ? `${members} · ${when}` : members}</span>
          </li>
        );
      })}
    </ul>
  );
}
