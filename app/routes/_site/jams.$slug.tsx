import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { JamDetail } from '@/components/competitive/JamDetail';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { jamQuery } from '@/lib/competitive/jams.queries';

export const Route = createFileRoute('/_site/jams/$slug')({
  // The jam's own name and blurb, for the head. A jam that does not load leaves the generic ones.
  loader: async ({ context, params }) => {
    await prefetchRouteQuery(context.queryClient, jamQuery(params.slug));
    const jam = context.queryClient.getQueryData(jamQuery(params.slug).queryKey)?.jam;
    return jam ? { title: jam.title, description: jam.description } : null;
  },
  head: ({ loaderData, params }) => ({
    meta: buildMeta({
      title: loaderData ? `${loaderData.title} | Game Jams` : 'Game Jam | RMH Studios',
      description: loaderData?.description || 'A community game jam on RMH Studios, with a theme, a deadline and ratings.',
      path: `/jams/${params.slug}`,
    }),
    links: [buildCanonical(`/jams/${params.slug}`)],
  }),
  component: JamPage,
});

function JamPage() {
  const { slug } = Route.useParams();
  const { t } = useTranslation('f-competitive');
  return (
    <PageLayout title={t('jam-page-title', { defaultValue: 'Game jam' })} backTo="/jams">
      <JamDetail slug={slug} />
    </PageLayout>
  );
}
