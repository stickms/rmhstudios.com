/**
 * RMexcHange layout route (features/rmexchange): the shell around `/rmexchange` and every page under it. It owns
 * the exchange store, so moving between the trading screen and the other pages keeps the stream alive. Full-screen,
 * outside the site shell, drawn in the site's Steel tokens (usesSiteTheme). Client-only: it runs a live data source
 * in the browser. Each child route writes its own `head()`.
 */
import { ClientOnly, createFileRoute, Outlet } from '@tanstack/react-router';
import RmExchangeLayout from '@features/rmexchange/ui/RmExchangeLayout';

function RmExchangeFrame() {
  return (
    <ClientOnly fallback={<div className="h-dvh bg-site-bg" />}>
      <RmExchangeLayout>
        <Outlet />
      </RmExchangeLayout>
    </ClientOnly>
  );
}

export const Route = createFileRoute('/rmexchange')({
  component: RmExchangeFrame,
});
