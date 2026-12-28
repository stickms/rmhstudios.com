/** `/rmexchange/street`: the trading firms that make RMexcHange's markets. */
import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { StreetView } from '@features/rmexchange/ui/Views';

export const Route = createFileRoute('/rmexchange/street')({
  head: definePage({
    path: '/rmexchange/street',
    title: 'RMexcHange Street | RMH Studios',
    description: 'The simulated trading firms that quote and trade on RMexcHange, with their market share and spreads.',
  }),
  component: StreetView,
});
