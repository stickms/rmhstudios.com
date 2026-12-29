/**
 * Profile Page Route (/u/$userid)
 * Accepts a handle or id (with optional legacy @ prefix) and renders the profile.
 */

import { createFileRoute, lazyRouteComponent } from '@tanstack/react-router';
import { PageFrame } from '@/components/feed/PageLayout';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { ProfileColumn } from '@/components/feed/ProfileColumn';
import { personSchema, jsonLdScript } from '@/lib/schema';
import { buildCanonical, buildMeta, ogCardPath, SITE_URL } from '@/lib/seo';
import { getRequestSession } from '@/lib/auth-session.server';
import { getProfile } from '@/lib/profile.server';
import { listAchievements } from '@/lib/achievements.server';
import { getProfileActivity } from '@/lib/profile/activity.server';
import { pickAchievementStrip } from '@/lib/achievements/strip';
import { prefetchProfilePosts } from '@/lib/feed/profile-prefetch';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { storefrontQuery } from '@/lib/storefront/storefront.queries';
import { orFallback } from '@/lib/errors/settle';

const fetchProfileData = createServerFn({ method: 'GET' })
  .validator(stringParam)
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
    // The activity heatmap rides with it for the same reason: fetched after paint, it was ~180px inserted above the tab
    // bar, pushing the tabs and the posts down. A failure falls back to the heatmap's own client fetch.
    const [achievements, activity] = found
      ? await Promise.all([
          orFallback(listAchievements(found.id), null, { source: 'route:profile-achievements' }),
          orFallback(getProfileActivity(found.id, viewer.id), null, { source: 'route:profile-activity' }),
        ])
      : [null, null];
    const profile = found
      ? {
          ...found,
          achievementStrip: achievements ? pickAchievementStrip(achievements) : undefined,
          activity: activity ? { days: activity.days, total: activity.total } : undefined,
        }
      : null;

    let meta = {
      title: 'User Not Found | RMH',
      description: '',
      path: '',
      card: '',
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
        path: `/u/${handle || id}`,
        // Dynamic branded share card (1200×630) instead of a bare avatar.
        card: ogCardPath('profile', handle || id),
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
  // `?showcase=1` opens the showcase editor (the Rust profile page's "Start your showcase" leads here).
  validateSearch: (search: Record<string, unknown>): { edit?: 1; showcase?: 1 } => ({
    ...(search.edit === 1 || search.edit === '1' ? { edit: 1 } : {}),
    ...(search.showcase === 1 || search.showcase === '1' ? { showcase: 1 } : {}),
  }),
  // The post list is requested by `ProfileColumn` after it mounts; start it at
  // the navigation so it runs alongside this loader (lib/feed/profile-prefetch).
  // Not on a preload — speculation stays code + loader only.
  beforeLoad: ({ params, preload }) => {
    if (!preload) prefetchProfilePosts(params.userid.replace(/^@/, ''));
  },
  // The shop strip under the header reads the storefront query. Seeded alongside the profile, it is in the first
  // paint instead of arriving a moment later and pushing the tabs down. A failed fetch leaves the strip's own path.
  loader: async ({ params, context }) => {
    const [data] = await Promise.all([
      fetchProfileData({ data: params.userid }),
      prefetchRouteQuery(context.queryClient, storefrontQuery(params.userid.replace(/^@/, ''))),
    ]);
    return data;
  },
  head: ({ loaderData }) => ({
    meta: buildMeta({
      title: loaderData?.meta.title ?? 'Profile | RMH',
      description: loaderData?.meta.description || 'A profile on RMH Studios.',
      path: loaderData?.meta.path ?? '/u',
      image: loaderData?.meta.card || undefined,
      type: 'profile',
    }),
    links: [
      ...(loaderData?.meta.path ? [buildCanonical(loaderData.meta.path)] : []),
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
              path: `${SITE_URL}${loaderData.meta.path}`,
              image: loaderData.meta.avatarImage || undefined,
            }),
          ),
        ]
      : [],
  }),
  component: ProfilePage,
  // The profile's own shape while the loader runs (hero, tab bar, posts), the same one ProfileColumn draws, instead of
  // the generic page.
  // Lazily, from its own module: a route's pendingComponent is not split out of the route module, so a static one would
  // sit in the entry chunk every page downloads. The router preloads it with the route.
  pendingComponent: lazyRouteComponent(
    () => import('@/components/feed/profile-column/ProfilePending'),
    'ProfileRoutePending',
  ),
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
