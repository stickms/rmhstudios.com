import { lazy, Suspense, useSyncExternalStore } from 'react';
import { subscribeToasterWanted, toasterWanted } from '@/lib/toast';
import { SilentErrorBoundary } from '@/components/errors/SilentErrorBoundary';

const SiteToaster = lazy(() =>
  import('@/components/ui/site-toaster').then((m) => ({ default: m.SiteToaster })),
);

const neverOnServer = () => false;

/**
 * Where the site's toaster mounts. It renders nothing, and loads nothing, until
 * the first `toast()` (lib/toast.ts); from then on it is the sonner `<Toaster>`
 * (components/ui/site-toaster.tsx), which replays whatever was queued while it
 * loaded. Mounted once by `components/Providers.tsx` and once by
 * `components/island/IslandProviders.tsx`.
 *
 * A toaster chunk that fails to load (a reader gone offline, a stale client
 * after a deploy, often the very failure a toast is reporting) is caught here
 * and reported: the toast is lost, the page is not.
 */
export function ToastHost({ theme }: { theme: 'light' | 'dark' }) {
  const wanted = useSyncExternalStore(subscribeToasterWanted, toasterWanted, neverOnServer);
  if (!wanted) return null;
  return (
    <SilentErrorBoundary label="toaster">
      <Suspense fallback={null}>
        <SiteToaster theme={theme} />
      </Suspense>
    </SilentErrorBoundary>
  );
}
