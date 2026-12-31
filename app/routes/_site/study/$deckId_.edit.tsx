import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { DeckEditor } from '@/components/study/DeckEditor';
import { getRequestSession } from '@/lib/auth-session.server';
import { getDeck } from '@/lib/study.server';

// The owner and an accepted editor (s11-10): a signed-out visitor, someone else's deck, a member who has only been
// invited and a missing deck all answer 404, so the editor's existence is not disclosed.
const fetchOwnedDeck = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: deckId }) => {
    const session = await getRequestSession();
    const userId = session?.user?.id ?? null;
    const detail = userId ? await getDeck(deckId, { id: userId }) : null;
    if (!detail?.deck.role) throw notFound();
    return { detail };
  });

export const Route = createFileRoute('/_site/study/$deckId_/edit')({
  head: () => ({
    meta: [{ title: 'Edit deck | RMHStudy' }, { name: 'robots', content: 'noindex, nofollow' }],
  }),
  loader: ({ params }) => fetchOwnedDeck({ data: params.deckId }),
  component: EditDeckPage,
});

function EditDeckPage() {
  const { deckId } = Route.useParams();
  const { detail } = Route.useLoaderData();
  // The Rust editor sends a reader here for the mask editor (`?tool=occlusion`): the add form opens on it.
  const { tool } = Route.useSearch() as { tool?: string };
  // `key` re-seeds the editor when the loader data changes (another deck).
  return <DeckEditor key={deckId} deckId={deckId} initial={detail} startOnMasks={tool === 'occlusion'} />;
}
