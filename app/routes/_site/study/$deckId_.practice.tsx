import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { PageFrame } from '@/components/feed/PageLayout';
import { PracticeTest } from '@/components/study/PracticeTest';
import { getRequestSession } from '@/lib/auth-session.server';
import { getTestDeck } from '@/lib/study.server';
import { noindexHead } from '@/lib/seo';

// The owner's deck, or a public one: anyone may take a test of a public deck, signed in or not (only a
// signed-in student's result is saved). A private deck of someone else loads as `null`, which the page
// shows as not found.
const fetchTestDeck = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: deckId }) => {
    const session = await getRequestSession();
    return { data: await getTestDeck(deckId, session?.user?.id ?? null) };
  });

export const Route = createFileRoute('/_site/study/$deckId_/practice')({
  head: () => noindexHead('Practice test'),
  loader: ({ params }) => fetchTestDeck({ data: params.deckId }),
  component: PracticeTestPage,
});

function PracticeTestPage() {
  const { deckId } = Route.useParams();
  const { data } = Route.useLoaderData();
  return (
    <PageFrame>
      {/* `key` restarts the test when navigating from one deck's test to another's. */}
      <PracticeTest key={deckId} deckId={deckId} data={data} />
    </PageFrame>
  );
}
