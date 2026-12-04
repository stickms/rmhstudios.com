/**
 * RMexcHange: the trading screen (features/rmexchange). Full-screen, outside the site shell, drawn in the
 * site's Steel tokens (usesSiteTheme). Client-only: it runs a live data source in the browser.
 */
import { ClientOnly, createFileRoute } from '@tanstack/react-router';
import { appRouteHead } from '@/lib/seo-catalog';
import RmExchangeApp from '@features/rmexchange/ui/RmExchangeApp';

function RmExchangePage() {
  return (
    <ClientOnly fallback={<div className="h-dvh bg-site-bg" />}>
      <RmExchangeApp />
    </ClientOnly>
  );
}

export const Route = createFileRoute('/rmexchange')({
  head: () => appRouteHead('rmexchange'),
  component: RmExchangePage,
});
