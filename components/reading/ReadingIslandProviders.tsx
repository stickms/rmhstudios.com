/**
 * What the reading island's components read from context, and nothing more (compare `components/island/IslandProviders`,
 * which serves whole games).
 *
 *  - i18n, in the default language: a static article is only served in it (lib/blog/static-article.ts), and English
 *    renders from each `t()` call's own default, exactly as the server rendered it;
 *  - the session, as signed out: the island is only used for a signed-out reader, so every `useSession()` answers "nobody"
 *    at once (the follow controls and the rest render nothing, as they did in the server's markup);
 *  - a query client, for the reading features' own requests (the glossary, the highlights);
 *  - the toaster host, which loads nothing until the first toast (the copy-link button's confirmation).
 * The page has no app, so the island also carries the two things the app installs for every page: client error
 * reporting and Core Web Vitals. Without them a static article would be invisible to the monitoring the rest of the site has.
 */
import { type ReactNode, useEffect, useState } from 'react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { AppI18nProvider } from '@/components/i18n/AppI18nProvider';
import { SessionCtx, type SessionCtxValue } from '@/components/session/session-context';
import { ToastHost } from '@/components/ui/toast-host';
import { installGlobalErrorHandlers } from '@/lib/client-errors';
import { DEFAULT_LOCALE } from '@/lib/i18n/config';
import { initWebVitals } from '@/lib/rum';

/** Signed out, known: no spinner, no fetch (a constant, so its identity never changes and nothing re-renders). */
const SIGNED_OUT = { data: null, isPending: false } as unknown as SessionCtxValue;

/**
 * `monitor` is true for the island's main root only. A second root on the same page (the margin's lists,
 * components/reading/margin-island.tsx) passes false, so error reporting and Core Web Vitals are installed once, and it
 * does not carry a second toaster host.
 */
export function ReadingIslandProviders({ children, monitor = true }: { children: ReactNode; monitor?: boolean }) {
  const [queryClient] = useState(() => new QueryClient());
  useEffect(() => {
    if (!monitor) return;
    installGlobalErrorHandlers();
    initWebVitals();
  }, [monitor]);
  const dark = typeof document !== 'undefined' && document.documentElement.classList.contains('style-graphite');
  return (
    <AppI18nProvider locale={DEFAULT_LOCALE}>
      <QueryClientProvider client={queryClient}>
        <SessionCtx value={SIGNED_OUT}>
          {children}
          {monitor ? <ToastHost theme={dark ? 'dark' : 'light'} /> : null}
        </SessionCtx>
      </QueryClientProvider>
    </AppI18nProvider>
  );
}
