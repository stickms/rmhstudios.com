import { createFileRoute } from '@tanstack/react-router';
import { renderIslandDocument } from '@/lib/islands/document.server';
import { islandBeforeLoad } from '@/lib/islands/route';
import { noindexHead } from '@/lib/seo';

// Keelsong is an island (features/keelsong/island.tsx). It is unlisted while it is a demo, so the catalog does not
// describe it and the route hands over its own head, kept out of search.
export const Route = createFileRoute('/keelsong')({
  beforeLoad: islandBeforeLoad,
  server: {
    handlers: {
      GET: ({ request }) =>
        renderIslandDocument('keelsong', request, {
          background: '#0c2129',
          foreground: '#f6eadc',
          heads: [noindexHead('Keelsong')],
        }),
    },
  },
});
