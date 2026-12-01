/**
 * The reading island: hydrates an article's `<article>` on a page served without the app, so its reading features (the
 * toolbar, the outline, the glossary, notes and highlights, the ruler), the copy-link button and the takeaways work.
 *
 * Built by the island build (vite.islands.config.ts `WIDGET_ISLANDS`), outside the site's route graph, which is the whole
 * point: it ships about 134 KB of JavaScript where the article page ships about 354 KB (docs/article-islands-spike.md).
 * It is not a client render: the server already drew this exact markup (components/reading/island-data.ts), and
 * `hydrateRoot` adopts it. If the data block is missing the page stays exactly as the server sent it, readable, with the
 * reading features absent: a static article degrades to a document, never to a blank page.
 */
import { hydrateRoot } from 'react-dom/client';
import { ArticleContent } from '@/components/blog/ArticleContent';
import { READING_ISLAND_ID, readReadingIslandData } from './island-data';
import { mountMarginLists } from './margin-island';
import { ReadingIslandProviders } from './ReadingIslandProviders';

const container = document.getElementById(READING_ISLAND_ID);
const data = readReadingIslandData();

if (container && data) {
  // If React cannot hydrate the tree it unmounts it, which empties the container: the reader would lose the article the
  // server already drew. Keep the server's markup and put it back, so the page falls back to a document (and the error is
  // still reported, as an uncaught one would have been).
  const served = container.innerHTML;
  const root = hydrateRoot(
    container,
    <ReadingIslandProviders>
      <ArticleContent post={data.post} slug={data.slug} />
    </ReadingIslandProviders>,
    {
      onUncaughtError(error) {
        try {
          root.unmount();
        } catch {
          // already gone
        }
        container.innerHTML = served;
        reportError(error);
      },
    },
  );
}

// The desktop margin's lists, which the app mounts itself (a static article has no app to do it).
mountMarginLists();
