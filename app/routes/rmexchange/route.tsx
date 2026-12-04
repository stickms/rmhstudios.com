/**
 * RMexcHange layout route (features/rmexchange): the shell around `/rmexchange` and every page under it. It owns
 * the exchange store, so moving between the trading screen and the other pages keeps the stream alive. Full-screen,
 * outside the site shell, drawn in the site's Steel tokens (usesSiteTheme). The live layout is client-only (it runs a
 * data source and a canvas chart in the browser, and picks its layout from the viewport); the server draws the same
 * layout and page over a store that never starts, so the chrome is there from the first frame and only the data cells
 * load. Each child route writes its own `head()`.
 */
import { ClientOnly, createFileRoute, Outlet } from '@tanstack/react-router';
import RmExchangeLayout from '@features/rmexchange/ui/RmExchangeLayout';

function RmExchangeFrame() {
  return (
    <ClientOnly
      fallback={
        <RmExchangeLayout live={false}>
          <Outlet />
        </RmExchangeLayout>
      }
    >
      <RmExchangeLayout>
        <Outlet />
      </RmExchangeLayout>
    </ClientOnly>
  );
}

export const Route = createFileRoute('/rmexchange')({
  component: RmExchangeFrame,
});
