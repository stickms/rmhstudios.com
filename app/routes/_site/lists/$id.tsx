import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { PageLayout } from '@/components/feed/PageLayout';
import { ListDetailView } from '@/components/lists/ListDetailView';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { listFeedQuery } from '@/lib/lists/list-feed.queries';
import { getRequestSession } from '@/lib/auth-session.server';
import { getListDetail, type ListDetail } from '@/lib/lists/lists.server';

const fetchList = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: id }): Promise<ListDetail> => {
    const session = await getRequestSession();
    const detail = await getListDetail(id, session?.user.id ?? null);
    if (!detail) throw notFound();
    return detail;
  });

export const Route = createFileRoute('/_site/lists/$id')({
  head: () => ({ meta: [{ title: 'List | RMH Studios' }, { name: 'robots', content: 'noindex' }] }),
  loader: async ({ context, params }) => {
    const detail = await fetchList({ data: params.id });
    // The timeline's first page is seeded alongside the list header.
    await prefetchRouteQuery(context.queryClient, listFeedQuery(params.id));
    return detail;
  },
  component: ListPage,
});

function ListPage() {
  const { list, members } = Route.useLoaderData();
  return (
    <PageLayout title={list.name} backTo="/feeds?tab=lists">
      <ListDetailView list={list} members={members} />
    </PageLayout>
  );
}
