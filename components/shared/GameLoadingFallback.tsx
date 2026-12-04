import { useTranslation } from 'react-i18next';
import { RadialLoader } from '@/components/ui/radial-loader';

export interface GameLoadingFallbackProps {
  /**
   * Page background to hold while the app's own chunk loads. Defaults to the
   * app tier's ground (`--app-bg`) inside an `.app-theme`, so RMH Music's paper
   * or RMHbox's palette holds while their pages load; outside one (a game, an
   * island) it is the dark ground most games paint. Pass the app's actual
   * background for a route that is neither (RMHCalculator's white UI, Daily
   * Puzzles' paper ground).
   */
  background?: string;
  /** Ink for the spinner + label. Defaults to the app tier's text, else white, to match `background`. */
  foreground?: string;
}

/**
 * Loading takeover for lazily-loaded games and full-screen apps.
 *
 * This used to be an unconditional `bg-black h-screen` sheet regardless of what
 * was loading behind it, so the light-grounded apps opened with a hard flash of
 * black before their own UI appeared. The colours are parameters now and each
 * such route passes its own — the fallback should read as the app arriving, not
 * as a different app. Inside the app tier it now follows the app's own tokens
 * by default, so the light-themed apps no longer have to remember to.
 */
export function GameLoadingFallback({
  // The fallbacks are the island document's frame (lib/islands/document.server.ts), which draws the same black and
  // white before any script runs, so an island's first paint and this fallback still agree.
  background = 'var(--app-bg, #000000)',
  foreground = 'var(--app-text, #ffffff)',
}: GameLoadingFallbackProps = {}) {
  const { t } = useTranslation('shared');
  return (
    <div
      className="app-ground flex w-full items-center justify-center"
      style={{ backgroundColor: background, color: foreground }}
      role="status"
    >
      <div className="flex flex-col items-center gap-4">
        <RadialLoader size={32} decorative />
        <p
          className="text-sm"
          style={{ color: 'color-mix(in srgb, currentColor 70%, transparent)' }}
        >
          {t('loading', { defaultValue: 'Loading…' })}
        </p>
      </div>
    </div>
  );
}
