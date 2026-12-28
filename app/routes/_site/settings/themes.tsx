/**
 * /settings/themes — the theme studio.
 *
 * Authoring a theme is a settings surface: it changes how the site looks for
 * you, next to the theme gallery and the accent picker. It lived at
 * `/studio/themes` instead — a route prefix otherwise belonging to the music
 * DAW — which meant the settings hub could not link it without sending people
 * out of the settings tree, and so it linked nothing at all. `/studio/themes`
 * redirects here.
 */

import { createFileRoute } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { ThemeStudio } from '@/components/themes/ThemeStudio';
import { getRequestSession } from '@/lib/auth-session.server';
import { getUserTier } from '@/lib/entitlements';
import { listMyThemes, listShop, listOwnedThemes } from '@/lib/themes/themes.server';
import type { UserThemeView } from '@/lib/themes/tokens';
import { settingsPending } from '@/components/settings/settings-pending-route';

export interface StudioData {
  mine: UserThemeView[];
  shop: UserThemeView[];
  owned: UserThemeView[];
  signedIn: boolean;
  isMember: boolean;
}

const fetchStudio = createServerFn({ method: 'GET' }).handler(async (): Promise<StudioData> => {
  const session = await getRequestSession();
  const userId = session?.user.id ?? null;
  const [mine, shop, owned, tier] = await Promise.all([
    userId ? listMyThemes(userId) : Promise.resolve([]),
    listShop('top'),
    userId ? listOwnedThemes(userId) : Promise.resolve([]),
    userId ? getUserTier(userId) : Promise.resolve('free' as const),
  ]);
  return { mine, shop, owned, signedIn: !!session, isMember: tier !== 'free' };
});

export const Route = createFileRoute('/_site/settings/themes')({
  head: () => ({
    meta: [{ title: 'Theme Studio | RMH Studios' }, { name: 'description', content: 'Design a theme of your own for RMH Studios, or buy one that another member made.' }, { name: 'robots', content: 'noindex' }],
  }),
  loader: () => fetchStudio(),
  // The page's own title and frame while the loader runs (lazy: a pendingComponent is not split from the route).
  pendingComponent: settingsPending('ThemesPending'),
  component: ThemeStudioPage,
});

function ThemeStudioPage() {
  const { t } = useTranslation('feed');
  const data = Route.useLoaderData();
  const settingsLabel = t('settings', { defaultValue: 'Settings' });
  const title = t('settings-themes', { defaultValue: 'Theme studio' });

  return (
    <PageLayout
      title={title}
      backTo="/settings"
      backLabel={settingsLabel}
      breadcrumbs={[{ label: settingsLabel, to: '/settings' }, { label: title }]}
    >
      <ThemeStudio
        initialMine={data.mine}
        initialShop={data.shop}
        initialOwned={data.owned}
        signedIn={data.signedIn}
        isMember={data.isMember}
      />
    </PageLayout>
  );
}
