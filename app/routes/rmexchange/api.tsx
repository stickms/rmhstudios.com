/** `/rmexchange/api`: how to trade RMexcHange from code. Readable while the exchange is offline. */
import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { ApiView } from '@features/rmexchange/ui/Views';

export const Route = createFileRoute('/rmexchange/api')({
  head: definePage({
    path: '/rmexchange/api',
    title: 'RMexcHange API | RMH Studios',
    description: 'Trade RMexcHange from code: REST under /api/v1/exchange and a WebSocket market data stream.',
  }),
  component: ApiView,
});
