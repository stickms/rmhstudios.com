import { useEffect, useState } from 'react';
import { Wallet, Car, Star, TrendingUp, Gift, Building2, ShieldCheck } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { formatDistance } from '@/lib/rideshare/geo';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { rideClassName } from '@/lib/rideshare/classes';
import { SkeletonText } from '@/components/ui/skeleton';
import { api } from '@/lib/contract/client';
import { getDriverEarningsApi, type DriverEarningsView } from '@/lib/rideshare/rideshare.contract';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

export interface EarningsState {
  data: DriverEarningsView | null;
  loading: boolean;
}

/** One read of the driver's earnings, shared by the cockpit's odometer and the logbook that itemises it. */
export function useDriverEarnings(): EarningsState {
  const [data, setData] = useState<DriverEarningsView | null>(null);
  const [loading, setLoading] = useState(true);
  useEffect(() => {
    api(getDriverEarningsApi, { retries: 0 })
      .then((d) => setData(d))
      .catch(() => setData(null))
      .finally(() => setLoading(false));
  }, []);
  return { data, loading };
}

export function DriverEarnings({ state }: { state: EarningsState }) {
  const { t: tr } = useTranslation("c-rideshare");
  const fmt = useLocaleFormat();
  const formatUsd = (cents: number) => fmt.number(cents / 100, { style: 'currency', currency: 'USD' });
  const { data, loading } = state;
  const arrival = useArrival(!loading);

  if (loading) return <EarningsPending />;
  if (!data) {
    // It used to render nothing, so the whole block vanished without a word.
    return (
      <section className={cn('space-y-4', arrival)}>
        <h2 className="site-section-label">{tr("earnings", { defaultValue: "Earnings" })}</h2>
        <p className="t-body text-site-text-muted">
          {tr("earnings-failed", { defaultValue: "Could not load your earnings. Refresh to try again." })}
        </p>
      </section>
    );
  }

  const stats = [
    { icon: Car, label: tr("trips-completed", { defaultValue: "Trips completed" }), value: fmt.number(data.totalTrips), sub: tr("trips-this-week", { defaultValue: "{{n}} this week", n: fmt.number(data.weekTrips) }) },
    { icon: TrendingUp, label: tr("distance-driven", { defaultValue: "Distance driven" }), value: formatDistance(data.totalDistanceMeters), sub: tr("all-time", { defaultValue: "all time" }) },
    {
      icon: Star,
      label: tr("your-rating", { defaultValue: "Your rating" }),
      value: data.ratingAvg != null ? fmt.number(data.ratingAvg, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) : '—',
      sub: tr("rating-count", { defaultValue_one: "{{n}} rating", defaultValue_other: "{{n}} ratings", count: data.ratingCount, n: fmt.number(data.ratingCount) }),
    },
    { icon: Gift, label: tr("tips-earned", { defaultValue: "Tips earned" }), value: formatUsd(data.tipsCents), sub: tr("paid-out-in-full", { defaultValue: "paid out in full" }) },
  ];

  // How the riders' fares split into your take-home, RMH's fee and insurance.
  const breakdown = [
    { icon: Wallet, label: tr("trip-fares", { defaultValue: "Trip fares" }), value: data.grossFaresCents, tone: 'text-site-text' },
    { icon: Building2, label: tr("rmh-studios-fee", { defaultValue: "RMH Studios fee" }), value: -data.serviceFeeCents, tone: 'text-site-text-muted' },
    { icon: ShieldCheck, label: tr("insurance-safety", { defaultValue: "Insurance & safety" }), value: -data.insuranceCents, tone: 'text-site-text-muted' },
    { icon: Gift, label: tr("tips", { defaultValue: "Tips" }), value: data.tipsCents, tone: 'text-site-success' },
  ];

  return (
    <section className={cn('space-y-4', arrival)}>
      <h2 className="site-section-label">{tr("earnings", { defaultValue: "Earnings" })}</h2>

      {/* Earnings headline */}
      <div className="flex items-center justify-between py-5">
        <div className="flex items-center gap-3">
          <div className="flex h-11 w-11 items-center justify-center rounded-site bg-site-success/15 text-site-success">
            <Wallet className="h-5 w-5" />
          </div>
          <div>
            <div className="text-2xl font-semibold text-site-text">{formatUsd(data.earningsCents)}</div>
            <div className="text-xs text-site-text-muted">{tr("total-take-home", { defaultValue: "Total take-home" })}</div>
          </div>
        </div>
        <div className="text-end">
          <div className="text-lg font-semibold text-site-text">{formatUsd(data.weekEarningsCents)}</div>
          <div className="text-xs text-site-text-muted">{tr("this-week", { defaultValue: "this week" })}</div>
        </div>
      </div>

      {/* Payout breakdown */}
      <div className="py-5">
        <h3 className="mb-3 text-sm font-semibold text-site-text">{tr("how-your-pay-adds-up", { defaultValue: "How your pay adds up" })}</h3>
        <dl className="space-y-2">
          {breakdown.map((r) => (
            <div key={r.label} className="flex items-center justify-between text-sm">
              <dt className="flex items-center gap-2 text-site-text-muted">
                <r.icon className="h-3.5 w-3.5" /> {r.label}
              </dt>
              <dd className={r.tone}>{r.value < 0 ? `−${formatUsd(-r.value)}` : formatUsd(r.value)}</dd>
            </div>
          ))}
        </dl>
        <div className="mt-3 flex items-center justify-between border-t border-site-border pt-3">
          <span className="text-base font-semibold text-site-text">{tr("take-home", { defaultValue: "Take-home" })}</span>
          <span className="text-lg font-semibold text-site-success">{formatUsd(data.earningsCents)}</span>
        </div>
      </div>

      {/* Stat grid */}
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {stats.map((s) => (
          <div key={s.label} className="py-5">
            <s.icon className="h-4 w-4 text-site-accent" />
            <div className="mt-2 text-lg font-semibold text-site-text">{s.value}</div>
            <div className="text-xs text-site-text-muted">{s.label}</div>
            <div className="text-xs text-site-text-muted">{s.sub}</div>
          </div>
        ))}
      </div>

      {/* Recent trips */}
      {data.recent.length > 0 && (
        <div>
          <h3 className="mb-2 text-sm font-semibold text-site-text">{tr("recent-trips", { defaultValue: "Recent trips" })}</h3>
          <ul>
            {data.recent.map((t) => (
              <li key={t.id} className="rule-row flex items-center justify-between gap-3 py-4">
                <div className="min-w-0">
                  <div className="flex items-center gap-2 text-sm font-medium text-site-text">
                    {rideClassName(t.rideClass)}
                    {t.ratingByRider != null && (
                      <span className="flex items-center gap-0.5 text-xs text-site-warning">
                        <Star className="h-3 w-3 fill-site-warning" /> {t.ratingByRider}
                      </span>
                    )}
                  </div>
                  <div className="truncate text-xs text-site-text-muted" title={`${t.pickupLabel} → ${t.dropoffLabel}`}>
                    {t.pickupLabel} → {t.dropoffLabel}
                  </div>
                </div>
                <div className="shrink-0 text-right">
                  <div className="text-sm font-semibold text-site-success">{formatUsd(t.driverEarningsCents)}</div>
                  <div className="text-xs text-site-text-muted">
                    {tr("fare-amount", { defaultValue: "{{amount}} fare", amount: formatUsd(t.estimatedFareCents) })}{t.tipCents > 0 ? ' · ' + tr("tip-amount", { defaultValue: "+{{amount}} tip", amount: formatUsd(t.tipCents) }) : ''}
                  </div>
                </div>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}

/**
 * The earnings block before its numbers arrive: the same headline, breakdown and stat grid with their real labels and
 * icons, and each amount a block of its size. It used to be a centred spinner, after which the whole block appeared.
 */
function EarningsPending() {
  const { t: tr } = useTranslation("c-rideshare");
  const breakdown = [
    { icon: Wallet, label: tr("trip-fares", { defaultValue: "Trip fares" }) },
    { icon: Building2, label: tr("rmh-studios-fee", { defaultValue: "RMH Studios fee" }) },
    { icon: ShieldCheck, label: tr("insurance-safety", { defaultValue: "Insurance & safety" }) },
    { icon: Gift, label: tr("tips", { defaultValue: "Tips" }) },
  ];
  const stats = [
    { icon: Car, label: tr("trips-completed", { defaultValue: "Trips completed" }) },
    { icon: TrendingUp, label: tr("distance-driven", { defaultValue: "Distance driven" }) },
    { icon: Star, label: tr("your-rating", { defaultValue: "Your rating" }) },
    { icon: Gift, label: tr("tips-earned", { defaultValue: "Tips earned" }) },
  ];
  return (
    <section
      role="status"
      aria-label={tr("earnings-loading", { defaultValue: "Loading your earnings" })}
      className="space-y-4"
    >
      <h2 className="site-section-label">{tr("earnings", { defaultValue: "Earnings" })}</h2>
      <div className="flex items-center justify-between py-5">
        <div className="flex items-center gap-3">
          <div className="flex h-11 w-11 items-center justify-center rounded-site bg-site-success/15 text-site-success">
            <Wallet aria-hidden className="h-5 w-5" />
          </div>
          <div>
            <SkeletonText variant="t-title" widths={['6rem']} lineClassName="text-2xl" />
            <div className="text-xs text-site-text-muted">{tr("total-take-home", { defaultValue: "Total take-home" })}</div>
          </div>
        </div>
        <div className="text-end">
          <SkeletonText variant="t-heading" widths={['4rem']} lineClassName="justify-end text-lg" />
          <div className="text-xs text-site-text-muted">{tr("this-week", { defaultValue: "this week" })}</div>
        </div>
      </div>
      <div className="py-5">
        <h3 className="mb-3 text-sm font-semibold text-site-text">{tr("how-your-pay-adds-up", { defaultValue: "How your pay adds up" })}</h3>
        <dl className="space-y-2">
          {breakdown.map((r) => (
            <div key={r.label} className="flex items-center justify-between text-sm">
              <dt className="flex items-center gap-2 text-site-text-muted">
                <r.icon aria-hidden className="h-3.5 w-3.5" /> {r.label}
              </dt>
              <dd>
                <SkeletonText variant="t-body" widths={['3.5rem']} lineClassName="justify-end text-sm" />
              </dd>
            </div>
          ))}
        </dl>
        <div className="mt-3 flex items-center justify-between border-t border-site-border pt-3">
          <span className="text-base font-semibold text-site-text">{tr("take-home", { defaultValue: "Take-home" })}</span>
          <SkeletonText variant="t-heading" widths={['4.5rem']} lineClassName="justify-end text-lg" />
        </div>
      </div>
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {stats.map((st) => (
          <div key={st.label} className="py-5">
            <st.icon aria-hidden className="h-4 w-4 text-site-accent" />
            <SkeletonText variant="t-heading" widths={['3rem']} className="mt-2" lineClassName="text-lg" />
            <div className="text-xs text-site-text-muted">{st.label}</div>
            <SkeletonText variant="t-meta" widths={['5rem']} lineClassName="text-xs" />
          </div>
        ))}
      </div>
    </section>
  );
}
