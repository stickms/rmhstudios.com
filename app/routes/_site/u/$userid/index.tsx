/**
 * Profile Page Route (/u/$userid)
 * Accepts a handle or id (with optional legacy @ prefix) and renders the profile.
 */

import { createFileRoute } from '@tanstack/react-router';
import { PageFrame } from '@/components/feed/PageLayout';
import { createServerFn } from '@tanstack/react-start';
import { ProfileColumn } from '@/components/feed/ProfileColumn';
import { personSchema, jsonLdScript } from '@/lib/schema';
import { OG_IMAGE_HEIGHT, OG_IMAGE_WIDTH, ogCardPath, SITE_URL } from '@/lib/seo';
import { getRequestSession } from '@/lib/auth-session.server';
import { getProfile } from '@/lib/profile.server';
import { listAchievements } from '@/lib/achievements.server';
import { pickAchievementStrip } from '@/lib/achievements/strip';
import { prefetchProfilePosts } from '@/lib/feed/profile-prefetch';
import { orFallback } from '@/lib/errors/settle';

const fetchProfileData = createServerFn({ method: 'GET' })
  .validator((id: string) => id)
  .handler(async ({ data: rawId }) => {
    const id = rawId.replace(/^@/, '');
    // Resolve the session once, then fetch the complete viewer-aware profile
    // together. The same payload seeds the first paint and SEO,
    // avoiding the old duplicate user lookup + client refetch.
    const session = await orFallback(getRequestSession(), null, { source: 'route:profile-session' });
    const viewer = {
      id: session?.user?.id ?? null,
      isAdmin: Boolean((session?.user as { isAdmin?: boolean } | undefined)?.isAdmin),
    };

    const found = await getProfile(id, viewer);
    // The header's achievement strip rides with the page rather than arriving
    // after hydration and growing the header under the reader (see
    // lib/achievements/strip.ts). A failure here just means the strip falls
    // back to its own client fetch.
    const achievements = found ? await orFallback(listAchievements(found.id), null, { source: 'route:profile-achievements' }) : null;
    const profile = found
      ? {
          ...found,
          achievementStrip: achievements ? pickAchievementStrip(achievements) : undefined,
        }
      : null;

    let meta = {
      title: 'User Not Found | RMH',
      description: '',
      ogType: 'profile' as const,
      ogUrl: '',
      ogImage: '',
      avatarImage: '',
      name: '',
      handle: null as string | null,
    };
    if (profile) {
      const name = profile.name || 'Unknown';
      const handle = profile.handle || profile.username;
      const title = handle ? `${name} (@${handle}) | RMH` : `${name} | RMH`;
      const description = profile.bio || `${name}'s profile on RMH`;
      meta = {
        title,
        description,
        ogType: 'profile',
        ogUrl: `${SITE_URL}/u/${handle || id}`,
        // Dynamic branded share card (1200×630) instead of a bare avatar.
        ogImage: `${SITE_URL}${ogCardPath('profile', handle || id)}`,
        avatarImage: profile.image || '',
        name,
        handle: handle ?? null,
      };
    }

    return { meta, profile };
  });

export const Route = createFileRoute('/_site/u/$userid/')({
  // `?edit=1` opens the profile editor on your own profile (Settings › Edit profile links here; ProfileColumn
  // reads it once and drops it). A number, so the router writes it as a bare `edit=1`.
  validateSearch: (search: Record<string, unknown>): { edit?: 1 } =>
    search.edit === 1 || search.edit === '1' ? { edit: 1 } : {},
  // The post list is requested by `ProfileColumn` after it mounts; start it at
  // the navigation so it runs alongside this loader (lib/feed/profile-prefetch).
  // Not on a preload — speculation stays code + loader only.
  beforeLoad: ({ params, preload }) => {
    if (!preload) prefetchProfilePosts(params.userid.replace(/^@/, ''));
  },
  loader: ({ params }) => fetchProfileData({ data: params.userid }),
  head: ({ loaderData }) => ({
    meta: [
      { title: loaderData?.meta.title ?? 'Profile | RMH' },
      { name: 'description', content: loaderData?.meta.description ?? '' },
      { property: 'og:type', content: loaderData?.meta.ogType ?? 'profile' },
      { property: 'og:title', content: loaderData?.meta.title ?? '' },
      { property: 'og:description', content: loaderData?.meta.description ?? '' },
      { property: 'og:site_name', content: 'RMH' },
      { property: 'og:url', content: loaderData?.meta.ogUrl ?? '' },
      ...(loaderData?.meta.ogImage
        ? [
            { property: 'og:image', content: loaderData.meta.ogImage },
            { property: 'og:image:width', content: String(OG_IMAGE_WIDTH) },
            { property: 'og:image:height', content: String(OG_IMAGE_HEIGHT) },
            { property: 'og:image:alt', content: loaderData.meta.title },
          ]
        : []),
      {
        name: 'twitter:card',
        content: loaderData?.meta.ogImage ? 'summary_large_image' : 'summary',
      },
      { name: 'twitter:title', content: loaderData?.meta.title ?? '' },
      { name: 'twitter:description', content: loaderData?.meta.description ?? '' },
      ...(loaderData?.meta.ogImage
        ? [{ name: 'twitter:image', content: loaderData.meta.ogImage }]
        : []),
    ],
    links: [
      ...(loaderData?.meta.ogUrl ? [{ rel: 'canonical', href: loaderData.meta.ogUrl }] : []),
      // Feed autodiscovery: without this the RSS endpoint exists but no reader
      // can find it, which is most of the value of having one.
      ...(loaderData?.meta.handle
        ? [
            {
              rel: 'alternate',
              type: 'application/rss+xml',
              title: `${loaderData.meta.name ?? loaderData.meta.handle} — posts`,
              href: `/u/${loaderData.meta.handle}/rss.xml`,
            },
          ]
        : []),
    ],
    scripts: loaderData?.meta.name
      ? [
          jsonLdScript(
            personSchema({
              name: loaderData.meta.name,
              handle: loaderData.meta.handle,
              description: loaderData.meta.description,
              path: loaderData.meta.ogUrl,
              image: loaderData.meta.avatarImage || undefined,
            }),
          ),
        ]
      : [],
  }),
  component: ProfilePage,
});

function ProfilePage() {
  const { profile } = Route.useLoaderData();
  const { userid } = Route.useParams();
  const userId = userid.replace(/^@/, '');

  return (
    <PageFrame>
      <ProfileColumn key={userId} userId={userId} initialProfile={profile} />
    </PageFrame>
  );
}
