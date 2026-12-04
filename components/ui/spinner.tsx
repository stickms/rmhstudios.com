import { useTranslation } from 'react-i18next';
import { cn } from '@/lib/utils';
import { RadialLoader } from '@/components/ui/radial-loader';

interface SpinnerProps {
  /** Pixel size of the spinner (default 24). */
  size?: number;
  className?: string;
  /** What is loading, translated by the caller. Defaults to the translated "Loading…". */
  label?: string;
}

/**
 * Canonical loading spinner (Steel M6: one plain spinner). Replaces the ad-hoc
 * `<Loader2 className="h-6 w-6 animate-spin text-site-accent" />` repeated across feed components so size and colour
 * stay consistent. It renders `RadialLoader`, a ring in the ink colour.
 *
 * A spinner is for a wait with no knowable shape (an action in progress, a full-screen app booting). A list, a table,
 * a grid or a page section loads as a skeleton of its rows instead (docs/page-consistency.md).
 *
 * The default label goes through `t()` here, on the site tier. `RadialLoader` keeps a plain English fallback because it
 * also rides into the game islands (`GameLoadingFallback`), which must not carry react-i18next.
 */
export function Spinner({ size = 24, className, label }: SpinnerProps) {
  const { t } = useTranslation('c-ui');
  return (
    <RadialLoader
      size={size}
      label={label ?? t('loading', { defaultValue: 'Loading…' })}
      className={cn('text-site-accent', className)}
    />
  );
}
