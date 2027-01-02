import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AdminScroll } from '@/components/admin/AdminRows';
import { useArrival } from '@/components/ui/arrive';
import { EmptyState } from '@/components/ui/empty-state';
import { Select } from '@/components/ui/select';
import { SkeletonText } from '@/components/ui/skeleton';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { pageSpeedQueryOptions } from '@/lib/ops/page-speed.queries';
import { SPEED_DAYS, SPEED_DEVICES, type PageVital } from '@/lib/ops/page-speed';
import { cn } from '@/lib/utils';

type Days = (typeof SPEED_DAYS)[number];
type Device = (typeof SPEED_DEVICES)[number];

/** How fast each page was for the people who opened it, slow figures marked against the page's own budget. */
export function SpeedTab() {
  const { t } = useTranslation('f-ops');
  const fmt = useLocaleFormat();
  const [days, setDays] = useState<Days>('7');
  const [device, setDevice] = useState<Device>('all');
  const { data, isPending, isError, isPlaceholderData } = useQuery({
    ...pageSpeedQueryOptions(days, device),
    placeholderData: keepPreviousData,
  });
  const arrival = useArrival(!isPending);

  const deviceName: Record<Device, string> = {
    all: t('speed-device-all', { defaultValue: 'All devices' }),
    mobile: t('speed-device-mobile', { defaultValue: 'Phones' }),
    tablet: t('speed-device-tablet', { defaultValue: 'Tablets' }),
    desktop: t('speed-device-desktop', { defaultValue: 'Desktops' }),
  };
  const columns = [
    { key: 'lcp', label: t('speed-col-lcp', { defaultValue: 'Main content shown' }) },
    { key: 'inp', label: t('speed-col-inp', { defaultValue: 'Answer to a tap' }) },
    { key: 'cls', label: t('speed-col-cls', { defaultValue: 'Layout shift' }) },
    { key: 'ttfb', label: t('speed-col-ttfb', { defaultValue: 'Server answer' }) },
  ] as const;
  const show = (key: (typeof columns)[number]['key'], value: number) => {
    if (key === 'cls') return fmt.number(value, { maximumFractionDigits: 2 });
    return value < 1000
      ? fmt.number(value, { style: 'unit', unit: 'millisecond' })
      : fmt.number(value / 1000, { style: 'unit', unit: 'second', maximumFractionDigits: 1 });
  };
  const figure = (key: (typeof columns)[number]['key'], vital: PageVital | null) => {
    if (!vital) return <span className="text-site-text-muted">{t('speed-none', { defaultValue: 'No data' })}</span>;
    return (
      <>
        <span className={cn(vital.slow && 'font-semibold text-site-danger')}>{show(key, vital.p75)}</span>
        {vital.slow ? (
          <span className="block t-meta text-site-text-muted">
            {t('speed-over', { defaultValue: 'over {{budget}}', budget: show(key, vital.budget) })}
          </span>
        ) : null}
      </>
    );
  };

  return (
    <section className="space-y-3">
      <p className="t-body max-w-prose text-site-text-muted">
        {t('speed-intro', {
          defaultValue:
            'Measured in visitors’ browsers. Three visits in four were this fast or faster. A figure over the page’s budget says so.',
        })}{' '}
        {data?.since ? t('dead-since', { defaultValue: 'Counting since {{date}}.', date: data.since }) : null}
      </p>
      <div className="flex flex-wrap gap-3">
        <Select
          aria-label={t('speed-days', { defaultValue: 'Period' })}
          value={days}
          onChange={(e) => setDays(e.target.value as Days)}
        >
          {SPEED_DAYS.map((d) => (
            <option key={d} value={d}>
              {d === '1'
                ? t('speed-today', { defaultValue: 'Today' })
                : t('speed-last-days', {
                    defaultValue_one: 'Last {{count}} day',
                    defaultValue: 'Last {{count}} days',
                    count: Number(d),
                  })}
            </option>
          ))}
        </Select>
        <Select
          aria-label={t('speed-device', { defaultValue: 'Device' })}
          value={device}
          onChange={(e) => setDevice(e.target.value as Device)}
        >
          {SPEED_DEVICES.map((d) => (
            <option key={d} value={d}>
              {deviceName[d]}
            </option>
          ))}
        </Select>
      </div>
      {isError ? (
        <EmptyState title={t('speed-failed', { defaultValue: 'Could not load page speed.' })} />
      ) : data && data.pages.length === 0 ? (
        <EmptyState description={t('speed-empty', { defaultValue: 'No visits measured in this period.' })} />
      ) : (
        <AdminScroll
          label={t('speed-table-label', { defaultValue: 'Speed by page' })}
          aria-busy={isPending || isPlaceholderData}
        >
          <table className="w-full min-w-[40rem] t-body">
            <thead>
              <tr className="border-b border-site-border text-site-text-muted">
                <th scope="col" className="py-2 pe-3 text-start t-meta">
                  {t('speed-col-page', { defaultValue: 'Page' })}
                </th>
                <th scope="col" className="px-3 py-2 text-end t-meta">
                  {t('speed-col-loads', { defaultValue: 'Loads' })}
                </th>
                {columns.map((column) => (
                  <th key={column.key} scope="col" className="px-3 py-2 text-end t-meta">
                    {column.label}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className={cn('divide-y divide-site-border', arrival, isPlaceholderData && 'opacity-60')}>
              {data
                ? data.pages.map((page) => (
                    <tr key={page.route} className="align-top">
                      <th scope="row" className="py-3 pe-3 text-start font-mono font-normal text-site-text" dir="ltr">
                        {page.route}
                      </th>
                      <td className="px-3 py-3 text-end tabular-nums text-site-text-muted">{fmt.number(page.loads)}</td>
                      {columns.map((column) => (
                        <td key={column.key} className="px-3 py-3 text-end tabular-nums text-site-text">
                          {figure(column.key, page[column.key])}
                        </td>
                      ))}
                    </tr>
                  ))
                : Array.from({ length: 8 }, (_, i) => (
                    <tr key={i} aria-hidden>
                      <td className="py-3" colSpan={6}>
                        <SkeletonText variant="t-body" widths={[i % 2 ? '70%' : '85%']} />
                      </td>
                    </tr>
                  ))}
            </tbody>
          </table>
        </AdminScroll>
      )}
    </section>
  );
}
