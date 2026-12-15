import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, metaLoader, metaSearch } from '@features/deadlock/ui/route-loaders';
import { HeroesPage } from '@features/deadlock/ui/HeroesPage';

export const Route = createFileRoute('/deadlock/heroes/')({
  validateSearch: metaSearch,
  head: definePage({
    path: '/deadlock/heroes',
    imageAlt: STACK_CARD_ALT,
    title: 'Hero stats | RMH Deadlock',
    description: 'Every Deadlock hero’s win rate, pick rate, KDA and souls, by rank and patch.',
  }),
  loader: metaLoader,
  component: HeroesPage,
});
