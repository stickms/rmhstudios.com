/** Short-sale margin on screen: the near-buy-in banner, and the Account view's margin section. */
import { useTranslation } from 'react-i18next';
import { Definition, Definitions, Section } from '@/components/ui/rules';
import { formatDec } from '@features/rmexchange/engine/decimal';
import { selectMaintenance, selectMarginStatus, selectShortValue } from '@features/rmexchange/engine/live-account';
import { useExchange, Num } from './context';

const DAY_MS = 86_400_000;

/** A warning when equity nears (or fell under) maintenance, and a notice of a buy-in in the last day. */
export function MarginBanner() {
  const { t } = useTranslation('rmexchange');
  const status = useExchange(selectMarginStatus);
  const buyIn = useExchange((s) => s.account?.lastBuyIn);
  const recent = buyIn && Date.now() - buyIn.ts < DAY_MS ? buyIn : null;
  if (status !== 'warning' && status !== 'buy_in' && !recent) return null;
  return (
    <div role="status" data-rmx-margin-banner="" className="t-meta flex flex-col gap-1 rounded-site-sm border border-site-danger/40 bg-site-danger/10 px-2.5 py-2 text-site-text">
      {(status === 'warning' || status === 'buy_in') && (
        <p>
          <strong className="text-site-danger">{t('margin.nearTitle', { defaultValue: 'Close to a buy-in.' })}</strong>{' '}
          {t('margin.nearBody', {
            defaultValue: 'Your equity is near 30% of your shorts’ value. Below it the exchange buys your shorts back at market.',
          })}
        </p>
      )}
      {recent && (
        <p>
          {t('margin.boughtIn', {
            defaultValue: 'Bought in: {{qty}} {{symbol}} covered at market (mark {{mark}}).',
            qty: recent.qty,
            symbol: recent.symbol,
            mark: formatDec(recent.mark, 2),
          })}
        </p>
      )}
    </div>
  );
}

export function MarginSection() {
  const { t } = useTranslation('rmexchange');
  const account = useExchange((s) => s.account);
  // At live prices; the rest of the section changes only with the account itself.
  const shortValue = useExchange(selectShortValue);
  const maintenance = useExchange(selectMaintenance);
  const status = useExchange(selectMarginStatus) ?? 'none';
  if (!account || account.marginUsed === undefined) return null;
  const statusLabel = {
    none: t('margin.statusNone', { defaultValue: 'No shorts' }),
    ok: t('margin.statusOk', { defaultValue: 'OK' }),
    warning: t('margin.statusWarning', { defaultValue: 'Close to a buy-in' }),
    buy_in: t('margin.statusBuyIn', { defaultValue: 'Being bought in' }),
  }[status];
  return (
    <Section title={t('margin.title', { defaultValue: 'Margin' })}>
      <Definitions>
        <Definition label={t('margin.used', { defaultValue: 'Locked for shorts' })}>
          <Num>{formatDec(account.marginUsed, 2)}</Num>
        </Definition>
        <Definition label={t('margin.available', { defaultValue: 'Free cash' })}>
          <Num>{formatDec(account.available, 2)}</Num>
        </Definition>
        <Definition label={t('margin.shortValue', { defaultValue: 'Shorts’ market value' })}>
          <Num>{formatDec(shortValue, 2)}</Num>
        </Definition>
        <Definition label={t('margin.maintenance', { defaultValue: 'Maintenance (equity needed)' })}>
          <Num>{formatDec(maintenance, 2)}</Num>
        </Definition>
        <Definition label={t('margin.status', { defaultValue: 'Status' })}>
          <span data-rmx-margin-status={status} className={status === 'warning' || status === 'buy_in' ? 'text-site-danger' : undefined}>
            {statusLabel}
          </span>
        </Definition>
        <Definition label={t('margin.borrowFees', { defaultValue: 'Borrow fees this season' })}>
          <Num>{formatDec(account.borrowFees, 2)}</Num>
        </Definition>
      </Definitions>
      <p className="t-meta text-site-text-muted">
        {t('margin.rules', {
          defaultValue:
            'A sell beyond what you hold opens a short. It needs 150% of its value: the proceeds plus 50% from free cash, locked until you cover. If your equity falls below 30% of your shorts’ value, the exchange cancels your open orders and buys the shorts back at market. Shorts pay {{rate}}% of their value a day.',
          rate: account.borrowRatePct ? Number(account.borrowRatePct).toString() : '0.02',
        })}
      </p>
    </Section>
  );
}
