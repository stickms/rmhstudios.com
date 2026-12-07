import { fareBreakdown, formatDistance, formatDuration } from '@/lib/rideshare/geo';
import { rideClassName } from '@/lib/rideshare/classes';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { FareFigure } from './FareFigure';

interface FareBreakdownProps {
  distanceMeters: number | null | undefined;
  durationSeconds: number | null | undefined;
  classId: string;
  /** Compact single-line variant for inline summaries. */
  compact?: boolean;
  /** The itemised rows and note only: the page shows the big figure itself (the rider app's request bar). */
  rowsOnly?: boolean;
}

/**
 * Price visualizer. The estimated fare is the largest thing on the screen; under it the trip is itemised into base,
 * distance and time. Tips are optional, after the ride.
 */
export function FareBreakdown({ distanceMeters, durationSeconds, classId, compact, rowsOnly }: FareBreakdownProps) {
  const { t } = useTranslation('c-rideshare');
  const fmt = useLocaleFormat();
  const fare = fareBreakdown(distanceMeters, durationSeconds, classId);
  // First-strong isolates keep an amount in one piece inside right-to-left text.
  const money = (c: number) => `\u2068${fmt.number(c / 100, { style: 'currency', currency: 'USD' })}\u2069`;

  if (compact) {
    return (
      <span className="inline-flex items-center gap-2">
        <span className="text-sm font-semibold text-site-text">{money(fare.totalCents)}</span>
        <span className="text-xs text-site-text-muted">{t('est', { defaultValue: 'est.' })}</span>
      </span>
    );
  }

  const rows = [
    { label: t('base-fare', { defaultValue: 'Base fare' }), value: fare.baseCents },
    { label: t('distance-label', { defaultValue: 'Distance · {{distance}}', distance: formatDistance(distanceMeters) }), value: fare.distanceCents },
    { label: t('time-label', { defaultValue: 'Time · {{duration}}', duration: formatDuration(durationSeconds) }), value: fare.timeCents },
  ];

  return (
    <section className="rd-fare" data-rows={rowsOnly ? 'only' : undefined} aria-label={t('fare-estimate', { defaultValue: 'Fare estimate' })}>
      {rowsOnly ? null : (
        <>
          <p className="rd-fare-label">
            {t('estimated-fare', { defaultValue: 'Estimated fare' })} · {rideClassName(classId)}
          </p>
          <FareFigure cents={fare.totalCents} />
        </>
      )}
      <dl className="rd-fare-rows">
        {rows.map((r) => (
          <div key={r.label}>
            <dt>{r.label}</dt>
            <dd>{money(r.value)}</dd>
          </div>
        ))}
        {fare.multiplier !== 1 && (
          <div>
            <dt>{t('class-multiplier', { defaultValue: 'Class multiplier' })}</dt>
            <dd>×{fmt.number(fare.multiplier)}</dd>
          </div>
        )}
      </dl>
      <p className="rd-fare-note">{t('charged-after-trip', { defaultValue: 'Charged after your trip · tip optional.' })}</p>
    </section>
  );
}
