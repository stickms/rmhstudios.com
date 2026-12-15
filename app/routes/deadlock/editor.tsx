import { createFileRoute } from '@tanstack/react-router';
import { definePage } from '@/lib/route/define-page';
import { STACK_CARD_ALT, assetsLoader } from '@features/deadlock/ui/route-loaders';
import { BuildEditorPage, editorSearch } from '@features/deadlock/ui/BuildEditor';

export const Route = createFileRoute('/deadlock/editor')({
  validateSearch: editorSearch,
  head: definePage({
    path: '/deadlock/editor',
    imageAlt: STACK_CARD_ALT,
    title: 'Build editor | RMH Deadlock',
    description: 'Make a Deadlock build: phases of items, notes and the ability order.',
    noIndex: true,
  }),
  loader: assetsLoader,
  component: function EditorRoute() {
    return <BuildEditorPage search={Route.useSearch()} />;
  },
});
