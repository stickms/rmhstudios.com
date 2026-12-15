/** Small pieces every tracker page uses: figures, W/L tiles, window tabs, loading and error panels, glyphs. */
import { Tabs } from '@/components/ui/tabs';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useSession } from '@/components/session/session-context';
import type { ImpactMode } from '@features/deadlock/engine/impact';
import type { WindowKey } from '@features/deadlock/engine/types';

export interface FigureProps {
  label: string;
  value: ReactNode;
  sub?: ReactNode;
  tone?: 'lead' | 'souls';
}

export function Figures({ items, label }: { items: FigureProps[]; label: string }) {
  return (
    <dl className="dl-figures" aria-label={label}>
      {items.map((f) => (
        <div key={f.label} className={f.tone ? `dl-figure dl-figure--${f.tone}` : 'dl-figure'}>
          <dt className="dl-label">{f.label}</dt>
          <dd className="dl-figure__value">{f.value}</dd>
          {f.sub != null && <dd className="dl-figure__sub">{f.sub}</dd>}
        </div>
      ))}
    </dl>
  );
}

/** The last results as W and L tiles, newest first. The letter is the result; the colour only repeats it. */
export function FormStrip({ form }: { form: boolean[] }) {
  const { t } = useTranslation('deadlock');
  if (!form.length) return <span className="dl-muted">{t('form-none', { defaultValue: 'No games yet' })}</span>;
  const w = t('form-w', { defaultValue: 'W' });
  const l = t('form-l', { defaultValue: 'L' });
  const wins = form.filter(Boolean).length;
  return (
    <span
      className="dl-form"
      role="img"
      aria-label={t('form-label', {
        defaultValue: 'Last {{n}} games, newest first, {{wins}} won and {{losses}} lost',
        n: form.length,
        wins,
        losses: form.length - wins,
      })}
    >
      {form.map((won, i) => (
        <span
          key={i}
          className={won ? 'dl-form__tile dl-form__tile--w' : 'dl-form__tile dl-form__tile--l'}
          style={{ '--i': Math.min(i, 20) } as CSSProperties}
          aria-hidden="true"
        >
          {won ? w : l}
        </span>
      ))}
    </span>
  );
}

export function useWindowLabels(): Record<WindowKey, string> {
  const { t } = useTranslation('deadlock');
  return {
    today: t('window-today', { defaultValue: 'Today' }),
    week: t('window-week', { defaultValue: '7 days' }),
    month: t('window-month', { defaultValue: '30 days' }),
    all: t('window-all', { defaultValue: 'All time' }),
  };
}

export function WindowTabs({ value, onChange }: { value: WindowKey; onChange: (w: WindowKey) => void }) {
  const { t } = useTranslation('deadlock');
  const labels = useWindowLabels();
  const keys: WindowKey[] = ['today', 'week', 'month', 'all'];
  return (
    <Tabs
      size="sm"
      className="dl-window-tabs"
      aria-label={t('window-label', { defaultValue: 'Time window' })}
      value={value}
      onChange={(id) => onChange(id as WindowKey)}
      tabs={keys.map((k) => ({ id: k, label: labels[k] }))}
    />
  );
}

export function Loading({ rows = 3, label }: { rows?: number; label?: string }) {
  const { t } = useTranslation('deadlock');
  return (
    <div className="dl-grid" aria-busy="true" aria-label={label ?? t('loading', { defaultValue: 'Loading' })}>
      {Array.from({ length: rows }, (_, i) => (
        <div key={i} className="dl-skel" />
      ))}
    </div>
  );
}

export function ErrorPanel({ error, onRetry }: { error: unknown; onRetry?: () => void }) {
  const { t } = useTranslation('deadlock');
  const refusal = useRefusalText();
  return (
    <div className="dl-panel dl-error dl-empty" role="alert">
      <h2>{t('error-title', { defaultValue: 'The line went dead' })}</h2>
      <p>{refusal(error)}</p>
      {onRetry && (
        <button type="button" className="dl-btn" onClick={onRetry}>
          {t('retry', { defaultValue: 'Try again' })}
        </button>
      )}
    </div>
  );
}

export function signed(n: number, fmt: (n: number) => string): string {
  return n > 0 ? `+${fmt(n)}` : fmt(n);
}

export function useIsAdmin(): boolean {
  const { data } = useSession();
  return Boolean((data?.user as { isAdmin?: boolean } | undefined)?.isAdmin);
}

/** The kinds of game impact weighs apart, as words in a sentence. */
export function useModeNames(): Record<ImpactMode, string> {
  const { t } = useTranslation('deadlock');
  return {
    ranked: t('kind-ranked', { defaultValue: 'ranked' }),
    unranked: t('kind-unranked', { defaultValue: 'unranked' }),
    brawl: t('kind-brawl', { defaultValue: 'Street Brawl' }),
  };
}
