import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, assetsLoader } from '@features/deadlock/ui/route-loaders';
import { MyBuildsPage } from '@features/deadlock/ui/MyBuildsPage';

export const Route = createFileRoute('/deadlock/my-builds')({
  head: definePage({
    path: '/deadlock/my-builds',
    imageAlt: STACK_CARD_ALT,
    title: 'My builds | RMH Deadlock',
    description: 'Your Deadlock builds and saves: make, import, share and export builds.',
    noIndex: true,
  }),
  loader: assetsLoader,
  component: MyBuildsPage,
});
