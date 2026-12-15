import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, metaLoader, metaSearch } from '@features/deadlock/ui/route-loaders';
import { PatchesPage } from '@features/deadlock/ui/PatchesPage';

export const Route = createFileRoute('/deadlock/patches')({
  validateSearch: metaSearch,
  head: definePage({
    path: '/deadlock/patches',
    imageAlt: STACK_CARD_ALT,
    title: 'Patch notes | RMH Deadlock',
    description: 'Deadlock’s latest patch notes, from Valve’s announcements, with every hero change.',
  }),
  loader: metaLoader,
  component: PatchesPage,
});
