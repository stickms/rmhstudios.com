import { TriangleAlert, OctagonAlert } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { SkeletonText } from '@/components/ui/skeleton';
import type { Tone } from '@/lib/perf/derive';
import { cn } from '@/lib/utils';

/** Ink for a tone, from the site tokens only. */
export function toneClass(tone: Tone): string {
  if (tone === 'danger') return 'text-site-danger';
  if (tone === 'warn') return 'text-site-warning';
  return 'text-site-text';
}

interface KpiProps {
  label: string;
  /** Omit while `loading`. */
  value?: string;
  tone?: Tone;
  hint?: string;
  /** The number has not arrived: the label draws for real, the value is one `t-heading` line box. */
  loading?: boolean;
  /** While loading, hold a `t-meta` line for a hint that comes with the data. */
  hintLoading?: boolean;
}

/**
 * One headline number. A warning or danger tone changes the ink AND adds a glyph
 * with screen-reader text, so the state does not depend on telling amber from red
 * (the same rule `Badge` follows for status variants).
 */
export function Kpi({ label, value, tone = 'none', hint, loading = false, hintLoading = false }: KpiProps) {
  const { t } = useTranslation('f-perf');
  // The value replaces a placeholder the reader saw: it fades in (M9); the label never moved, so it does not.
  const arrival = useArrival(!loading);
  if (loading) {
    return (
      <div className="min-w-0 border-t border-site-border py-3">
        <p className="t-label">{label}</p>
        <SkeletonText variant="t-heading" widths={['6ch']} className="mt-1" />
        {hint ? (
          <p className="t-meta mt-1">{hint}</p>
        ) : hintLoading ? (
          <SkeletonText variant="t-meta" widths={['10ch']} className="mt-1" />
        ) : null}
      </div>
    );
  }
  return (
    <div className="min-w-0 border-t border-site-border py-3">
      <p className="t-label">{label}</p>
      <p className={cn('t-heading mt-1 flex items-center gap-1.5 tabular-nums', toneClass(tone), arrival)}>
        {value}
        {tone === 'warn' && (
          <>
            <TriangleAlert className="size-4 shrink-0" aria-hidden />
            <span className="sr-only">
              {t('tone-warn', {
                defaultValue: 'Warning',
              })}
            </span>
          </>
        )}
        {tone === 'danger' && (
          <>
            <OctagonAlert className="size-4 shrink-0" aria-hidden />
            <span className="sr-only">
              {t('tone-danger', {
                defaultValue: 'Critical',
              })}
            </span>
          </>
        )}
      </p>
      {hint && <p className="t-meta mt-1">{hint}</p>}
    </div>
  );
}

/**
 * A KPI whose label is not known yet either (a diagnostics grid whose tiles come with the payload): the tile's rule,
 * padding and two line boxes, so a grid of them is the loaded grid's height. Prefer `<Kpi loading label=…>` wherever
 * the label is static.
 */
export function KpiSkeleton() {
  return (
    <div aria-hidden className="min-w-0 border-t border-site-border py-3">
      <SkeletonText variant="t-label" widths={['9ch']} />
      <SkeletonText variant="t-heading" widths={['6ch']} className="mt-1" />
    </div>
  );
}
