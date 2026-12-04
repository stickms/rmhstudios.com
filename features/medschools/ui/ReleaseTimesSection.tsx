import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useLiveNow } from '@/components/ui/RelativeTime';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import type { MedProgramFilter } from '../medschools.contract';
import type { MedReleaseTimesRes, MedReleaseTypeDto } from '../release-times.contract';
import { releaseTimesQuery } from '../release-times.queries';
import { useMedLabels } from './labels';
import { StatusIcon } from './status/StatusIcon';
import { StatusText } from './status/StatusText';
import { statusOfEvent } from './status/status';
import { windowText, zoneShortName } from './release-times';

/**
 * "Favourite times" on the Interviews overview (owner 2026-12-04): for each result type, the time of day the school's
 * results usually arrive, from the times members reported them (`engine/release-times.ts` finds the bulk of the noisy
 * self-reports). Interview invites first, the rest after. The server renders the school's own clock with its zone
 * named; after hydration every time is on the reader's clock and the note says which zone that is. Hidden while
 * loading, on an error, and when no type has enough timed reports.
 */
export function ReleaseTimesSection({ slug, program }: { slug: string; program: MedProgramFilter }) {
  const query = useQuery(releaseTimesQuery(slug, { program }));
  return query.data ? <ReleaseTimesView data={query.data} /> : null;
}

export function ReleaseTimesView({ data, readerZone }: { data: MedReleaseTimesRes; readerZone?: string }) {
  const { t } = useTranslation('medschools');
  const { locale } = useLocaleFormat();
  const { eventLabel } = useMedLabels();
  // Null on the server and the hydrating render (the school's clock), then the shared clock (the reader's), which also
  // keeps "today", the day a time is converted on and so its daylight saving, from going stale.
  const live = useLiveNow();
  const client = live !== null;
  const now = new Date(live ?? Date.now());
  const shown = data.types.filter((x) => x.verdict !== 'thin');
  if (shown.length === 0) return null;

  // The server, and the hydrating render, use the school's clock; the client then switches to the reader's.
  const zone = client ? readerZone : data.zone;
  const zoneName = zoneShortName(now, locale, zone);
  const pf = new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 0 });
  const nf = new Intl.NumberFormat(locale);

  const row = (x: MedReleaseTypeDto) => {
    const status = statusOfEvent(x.eventType);
    return (
      <li key={x.eventType} className="medapp-release__row">
        <span className="medapp-release__type">
          <StatusIcon status={status} size="sm" />
          <StatusText status={status}>{eventLabel(x.eventType)}</StatusText>
        </span>
        {x.verdict === 'spread' ? (
          <p className="medapp-meta medapp-release__spread">
            {t('release-spread', { defaultValue: 'No favorite time: reports are spread through the day' })}
          </p>
        ) : (
          <ul className="medapp-release__windows">
            {x.windows.map((w) => {
              const text = windowText(w, data.zone, now, locale, zone);
              return (
                <li key={`${w.start}-${w.end}`}>
                  <span className="medapp-release__time" dir="auto">
                    {text.around
                      ? t('release-around', { defaultValue: 'Around {{time}}', time: text.main })
                      : text.main}
                  </span>
                  <span className="medapp-meta">
                    {[
                      text.around ? null : t('release-peak', { defaultValue: 'most around {{time}}', time: text.peak }),
                      t('release-share', {
                        defaultValue: '{{pct}} of reports',
                        pct: pf.format(w.share),
                      }),
                      t('release-days', {
                        count: w.days,
                        n: nf.format(w.days),
                        defaultValue_one: 'seen on {{n}} day',
                        defaultValue_other: 'seen on {{n}} days',
                        defaultValue: 'seen on {{n}} days',
                      }),
                    ]
                      .filter(Boolean)
                      .join(' · ')}
                  </span>
                </li>
              );
            })}
          </ul>
        )}
      </li>
    );
  };

  return (
    <section aria-labelledby="medschools-release" className="medapp-section medapp-section--panel">
      <h2 id="medschools-release" className="medapp-h2">
        {t('release-heading', { defaultValue: 'Favorite times' })}
      </h2>
      <p className="medapp-meta">
        {client
          ? t('release-intro-local', {
              defaultValue: 'When results usually arrive, in your time ({{zone}}).',
              zone: zoneName,
            })
          : t('release-intro-school', {
              defaultValue: "When results usually arrive, on the school's clock ({{zone}}).",
              zone: zoneName,
            })}{' '}
        {t('release-method', {
          defaultValue:
            'Found from the times members reported them, so they run a little after the email. Last {{n}} cycles; Admit.org and Student Doctor Network.',
          n: nf.format(data.cycles.length),
        })}
      </p>
      <ul className="medapp-list medapp-release">{shown.map(row)}</ul>
    </section>
  );
}
