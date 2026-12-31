import { createFileRoute, notFound } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParams } from '@/lib/route/server-fn-input';
import { PageFrame } from '@/components/feed/PageLayout';
import { WikiPage } from '@/components/communities/wiki/WikiPage';
import { getRequestSession } from '@/lib/auth-session.server';
import { buildCanonical, buildMeta } from '@/lib/seo';
import { wikiDescription } from '@/lib/communities/wiki-seo';
import type { WikiPageData } from '@/lib/communities/wiki-view.contract';
import { getWikiPageView } from '@/lib/communities/wiki-view.server';

// The guard is inside the handler (a server function is its own HTTP endpoint): a missing community, a private one
// the viewer may not read and a missing page are the same null, and the loader's 404.
const fetchWikiPage = createServerFn({ method: 'GET' })
  .validator(stringParams('slug', 'page'))
  .handler(async ({ data }): Promise<WikiPageData | null> => {
    const session = await getRequestSession();
    const isAdmin = Boolean((session?.user as { isAdmin?: boolean } | undefined)?.isAdmin);
    return getWikiPageView(data.slug, data.page, session?.user?.id ?? null, isAdmin);
  });

export const Route = createFileRoute('/_site/c/$slug_/wiki/$page')({
  // Annotated for the inference quirk documented on `/games/$gameId`.
  head: ({ loaderData, params }: { loaderData?: WikiPageData | null; params: { slug: string; page: string } }) => {
    const community = loaderData?.community;
    const page = loaderData?.page;
    const path = `/c/${params.slug}/wiki/${params.page}`;
    // A private community's pages are for its members: never indexed, and no text in the head.
    if (!community || !page || community.isPrivate) {
      return {
        meta: [{ title: 'Wiki | RMH Studios' }, { name: 'robots', content: 'noindex, follow' }],
        links: [buildCanonical(path)],
      };
    }
    return {
      meta: buildMeta({
        title: `${page.title} — ${community.name} wiki | RMH Studios`,
        description: wikiDescription(page.body) || `${page.title} in the ${community.name} wiki.`,
        path,
        image: community.icon || undefined,
        imageAlt: community.icon ? `${community.name}'s community icon.` : undefined,
        imageSize: community.icon ? null : undefined,
      }),
      links: [buildCanonical(path)],
    };
  },
  loader: async ({ params }) => {
    const data = await fetchWikiPage({ data: { slug: params.slug, page: params.page } });
    if (!data) throw notFound();
    return data;
  },
  component: WikiPageRoute,
});

function WikiPageRoute() {
  const { slug } = Route.useParams();
  const data = Route.useLoaderData() as WikiPageData;
  return (
    <PageFrame>
      <WikiPage
        // A different page is a different editor, tab and draft: remount rather than carry state across.
        key={data.page.id}
        communitySlug={slug}
        communityName={data.community.name}
        page={data.page}
        canModerate={data.canModerate}
      />
    </PageFrame>
  );
}
