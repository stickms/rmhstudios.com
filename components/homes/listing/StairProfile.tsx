/**
 * RMHHomes, listing: the price as a stair. Every change is a step down or up; the list under it is the same data as
 * text (the drawing is decoration). Nothing is drawn when the price has never changed: a line says so.
 */
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { apiQuery } from '@/lib/contract/client';
import { getHomeListingPricesApi } from '@/lib/homes/prices.contract';
import { buildStair, stairPath } from '@/lib/homes/stair';
import { formatUsd } from '@/components/homes/PriceHistory';

export function StairProfile({ listingId, createdAt }: { listingId: string; createdAt: string }) {
  const { t, i18n } = useTranslation('c-homes');
  const locale = i18n.language || 'en';
  const q = useQuery(apiQuery(getHomeListingPricesApi, { params: { id: listingId } }));
  const changes = q.data?.changes ?? [];
  const stair = buildStair(
    changes.map((c) => ({ changedAt: c.changedAt, oldPrice: c.oldPrice, newPrice: c.newPrice })),
    Date.parse(createdAt),
    Date.now(),
  );
  const date = new Intl.DateTimeFormat(locale, { dateStyle: 'medium' });
  const pct = (n: number) =>
    new Intl.NumberFormat(locale, { style: 'percent', maximumFractionDigits: 1, signDisplay: 'exceptZero' }).format(n / 100);

  return (
    <section className="lp-stair" aria-labelledby="lp-stair-h">
      <h2 id="lp-stair-h" className="lp-h">
        {t('stair-title', { defaultValue: 'Price history' })}
      </h2>
      {q.isPending ? (
        <p className="lp-quiet" aria-busy="true">
          &nbsp;
        </p>
      ) : q.isError ? (
        <p className="lp-quiet" role="status">
          {t('stair-error', { defaultValue: 'Could not load the price history.' })}
        </p>
      ) : !stair ? (
        <p className="lp-quiet">{t('stair-none', { defaultValue: 'The price has not changed since it was listed.' })}</p>
      ) : (
        <>
          <svg className="lp-stair-svg" viewBox="0 0 320 80" preserveAspectRatio="none" aria-hidden="true">
            <path
              d={stairPath(stair, 320, 80)}
              fill="none"
              stroke="currentColor"
              strokeWidth="2"
              vectorEffect="non-scaling-stroke"
              strokeLinejoin="round"
            />
          </svg>
          <ul className="lp-stair-list">
            {changes.map((c) => (
              <li key={c.id}>
                <time dateTime={c.changedAt}>{date.format(new Date(c.changedAt))}</time>
                <span dir="ltr">
                  {formatUsd(c.oldPrice, locale)} {'→'} {formatUsd(c.newPrice, locale)}
                </span>
                <b className={c.percent < 0 ? 'is-down' : 'is-up'}>{pct(c.percent)}</b>
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}
