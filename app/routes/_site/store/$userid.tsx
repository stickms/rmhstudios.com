import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { StorefrontColumn } from '@/components/feed/StorefrontColumn';
import { getRequestSession } from '@/lib/auth-session.server';
import { listStorefront } from '@/lib/listings/product.server';

// Prefetch the creator's storefront server-side so it's present at first paint
// (SSR) and prefetched on hover intent instead of fetched client-side on mount.
// A missing creator yields `null` and the column falls back to its client path
// (which renders the not-found state). Mutations still fetch.
const fetchStorefront = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: userid }) => {
    const session = await getRequestSession();
    return { data: await listStorefront(userid, session?.user?.id ?? null) };
  });

export const Route = createFileRoute('/_site/store/$userid')({
  head: () => ({ meta: [{ title: 'Store | RMH Studios' }] }),
  loader: ({ params }) => fetchStorefront({ data: params.userid }),
  component: StorePage,
});

function StorePage() {
  const { userid } = Route.useParams();
  const { data } = Route.useLoaderData();
  return (
    // The column draws its own `PageLayout`: its title is the creator's name, which it holds.
    <StorefrontColumn key={userid} userid={userid} initialData={data} />
  );
}
