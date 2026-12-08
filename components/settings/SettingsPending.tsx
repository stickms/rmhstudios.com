/**
 * Pending views for the settings routes that have a loader (app/routes/_site/settings/*). The router's generic
 * fallback drew an untitled column at the default measure; these draw each page's real `PageLayout` (title,
 * description, back link, breadcrumbs, the page measure) over the settings spine, with only the groups' rows as
 * skeletons. Each route loads its own export with `lazyRouteComponent`, so none of this is in the entry chunk.
 */
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { PageLayout } from '@/components/feed/PageLayout';
import { SettingsPageBody } from '@/components/settings/SettingsSection';
import { SearchField } from '@/components/ui/search-field';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';

/** A settings group in its real frame: a station label, then rows with a name, a hint and a control's place. */
function GroupPending({ rows }: { rows: number }) {
  return (
    <section className="settings-group" aria-hidden>
      <div className="settings-group__head">
        <div className="min-w-0 flex-1">
          <div className="spine-station t-label settings-group__title" data-numbered="">
            <SkeletonText variant="t-label" widths={['7rem']} />
          </div>
        </div>
      </div>
      <div className="settings-group__body">
        {Array.from({ length: rows }, (_, i) => (
          <div key={i} className="settings-row">
            <span className="settings-row__text">
              <SkeletonText variant="t-body" widths={[i % 2 ? '40%' : '28%']} />
              <SkeletonText variant="t-meta" widths={[i % 2 ? '55%' : '68%']} />
            </span>
            <Skeleton className="h-6 w-11 shrink-0 rounded-full" />
          </div>
        ))}
      </div>
    </section>
  );
}

function SettingsBodyPending({ groups = [3, 3, 2] }: { groups?: number[] }) {
  const { t } = useTranslation('c-ui');
  return (
    <SettingsPageBody>
      <div role="status" aria-label={t('loading', { defaultValue: 'Loading…' })} className="contents">
        {groups.map((rows, i) => (
          <GroupPending key={i} rows={rows} />
        ))}
      </div>
    </SettingsPageBody>
  );
}

/** A settings sub-page: back to Settings, the breadcrumb trail, the page's title and description. */
function SettingsSubPagePending({
  title,
  description,
  backTo = '/settings',
  backLabel,
  groups,
}: {
  title: string;
  description?: string;
  backTo?: string;
  backLabel?: string;
  groups?: number[];
}) {
  const { t } = useTranslation('feed');
  const settingsLabel = t('settings', { defaultValue: 'Settings' });
  return (
    <PageLayout
      title={title}
      description={description}
      backTo={backTo}
      backLabel={backLabel ?? settingsLabel}
      breadcrumbs={[{ label: settingsLabel, to: '/settings' }, { label: title }]}
    >
      <SettingsBodyPending groups={groups} />
    </PageLayout>
  );
}

export function SettingsIndexPending() {
  const { t } = useTranslation('feed');
  return (
    <PageLayout
      title={t('settings-title', { defaultValue: 'Settings' })}
      description={t('settings-subtitle', {
        defaultValue: 'Appearance, language, notifications, and your account.',
      })}
    >
      <div data-slot="page-controls" className="mb-2 max-w-md">
        <SearchField
          value=""
          onValueChange={() => {}}
          disabled
          placeholder={t('settings-search-placeholder', {
            defaultValue: 'Search settings — try "dark mode" or "export"',
          })}
          aria-label={t('settings-search-label', { defaultValue: 'Search settings' })}
        />
      </div>
      <SettingsBodyPending groups={[4, 3, 4]} />
    </PageLayout>
  );
}

export function AppearancePending() {
  const { t } = useTranslation('feed');
  return <SettingsSubPagePending title={t('settings-appearance', { defaultValue: 'Appearance' })} />;
}

export function ContentPending() {
  const { t } = useTranslation('feed');
  return <SettingsSubPagePending title={t('settings-content-title', { defaultValue: 'Content preferences' })} />;
}

export function NotificationsPending() {
  const { t } = useTranslation('feed');
  return (
    <SettingsSubPagePending title={t('settings-notifications', { defaultValue: 'Notifications' })} groups={[6, 2, 1]} />
  );
}

export function PrivacyPending() {
  const { t } = useTranslation('feed');
  return (
    <SettingsSubPagePending
      title={t('privacy-title', { defaultValue: 'Privacy & data' })}
      description={t('privacy-subtitle-full', {
        defaultValue: 'Who sees you and can reach you, and the data tied to your account.',
      })}
    />
  );
}

export function ProfilePending() {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  // The page links back to your own profile when it knows the handle; so does its pending view.
  const handle = (session?.user as { handle?: string | null } | undefined)?.handle;
  return (
    <SettingsSubPagePending
      title={t('profile-cosmetics-title', { defaultValue: 'Profile customization' })}
      description={t('profile-settings-subtitle', {
        defaultValue: 'What everyone who visits your profile sees: your name, cosmetics, links and more.',
      })}
      backTo={handle ? `/u/${handle}` : '/settings'}
      backLabel={handle ? t('profile-cosmetics-back', { defaultValue: 'Profile' }) : undefined}
    />
  );
}

export function SecurityPending() {
  const { t } = useTranslation('feed');
  return (
    <SettingsSubPagePending
      title={t('security-title', { defaultValue: 'Security' })}
      description={t('security-subtitle-sessions', {
        defaultValue: 'How you sign in, where you are signed in, and your account standing.',
      })}
    />
  );
}

export function ThemesPending() {
  const { t } = useTranslation('feed');
  return <SettingsSubPagePending title={t('settings-themes', { defaultValue: 'Theme studio' })} />;
}
