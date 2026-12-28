import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { feedSignalsQuery } from '@/lib/feed/signals.queries';
import { quietCountsQuery } from '@/lib/feed/quiet-counts.queries';
import { contentWarningSettingQuery } from '@/lib/feed/content-warning.queries';
import { altTextSettingQuery, autoDeleteSettingQuery } from '@/lib/settings/prefs.queries';
import { PageLayout } from '@/components/feed/PageLayout';
import { FeedControlsSettings } from '@/components/settings/FeedControlsSettings';
import { RequireAltTextSetting } from '@/components/settings/RequireAltTextSetting';
import { AutoDeleteSetting } from '@/components/posts-plus/AutoDeleteSetting';
import { RepostMutesSection } from '@/components/settings/RepostMutesSection';
import { ContentWarningsSection } from '@/components/settings/ContentWarningsSection';
import { MissingAltTextSection } from '@/components/settings/MissingAltTextSection';
import { SettingsPageBody } from '@/components/settings/SettingsSection';
import { settingsPending } from '@/components/settings/settings-pending-route';

export const Route = createFileRoute('/_site/settings/content')({
  head: () => ({
    meta: [{ title: 'Content preferences | RMH Studios' }, { name: 'description', content: 'Choose what your feed shows, and set old posts to move to your recycle bin.' }, { name: 'robots', content: 'noindex' }],
  }),
  loader: async ({ context }) => {
    await Promise.all([
      prefetchRouteQuery(context.queryClient, feedSignalsQuery()),
      prefetchRouteQuery(context.queryClient, altTextSettingQuery()),
      prefetchRouteQuery(context.queryClient, autoDeleteSettingQuery()),
      prefetchRouteQuery(context.queryClient, quietCountsQuery()),
      prefetchRouteQuery(context.queryClient, contentWarningSettingQuery()),
    ]);
    return undefined;
  },
  // The page's own title and frame while the loader runs (lazy: a pendingComponent is not split from the route).
  pendingComponent: settingsPending('ContentPending'),
  component: ContentSettingsPage,
});

function ContentSettingsPage() {
  const { t } = useTranslation('feed');
  const settingsLabel = t('settings', { defaultValue: 'Settings' });
  const title = t('settings-content-title', { defaultValue: 'Content preferences' });
  return (
    <PageLayout
      title={title}
      backTo="/settings"
      backLabel={settingsLabel}
      breadcrumbs={[{ label: settingsLabel, to: '/settings' }, { label: title }]}
    >
      <SettingsPageBody>
        <RequireAltTextSetting />
        <AutoDeleteSetting />
        <FeedControlsSettings />
        <ContentWarningsSection />
        <RepostMutesSection />
        <MissingAltTextSection />
      </SettingsPageBody>
    </PageLayout>
  );
}
