import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import {
  discoveryAlertsQuery,
  discoveryMemoriesQuery,
  emailPrefsQuery,
} from '@/lib/settings/prefs.queries';
import { PageLayout } from '@/components/feed/PageLayout';
import { DiscoverySettings } from '@/components/discovery/DiscoverySettings';
import { NotificationSettings } from '@/components/settings/NotificationSettings';
import { EmailSettings } from '@/components/settings/EmailSettings';
import { ReadingSubscriptionsSection } from '@/components/settings/ReadingSubscriptionsSection';
import { MutedConversationsSection } from '@/components/settings/MutedConversationsSection';
import { SettingsPageBody } from '@/components/settings/SettingsSection';
import CalendarSettings from '@/components/calendar/CalendarSettings';
import { settingsPending } from '@/components/settings/settings-pending-route';

export const Route = createFileRoute('/_site/settings/notifications')({
  head: () => ({
    meta: [{ title: 'Notifications | RMH Studios' }, { name: 'description', content: 'Choose what RMH Studios tells you about, in your inbox or by push, and set keyword alerts.' }, { name: 'robots', content: 'noindex' }],
  }),
  loader: async ({ context }) => {
    await Promise.all([
      prefetchRouteQuery(context.queryClient, discoveryAlertsQuery()),
      prefetchRouteQuery(context.queryClient, discoveryMemoriesQuery()),
      prefetchRouteQuery(context.queryClient, emailPrefsQuery()),
    ]);
    return undefined;
  },
  // The page's own title and frame while the loader runs (lazy: a pendingComponent is not split from the route).
  pendingComponent: settingsPending('NotificationsPending'),
  component: NotificationSettingsPage,
});

function NotificationSettingsPage() {
  const { t } = useTranslation('feed');
  const settingsLabel = t('settings', { defaultValue: 'Settings' });
  const title = t('settings-notifications', { defaultValue: 'Notifications' });
  return (
    <PageLayout
      title={title}
      backTo="/settings"
      backLabel={settingsLabel}
      breadcrumbs={[{ label: settingsLabel, to: '/settings' }, { label: title }]}
    >
      <SettingsPageBody>
        <NotificationSettings />
        <EmailSettings />
        <ReadingSubscriptionsSection />
        <MutedConversationsSection />
        <DiscoverySettings />
        <CalendarSettings />
      </SettingsPageBody>
    </PageLayout>
  );
}
