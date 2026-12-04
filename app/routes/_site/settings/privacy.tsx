/**
 * Privacy & data settings — data export (DSAR) and account deletion (erasure)
 * for the signed-in user.
 */

import { createFileRoute, Link } from '@tanstack/react-router';
import { Lock } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { playLimitsQuery, playtimeSettingsQuery } from '@/lib/settings/privacy.queries';
import {
  callAnswerQuery,
  callMutesQuery,
  callPrivacyQuery,
  presencePrefsQuery,
} from '@/lib/settings/prefs.queries';
import { PageLayout } from '@/components/feed/PageLayout';
import { CircleManager } from '@/components/circle/CircleManager';
import { circleQuery } from '@/lib/circle.queries';
import { DataExportPanel } from '@/components/site/DataExportPanel';
import { DeleteAccountPanel } from '@/components/site/DeleteAccountPanel';
import { MutedWordsPanel } from '@/components/site/MutedWordsPanel';
import { PresencePrivacyControls } from '@/components/settings/PresencePrivacyControls';
import { CallPrivacyControls } from '@/components/settings/CallPrivacyControls';
import { CallAnswerControls } from '@/components/settings/CallAnswerControls';
import { PlayLimitsPanel } from '@/components/settings/PlayLimitsPanel';
import { PlaytimePrivacyControls } from '@/components/settings/PlaytimePrivacyControls';
import { LeaderboardPrivacyControls } from '@/components/settings/LeaderboardPrivacyControls';
import { MessageReceiptControls } from '@/components/settings/MessageReceiptControls';
import { MusicPrivacyControls } from '@/components/settings/MusicPrivacyControls';
import { CookieConsentControls } from '@/components/site/CookieConsentControls';
import { useSession } from '@/components/Providers';
import { SettingsPageBody } from '@/components/settings/SettingsSection';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { settingsPending } from '@/components/settings/settings-pending-route';

export const Route = createFileRoute('/_site/settings/privacy')({
  head: () => ({
    meta: [{ title: 'Privacy & data | RMH Studios' }],
  }),
  loader: async ({ context }) => {
    await Promise.all([
      prefetchRouteQuery(context.queryClient, playtimeSettingsQuery()),
      prefetchRouteQuery(context.queryClient, playLimitsQuery()),
      prefetchRouteQuery(context.queryClient, presencePrefsQuery()),
      prefetchRouteQuery(context.queryClient, callPrivacyQuery()),
      prefetchRouteQuery(context.queryClient, callMutesQuery()),
      prefetchRouteQuery(context.queryClient, callAnswerQuery()),
      prefetchRouteQuery(context.queryClient, circleQuery()),
    ]);
    return undefined;
  },
  // The page's own title and frame while the loader runs (lazy: a pendingComponent is not split from the route).
  pendingComponent: settingsPending('PrivacyPending'),
  component: PrivacySettingsPage,
});

function PrivacySettingsPage() {
  const { t } = useTranslation('feed');
  const { data: session, isPending } = useSession();
  const settingsLabel = t('settings', { defaultValue: 'Settings' });
  const title = t('privacy-title', { defaultValue: 'Privacy & data' });

  return (
    <PageLayout
      title={title}
      description={t('privacy-subtitle-full', {
        defaultValue: 'Who sees you and can reach you, and the data tied to your account.',
      })}
      wide
      backTo="/settings"
      backLabel={settingsLabel}
      breadcrumbs={[{ label: settingsLabel, to: '/settings' }, { label: title }]}
    >
      <SettingsPageBody>
        {/* Above the sign-in gate on purpose. The cookie choice belongs to the
            browser, not the account, and a signed-out visitor is exactly who
            needs to be able to withdraw it. */}
        <CookieConsentControls />
        {!isPending && !session?.user ? (
          <SignedOutPrompt
            icon={Lock}
            title={t('privacy-signed-out', {
              defaultValue: 'Sign in to manage your privacy settings.',
            })}
            callbackURL="/settings/privacy"
          />
        ) : (
          <>
            <p className="t-body">
              <Link to="/settings/preview" className="underline underline-offset-2">
                {t('preview-link', {
                  ns: 'profile-preview',
                  defaultValue: 'See your profile as someone signed out, or not following you, sees it.',
                })}
              </Link>
            </p>
            <PresencePrivacyControls />
            <CircleManager />
            <CallPrivacyControls />
            <CallAnswerControls />
            <PlaytimePrivacyControls />
            <LeaderboardPrivacyControls />
            <MessageReceiptControls />
            <MusicPrivacyControls />
            <MutedWordsPanel />
            <PlayLimitsPanel />
            <DataExportPanel />
            <DeleteAccountPanel />
          </>
        )}
      </SettingsPageBody>
    </PageLayout>
  );
}
