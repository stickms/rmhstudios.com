import { createFileRoute } from '@tanstack/react-router';
import { PageFrame } from '@/components/feed/PageLayout';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { DeckStudyColumn } from '@/components/feed/DeckStudyColumn';
import { getRequestSession } from '@/lib/auth-session.server';
import { getDeck, type DeckDetail } from '@/lib/study.server';
import { buildCanonical, buildMeta } from '@/lib/seo';

// Fetch the deck (with cards + this viewer's due count) server-side so the main
// column is present at first paint / prefetched on hover instead of fetched
// client-side after mount. `null` means not-found / private for this viewer.
const fetchDeck = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: deckId }) => {
    const session = await getRequestSession();
    return { deck: await getDeck(deckId, { id: session?.user?.id ?? null }) };
  });

export const Route = createFileRoute('/_site/study/$deckId')({
  /**
   * A public deck is a genuine search landing page — someone looking for
   * flashcards on a topic should be able to find one. It needs the deck's own
   * title to be that. A private deck loads as `null` for anyone but its owner,
   * which is also the signal to keep it out of the index.
   */
  // Annotated for the inference quirk documented on `/games/$gameId`.
  head: ({
    loaderData,
    params,
  }: {
    loaderData?: { deck: DeckDetail | null };
    params: { deckId: string };
  }) => {
    const deck = loaderData?.deck?.deck;
    if (!deck) {
      return {
        meta: [{ title: 'Deck | RMHStudy' }, { name: 'description', content: 'A flashcard deck on RMHStudy that only its owner can open.' }, { name: 'robots', content: 'noindex, follow' }],
      };
    }
    const path = `/study/${params.deckId}`;
    return {
      meta: buildMeta({
        title: `${deck.title} — flashcards | RMHStudy`,
        description:
          deck.description ||
          `A ${deck.cardCount}-card flashcard deck on RMHStudy. Study it with spaced repetition, or clone it into your own library.`,
        path,
      }),
      links: [buildCanonical(path)],
    };
  },
  loader: ({ params }) => fetchDeck({ data: params.deckId }),
  component: DeckPage,
});

function DeckPage() {
  const { deckId } = Route.useParams();
  const { deck } = Route.useLoaderData();
  return (
    <PageFrame>
      {/* `key` remounts the column on deck→deck navigation so it re-seeds
          cleanly from the new loader data. */}
      <DeckStudyColumn key={deckId} deckId={deckId} initialData={deck} />
    </PageFrame>
  );
}
