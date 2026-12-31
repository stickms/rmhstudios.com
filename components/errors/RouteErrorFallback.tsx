import { useCallback, useEffect, useRef } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { RotateCw } from 'lucide-react';
import { Astray } from '@/components/errors/Astray';
import { HttpError } from '@/lib/http';
import { reportClientError } from '@/lib/client-errors';
import { isStaleBuildError, reloadForStaleBuild } from '@/lib/stale-build';
import { isTransientError } from '@/lib/transient-error';

const AUTO_RETRY_KEY = 'rmh:route-error-retry-at';
const AUTO_RETRY_GUARD_MS = 30_000;
const AUTO_RETRY_DELAY_MS = 1500;

interface RouteErrorFallbackProps {
  error?: unknown;
  reset?: () => void;
  info?: { componentStack?: string };
}

/**
 * Friendly, theme-aware, mobile-friendly fallback used as a route
 * `errorComponent`. Reports the error once on mount, then offers the user a way
 * to recover (retry / go somewhere near / search) instead of leaving a blank or
 * broken shell. The design is `Astray`'s, which the Rust pages share.
 */
export function RouteErrorFallback({ error, reset, info }: RouteErrorFallbackProps) {
  const { t } = useTranslation('c-ui');
  const router = useRouter();
  const resetRef = useRef(reset);
  resetRef.current = reset;

  // The boundary's `reset` only re-renders; a loader error stays on the match
  // and is simply re-thrown. The route has to be reloaded too, or "Try again"
  // can never succeed.
  const retry = useCallback(() => {
    void router
      .invalidate()
      .catch(() => {})
      .finally(() => resetRef.current?.());
  }, [router]);

  useEffect(() => {
    // The payload carries the page URL, so route + message reach the admin
    // Insights -> Errors inbox.
    reportClientError(error, { source: 'route-error', componentStack: info?.componentStack });
    // A chunk deleted by a deploy (React.lazy, a split loader) lands here, where
    // "Try again" would only refetch the same dead URL. Reload onto the current
    // build instead; the guard lets a genuinely broken chunk fall through to this
    // page rather than looping.
    if (isStaleBuildError(error)) {
      reloadForStaleBuild();
      return;
    }
    // A dropped connection or gateway blip usually succeeds a moment later:
    // retry once on our own (bounded per tab) before asking the user to.
    if (!resetRef.current || !isTransientError(error)) return;
    try {
      const last = Number(sessionStorage.getItem(AUTO_RETRY_KEY) ?? 0);
      if (Date.now() - last < AUTO_RETRY_GUARD_MS) return;
      sessionStorage.setItem(AUTO_RETRY_KEY, String(Date.now()));
    } catch {
      return;
    }
    const timer = setTimeout(retry, AUTO_RETRY_DELAY_MS);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- arm once per error; retry/reset are stable via refs
  }, [error]);

  // Raw error text is a developer artefact — the profile route's boundary was
  // observed leaking a bundler module-resolution message to visitors. It is
  // still reported to the error endpoint on mount either way.
  const rawMessage =
    error instanceof Error ? error.message : typeof error === 'string' ? error : '';
  const message = import.meta.env.DEV ? rawMessage : '';

  // Asked too often: said as itself, since trying again at once would not help.
  const busy = error instanceof HttpError && error.status === 429;

  return (
    <Astray
      alert
      mark={busy ? '429' : '500'}
      title={
        busy
          ? t('astray-busy-title', { defaultValue: 'Too many requests' })
          : t('page-error-title', { defaultValue: 'Something went wrong' })
      }
      said={
        busy
          ? t('astray-busy-body', { defaultValue: 'Wait a moment, then try again.' })
          : t('page-error-description', { defaultValue: 'We could not load this page. Try again, or head back home.' })
      }
      action={
        reset ? (
          <Button variant="primary" onClick={retry}>
            <RotateCw className="size-4" aria-hidden />
            {t('page-error-retry', { defaultValue: 'Try again' })}
          </Button>
        ) : undefined
      }
    >
      {message ? (
        <p className="surface-field max-w-full [overflow-wrap:anywhere] px-3 py-2 text-left font-mono text-xs text-site-text-muted">
          {message.slice(0, 300)}
        </p>
      ) : null}
    </Astray>
  );
}

export default RouteErrorFallback;
