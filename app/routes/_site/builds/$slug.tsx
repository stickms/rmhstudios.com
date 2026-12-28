/**
 * Build Detail Route — /builds/$slug
 *
 * The one detail page for every build. Official builds (code-defined in the
 * catalog) are checked first; member builds fall through to the DB. Member
 * builds used to have a second detail route, `/user-builds/$slug`, rendering the
 * same `BuildDetail` body; it redirects here now (2026-11-19 consolidation), and
 * the sitemap, OG cards, notifications and `rmhcode push` all name this path.
 *
 * Lives under `_site/` so it renders inside the standard radial shell with
 * `PageLayout` owning the title/lede/back link. It used to be a top-level
 * full-screen route painted by `vibe.css` + the `builds-detail__*` block of
 * `builds.css`; both are gone and every surface here is a `--site-*` token.
 */

import { createFileRoute, notFound, Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { ExternalLink } from 'lucide-react';
import { PageLayout } from '@/components/feed/PageLayout';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { BuildDetail } from '@/components/user-builds';
import { WatchControl } from '@/components/discovery/WatchControl';
import { BlurImage, blurImagePreload } from '@/components/ui/BlurImage';
import { games, apps } from '@/lib/catalog';
import { getPublicBuildDetail } from '@/lib/user-builds-detail.server';
import { RssLink } from '@/components/feed/RssLink';
import { cardLine } from '@/lib/og/page-copy';
import { SITE_URL, buildCanonical, buildMeta, ogCardPath } from '@/lib/seo';

const allOfficial = [...games, ...apps];

const fetchBuild = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: slug }) => {
    // 1. Check official (code-defined) builds first — content lives in code
    const official = allOfficial.find((b) => b.id === slug);
    if (official) {
      return { kind: 'official' as const, data: official };
    }

    // 2. Fall back to user-submitted build from the DB. Read in-process rather
    // than fetching this site's own `/api/user-builds/<slug>` over the network —
    // that loopback added a full request cycle (public hostname, CDN, Apache,
    // a second Nitro render) to this page's TTFB. Same anonymous projection;
    // see lib/user-builds-detail.server.
    const data = await getPublicBuildDetail(slug);
    if (data) {
      return { kind: 'user-build' as const, data };
    }

    throw notFound();
  });

export const Route = createFileRoute('/_site/builds/$slug')({
  loader: ({ params }) => fetchBuild({ data: params.slug }),
  head: ({ loaderData, params }) => {
    if (!loaderData) return { meta: [{ title: 'Build Not Found' }] };
    const d = loaderData.data;
    // The build's own thumbnail when it has one — but as an ABSOLUTE url. These
    // were emitted site-relative, which crawlers ignore, so every build link
    // unfurled with no image at all rather than with the wrong one.
    const thumb =
      ('imagePath' in d && d.imagePath) || ('thumbnailUrl' in d && d.thumbnailUrl) || null;
    return {
      meta: buildMeta({
        title: `${d.title} | Builds`,
        // An official game or app is described on its own page, its hub and in the store too: here, as a build.
        description:
          loaderData.kind === 'official' ? `About ${d.title} on RMH Studios. ${cardLine(d.description)}` : d.description,
        path: `/builds/${params.slug}`,
        // A member's build has its own card (`/api/og/build/$slug`), which frames the thumbnail when there is one.
        image:
          loaderData.kind === 'user-build'
            ? ogCardPath('build', 'slug' in d ? d.slug : params.slug)
            : undefined,
        imageAlt: ('thumbnailAlt' in d && d.thumbnailAlt) || `${d.title} on RMH Studios`,
        type: 'article',
      }),
      links: [
        buildCanonical(`/builds/${params.slug}`),
        // Only a public member build has releases to subscribe to (an unlisted one has no feed).
        ...(loaderData.kind === 'user-build' && loaderData.data.visibility === 'PUBLIC' && loaderData.data.publishedAt
          ? [
              {
                rel: 'alternate',
                type: 'application/rss+xml',
                title: `${d.title} releases — RMH Studios`,
                href: `${SITE_URL}/builds/${params.slug}/rss.xml`,
              },
            ]
          : []),
        // The hero is this page's LCP element on both branches — the column's
        // width (640px on desktop, the screen on a phone; 1280px covers 2x), the
        // only large graphic above the fold — and the loader
        // resolved its URL, so the fetch can start from the HTML. Both branches
        // render it at the same width/quality/sizes, so one descriptor covers
        // them; `blurImagePreload` derives the candidate list from the same
        // helpers `BlurImage` uses, so nothing is downloaded twice.
        ...(thumb
          ? [blurImagePreload({ src: thumb, width: 1280, quality: 85, sizes: '(min-width: 1024px) 640px, 100vw' })]
          : []),
      ],
    };
  },
  component: BuildPage,
});

function BuildPage() {
  const { t } = useTranslation('pages');
  const result = Route.useLoaderData();
  const backLabel = t('back-to-builds', { defaultValue: 'Back to builds' });

  if (result.kind === 'user-build') {
    const build = result.data;
    return (
      <PageLayout
        title={build.title}
        description={build.description}
        backTo="/create/builds"
        backLabel={backLabel}
      >
        <div className="pt-2 pb-12">
          <BuildDetail build={build} />
          <div className="mt-[var(--site-section-gap)] flex flex-wrap items-center justify-end gap-x-4">
            {build.visibility === 'PUBLIC' && build.publishedAt && <RssLink href={`/builds/${build.slug}/rss.xml`} />}
            <WatchControl kind="build" targetId={build.id} />
          </div>
        </div>
      </PageLayout>
    );
  }

  // Official build detail
  const build = result.data;

  return (
    <PageLayout
      title={build.title}
      description={build.longDescription}
      backTo="/games"
      backLabel={t('back-to-games', { defaultValue: 'Back to games' })}
    >
      <div className="space-y-[var(--site-section-gap)] pb-12">
        {(build.status || build.tags.length > 0) && (
          <div className="flex flex-wrap items-center gap-2">
            {build.status && <Badge variant="default">{build.status}</Badge>}
            {build.tags.map((tag) => (
              <Badge key={tag}>#{tag}</Badge>
            ))}
          </div>
        )}

        <div>
          <Button asChild variant="default" size="lg">
            <Link to={build.href}>
              {games.some((g) => g.id === build.id)
                ? t('official-play', { defaultValue: 'Play' })
                : t('official-launch', { defaultValue: 'Launch' })}
              <ExternalLink aria-hidden />
            </Link>
          </Button>
        </div>

        {build.imagePath && (
          <div className="overflow-hidden">
            <BlurImage
              src={build.imagePath}
              alt={build.title}
              fit="cover"
              width={1280}
              quality={85}
              sizes="(min-width: 1024px) 640px, 100vw"
              className="w-full"
              imgClassName="w-full"
              // The one priority image on the official-build page; the
              // user-build branch's equivalent lives in `BuildDetail`. Keep
              // these props identical to the preload in `head()`.
              priority
            />
          </div>
        )}
      </div>
    </PageLayout>
  );
}
