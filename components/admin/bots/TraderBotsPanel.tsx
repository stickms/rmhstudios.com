import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { AdminScroll } from '@/components/admin/AdminRows';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { Spinner } from '@/components/ui/spinner';
import { Handle } from '@/components/ui/handle';
import { RelativeTime } from '@/components/ui/RelativeTime';
import { cn, relativeTimeShort } from '@/lib/utils';
import { api } from '@/lib/contract/client';
import { getAdminBotTradersApi, saveAdminBotTradersApi } from '@/lib/admin/admin-ops.contract';
import type { TraderAdminData } from '@/lib/exchange-bots/admin.server';
import { TRADER_NUMERIC_FIELDS, TRADER_SETTINGS_BOUNDS, type TraderSettings } from '@/lib/exchange-bots/config';

type NumField = (typeof TRADER_NUMERIC_FIELDS)[number];
type Draft = Record<NumField, string>;

const toDraft = (s: TraderSettings): Draft =>
  Object.fromEntries(TRADER_NUMERIC_FIELDS.map((f) => [f, String(s[f])])) as Draft;

/** Null when a field is empty, not a whole number, out of bounds, or the tier mix does not add up to 100. */
function parseDraft(d: Draft, enabled: boolean): TraderSettings | null {
  const out = { enabled } as TraderSettings;
  for (const f of TRADER_NUMERIC_FIELDS) {
    const n = Number(d[f]);
    const { min, max } = TRADER_SETTINGS_BOUNDS[f];
    if (d[f].trim() === '' || !Number.isInteger(n) || n < min || n > max) return null;
    out[f] = n;
  }
  return out.tierSloppyPct + out.tierAveragePct + out.tierSkilledPct === 100 ? out : null;
}

/**
 * /admin/bots, RMexcHange traders: the kill switch (off by default), how many bots trade, their skill mix, the hard
 * caps and the LLM budget, and a table of every trading bot.
 */
export function TraderBotsPanel() {
  const { t } = useTranslation('admin');
  const queryClient = useQueryClient();
  const query = useQuery({ queryKey: QUERY_KEY, queryFn: () => api(getAdminBotTradersApi, { retries: 0 }) });
  if (query.isError)
    return (
      <p className="t-body text-site-danger">
        {t('bot-traders-load-error', { defaultValue: 'Could not load the trader bots.' })}
      </p>
    );
  if (!query.data) return <Spinner />;
  // Keyed on the data, so a save (or a refetch) resets the form to what the server holds.
  return (
    <TraderBotsForm
      key={query.dataUpdatedAt}
      data={query.data}
      onSaved={(d) => queryClient.setQueryData(QUERY_KEY, d)}
    />
  );
}

const QUERY_KEY = ['admin', 'bot-traders'] as const;

function TraderBotsForm({ data, onSaved }: { data: TraderAdminData; onSaved: (d: TraderAdminData) => void }) {
  const { t } = useTranslation('admin');
  const [draft, setDraft] = useState<Draft>(() => toDraft(data.settings));
  const [enabled, setEnabled] = useState(data.settings.enabled);
  const [saving, setSaving] = useState(false);
  const apply = (d: TraderAdminData) => {
    setDraft(toDraft(d.settings));
    setEnabled(d.settings.enabled);
  };

  const parsed = parseDraft(draft, enabled);
  const dirty =
    enabled !== data.settings.enabled || TRADER_NUMERIC_FIELDS.some((f) => Number(draft[f]) !== data.settings[f]);

  const save = async () => {
    if (!parsed) return;
    setSaving(true);
    try {
      onSaved(await api(saveAdminBotTradersApi, { body: parsed }));
      toast.success(t('bot-traders-saved', { defaultValue: 'Saved. The trader bots pick it up within a minute.' }));
    } catch {
      toast.error(t('bot-traders-save-error', { defaultValue: 'Could not save the trader settings.' }));
    } finally {
      setSaving(false);
    }
  };

  const labels: Record<NumField, string> = {
    sharePct: t('bot-traders-share', { defaultValue: '% of the bot pool that trades' }),
    personas: t('bot-traders-personas', { defaultValue: 'New trader personas' }),
    posters: t('bot-traders-posters', { defaultValue: 'Traders who post about trades' }),
    tierSloppyPct: t('bot-traders-tier-sloppy', { defaultValue: 'Sloppy %' }),
    tierAveragePct: t('bot-traders-tier-average', { defaultValue: 'Average %' }),
    tierSkilledPct: t('bot-traders-tier-skilled', { defaultValue: 'Skilled %' }),
    botOrdersPerMin: t('bot-traders-bot-rate', { defaultValue: 'Orders per bot per minute' }),
    maxOpenOrders: t('bot-traders-open-orders', { defaultValue: 'Open orders per bot' }),
    maxPositionPct: t('bot-traders-max-position', { defaultValue: 'Max position, % of equity' }),
    globalOrdersPerMin: t('bot-traders-global-rate', { defaultValue: 'Orders per minute, all bots' }),
    llmCallsPerDay: t('bot-traders-llm', { defaultValue: 'LLM calls per day (0 = 2 per trader)' }),
  };
  const ago = (ts: number, now: number) => relativeTimeShort(ts, now);

  return (
    <section className="min-w-0 space-y-4 border-t border-site-border pt-4">
      <div>
        <h2 className="t-heading text-site-text">{t('bot-traders-title', { defaultValue: 'RMexcHange traders' })}</h2>
        <p className="mt-1 t-body text-site-text-muted">
          {t('bot-traders-intro', {
            defaultValue:
              'Bots trade as ordinary members for liquidity: their own accounts, LLM-chosen strategies from a fixed menu, public data only. {{planned}} traders planned from a pool of {{pool}}; LLM calls today {{used}} of {{budget}}.',
            planned: data.plannedTraders,
            pool: data.poolSize,
            used: data.llmCallsToday,
            budget: data.llmBudget,
          })}
        </p>
      </div>

      <form
        className="space-y-4"
        onSubmit={(e) => {
          e.preventDefault();
          void save();
        }}
      >
        <div className="flex items-center gap-3">
          <Switch id="bot-traders-enabled" checked={enabled} onCheckedChange={setEnabled} />
          <Label htmlFor="bot-traders-enabled">
            {enabled
              ? t('bot-traders-on', { defaultValue: 'Trading is on' })
              : t('bot-traders-off', { defaultValue: 'Trading is off (kill switch)' })}
          </Label>
        </div>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,12rem),1fr))] gap-4">
          {TRADER_NUMERIC_FIELDS.map((f) => {
            const { min, max } = TRADER_SETTINGS_BOUNDS[f];
            const id = `bot-traders-${f}`;
            return (
              <div key={f} className="space-y-1">
                <Label htmlFor={id}>{labels[f]}</Label>
                <Input
                  id={id}
                  type="number"
                  inputMode="numeric"
                  min={min}
                  max={max}
                  step="1"
                  value={draft[f]}
                  onChange={(e) => setDraft({ ...draft, [f]: e.target.value })}
                />
              </div>
            );
          })}
        </div>
        {!parsed ? (
          <p className="t-body text-site-danger">
            {t('bot-traders-invalid', {
              defaultValue: 'Every field needs a whole number in its range, and the tier mix must add up to 100.',
            })}
          </p>
        ) : null}
        <div className="flex justify-end gap-2">
          <Button type="button" variant="ghost" disabled={!dirty || saving} onClick={() => apply(data)}>
            {t('bots-reset', { defaultValue: 'Reset' })}
          </Button>
          <Button type="submit" loading={saving} disabled={!parsed || !dirty}>
            {t('bot-traders-save', { defaultValue: 'Save trader settings' })}
          </Button>
        </div>
      </form>

      {data.traders.length === 0 ? (
        <p className="t-body text-site-text-muted">
          {t('bot-traders-empty', {
            defaultValue: 'No trader bots yet. Turn trading on and they enroll within ten minutes.',
          })}
        </p>
      ) : (
        <AdminScroll label={t('bot-traders-table-label', { defaultValue: 'Trader bots' })}>
          <table className="t-body w-full min-w-[40rem] text-start">
            <thead className="text-site-text-muted">
              <tr className="border-b border-site-border">
                <th className="py-2 pe-3 text-start font-medium">
                  {t('bot-traders-col-bot', { defaultValue: 'Bot' })}
                </th>
                <th className="py-2 pe-3 text-start font-medium">
                  {t('bot-traders-col-tier', { defaultValue: 'Tier' })}
                </th>
                <th className="py-2 pe-3 text-start font-medium">
                  {t('bot-traders-col-strategy', { defaultValue: 'Strategy' })}
                </th>
                <th className="py-2 pe-3 text-end font-medium">
                  {t('bot-traders-col-equity', { defaultValue: 'Equity' })}
                </th>
                <th className="py-2 pe-3 text-end font-medium">{t('bot-traders-col-pnl', { defaultValue: 'P&L' })}</th>
                <th className="py-2 pe-3 text-end font-medium">
                  {t('bot-traders-col-orders', { defaultValue: 'Orders today' })}
                </th>
                <th className="py-2 text-start font-medium">
                  {t('bot-traders-col-revised', { defaultValue: 'Last LLM revision' })}
                </th>
              </tr>
            </thead>
            <tbody>
              {data.traders.map((r) => (
                <tr key={r.botId} className="border-b border-site-border last:border-b-0">
                  <td className="py-2 pe-3">
                    <span className="text-site-text">{r.name ?? r.handle ?? r.botId}</span>
                    {r.handle ? (
                      <span className="ms-1 text-site-text-muted">
                        <Handle handle={r.handle} />
                      </span>
                    ) : null}
                    {r.poster ? (
                      <span className="ms-2 text-site-text-muted">
                        · {t('bot-traders-poster', { defaultValue: 'posts' })}
                      </span>
                    ) : null}
                  </td>
                  <td className="py-2 pe-3">{r.tier}</td>
                  <td className="py-2 pe-3">
                    {r.strategyKind ?? '-'}
                    {r.liquidity ? <span className="ms-1 text-site-text-muted">· LP</span> : null}
                  </td>
                  <td className="py-2 pe-3 text-end tabular-nums">{r.equity ?? '-'}</td>
                  <td
                    className={cn(
                      'py-2 pe-3 text-end tabular-nums',
                      r.pnl === null ? '' : Number(r.pnl) >= 0 ? 'text-site-success' : 'text-site-danger',
                    )}
                  >
                    {r.pnl ?? '-'}
                  </td>
                  <td className="py-2 pe-3 text-end tabular-nums">{r.ordersToday}</td>
                  <td className="py-2">{r.strategyAt ? <RelativeTime date={r.strategyAt} format={ago} /> : '-'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </AdminScroll>
      )}
    </section>
  );
}
