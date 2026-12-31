/**
 * Offline fallback page, served by the service worker when a navigation
 * fails while the network is unreachable. Kept intentionally free of data
 * loaders and heavy imports so the cached HTML renders standalone.
 */

import { createFileRoute } from '@tanstack/react-router';
import { OfflinePage } from '@/components/errors/OfflinePage';

export const Route = createFileRoute('/offline')({
  head: () => ({
    meta: [
      { title: 'Offline | RMH Studios' }, { name: 'description', content: 'RMH Studios needs a connection for this page. There is a small game to play until it is back.' },
      { name: 'robots', content: 'noindex' },
    ],
  }),
  component: OfflinePage,
});
