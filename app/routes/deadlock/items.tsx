import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, metaLoader, metaSearch } from '@features/deadlock/ui/route-loaders';
import { ItemsPage } from '@features/deadlock/ui/ItemsPage';

export const Route = createFileRoute('/deadlock/items')({
  validateSearch: metaSearch,
  head: definePage({
    path: '/deadlock/items',
    imageAlt: STACK_CARD_ALT,
    title: 'Item stats | RMH Deadlock',
    description: 'Every Deadlock item’s win rate, pick rate and buy time, for every hero or one.',
  }),
  loader: metaLoader,
  component: ItemsPage,
});
