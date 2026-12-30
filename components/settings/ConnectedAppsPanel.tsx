/** "Connected apps" on /settings/security: the games and apps signed in with this account, and signing one out. */
import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Gamepad2, LogOut } from 'lucide-react';
import { api } from '@/lib/contract/client';
import { type ConnectedApp, endConnectedAppApi, listConnectedAppsApi } from '@/lib/auth/oauth-grants.contract';
import { useSession } from '@/components/Providers';
import { SettingsSection } from '@/components/settings/SettingsSection';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { IconButton } from '@/components/ui/icon-button';
import { useArrival } from '@/components/ui/arrive';
import { Skeleton } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';
import { toast } from '@/lib/toast';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

export function ConnectedAppsPanel() {
  const { t } = useTranslation('feed');
  const fmt = useLocaleFormat();
  const confirm = useConfirm();
  const queryClient = useQueryClient();
  const { data: session } = useSession();
  const key = ['connected-apps', session?.user?.id];
  const { data, isPending, isError, refetch } = useQuery({
    queryKey: key,
    queryFn: () => api(listConnectedAppsApi),
    enabled: Boolean(session?.user),
  });
  const arrival = useArrival(!isPending);
  const [ending, setEnding] = useState<string | null>(null);

  const end = async (app: ConnectedApp) => {
    const confirmed = await confirm({
      title: t('connected-apps-end-title', { defaultValue: 'Sign out of {{app}}?', app: app.name }),
      description: t('connected-apps-end-text', {
        defaultValue: 'It is signed out on every device. You can sign in there again.',
      }),
      confirmLabel: t('connected-apps-end', { defaultValue: 'Sign out' }),
      danger: true,
    });
    if (!confirmed) return;
    setEnding(app.clientId);
    try {
      await api(endConnectedAppApi, { params: { clientId: app.clientId } });
      await queryClient.invalidateQueries({ queryKey: key });
    } catch {
      toast.error(t('connected-apps-end-failed', { defaultValue: 'Could not sign out of that app.' }));
    } finally {
      setEnding(null);
    }
  };

  return (
    <SettingsSection
      id="connected-apps"
      title={t('connected-apps-title', { defaultValue: 'Connected apps' })}
      description={t('connected-apps-text', {
        defaultValue: 'Games and apps where you signed in with RMH Studios.',
      })}
    >
      {isPending ? (
        <Skeleton className="h-14 w-full" />
      ) : isError ? (
        <div className={cn('flex flex-wrap items-center justify-between gap-3 py-2', arrival)}>
          <p className="text-sm text-site-text-muted">
            {t('connected-apps-failed', { defaultValue: 'Could not load your connected apps.' })}
          </p>
          <Button size="sm" onClick={() => void refetch()}>
            {t('connected-apps-retry', { defaultValue: 'Try again' })}
          </Button>
        </div>
      ) : data.apps.length === 0 ? (
        <p className={cn('text-sm text-site-text-muted', arrival)}>
          {t('connected-apps-none', { defaultValue: 'None yet.' })}
        </p>
      ) : (
        <ul className={cn('divide-y divide-site-border', arrival)}>
          {data.apps.map((app) => (
            <li key={app.clientId} className="flex items-center gap-3 py-2">
              <Gamepad2 className="size-4 shrink-0 text-site-text-muted" aria-hidden />
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium text-site-text">{app.name}</p>
                <p className="text-xs text-site-text-muted">
                  {t('connected-apps-since', {
                    defaultValue: 'Since {{when}}',
                    when: fmt.date(new Date(app.since)),
                  })}
                </p>
              </div>
              <IconButton
                icon={LogOut}
                label={t('connected-apps-end-label', { defaultValue: 'Sign out of {{app}}', app: app.name })}
                onClick={() => void end(app)}
                disabled={ending !== null}
                className="hover:text-site-danger"
              />
            </li>
          ))}
        </ul>
      )}
    </SettingsSection>
  );
}
