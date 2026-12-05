/** `/rmexchange`: the trading screen (`?symbol=PEAR` opens on that symbol). */
import { createFileRoute } from '@tanstack/react-router';
import { appRouteHead } from '@/lib/seo-catalog';
import TradeScreen from '@features/rmexchange/ui/TradeScreen';

export const Route = createFileRoute('/rmexchange/')({
  head: () => appRouteHead('rmexchange'),
  component: TradeScreen,
});
