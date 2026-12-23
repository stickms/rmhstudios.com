import { createFileRoute } from '@tanstack/react-router';
import { renderIslandDocument } from '@/lib/islands/document.server';
import { islandBeforeLoad } from '@/lib/islands/route';

// Keelsong is an island (features/keelsong/island.tsx), served as a bare document with the game's head,
// `gameRouteHead('keelsong')`, from the catalog.
export const Route = createFileRoute('/keelsong')({
  beforeLoad: islandBeforeLoad,
  server: {
    handlers: {
      GET: ({ request }) =>
        renderIslandDocument('keelsong', request, {
          background: '#0c2129',
          foreground: '#f6eadc',
        }),
    },
  },
});
