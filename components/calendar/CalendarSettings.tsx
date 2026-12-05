/** K3 — the calendar section of /settings/notifications (it was `/settings/calendar`): the private calendar feed, plus shortcuts to polls and office hours. */

import { useEffect, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { ChevronRight, RefreshCw } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { CopyButton } from '@/components/ui/copy-button';
import { Input } from '@/components/ui/input';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { Skeleton } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { Switch } from '@/components/ui/switch';
import { useConfirm } from '@/components/ui/confirm-dialog';
import type { CalendarFeedView } from '@/lib/calendar/types';
import { api } from './api';
import { SettingsSection } from '@/components/settings/SettingsSection';

export default function CalendarSettings() {
  const { t, i18n } = useTranslation('f-calendar');
  const { data: session, isPending } = useSession();
  const confirm = useConfirm();
  const [feed, setFeed] = useState<CalendarFeedView | null>(null);
  const [busy, setBusy] = useState(false);
  const signedIn = !!session?.user;
  const arrival = useArrival(feed !== null);

  useEffect(() => {
    if (isPending || !signedIn) return;
    void api<{ feed: CalendarFeedView }>('/api/calendar-feed').then((r) =>
      setFeed(r.data?.feed ?? null),
    );
  }, [isPending, signedIn]);

  // While the session resolves the sections render as for a member, with the link row and the slot rows waiting: a
  // 192px block used to stand in for both section titles and descriptions.
  if (!isPending && !signedIn) {
    return (
      <SignedOutPrompt
        title={t('feed-signed-out', { defaultValue: 'Sign in to get your calendar feed' })}
        callbackURL="/settings/notifications#calendar"
      />
    );
  }

  const patch = async (body: object, okMessage?: string) => {
    setBusy(true);
    const res = await api<{ feed: CalendarFeedView }>('/api/calendar-feed', {
      method: 'PATCH',
      body,
    });
    setBusy(false);
    if (res.ok && res.data) {
      setFeed(res.data.feed);
      if (okMessage) toast.success(okMessage);
    } else
      toast.error(
        res.error ?? t('feed-error', { defaultValue: 'Could not update your calendar feed.' }),
      );
  };

  const rotate = async () => {
    const sure = await confirm({
      title: t('feed-rotate-title', { defaultValue: 'Make a new link?' }),
      description: t('feed-rotate-body', {
        defaultValue:
          'The old link stops working. Calendar apps subscribed to it will need the new one.',
      }),
      confirmLabel: t('feed-rotate-confirm', { defaultValue: 'Make a new link' }),
      danger: true,
    });
    if (sure)
      await patch({ rotate: true }, t('feed-rotated', { defaultValue: 'New link created.' }));
  };

  const toggleSlot = (id: string, on: boolean) => {
    if (!feed) return;
    const chosen = new Set(feed.slots.filter((s) => s.optedIn).map((s) => s.id));
    if (on) chosen.add(id);
    else chosen.delete(id);
    void patch({ slotIds: [...chosen] });
  };

  return (
    <>
      <SettingsSection
        id="calendar"
        title={t('feed-title', { defaultValue: 'Calendar feed' })}
        description={t('feed-intro', {
          defaultValue:
            'One private link for Google Calendar, Apple Calendar or Outlook: events you RSVP to, tournaments you entered, office hours, locked-in polls and the game nights you pick below.',
        })}
        action={
          <label className="flex items-center gap-2 text-sm text-site-text-muted">
            <Switch
              checked={feed?.enabled ?? false}
              disabled={busy || !feed}
              onCheckedChange={(v) => void patch({ enabled: v })}
              aria-label={t('feed-enabled', { defaultValue: 'Feed on' })}
            />
            {t('feed-enabled', { defaultValue: 'Feed on' })}
          </label>
        }
      >
        {feed === null ? (
          <Skeleton className="h-11" />
        ) : feed.url ? (
          <div className={cn('space-y-2', arrival)}>
            <label className="block space-y-1 text-sm text-site-text">
              {t('feed-url', { defaultValue: 'Subscribe link' })}
              <div className="flex gap-2">
                <Input readOnly value={feed.url} onFocus={(e) => e.currentTarget.select()} />
                <CopyButton
                  value={feed.url}
                  variant="default"
                  label={t('feed-copy', { defaultValue: 'Copy link' })}
                />
              </div>
            </label>
            <p className="text-xs text-site-text-muted">
              {t('feed-private', {
                defaultValue:
                  'Anyone with this link can see your schedule. Keep it private, and make a new one if it leaks.',
              })}
            </p>
            <Button variant="default" size="sm" onClick={rotate} disabled={busy}>
              <RefreshCw /> {t('feed-rotate', { defaultValue: 'Make a new link' })}
            </Button>
          </div>
        ) : (
          <Button
            variant="default"
            className={arrival}
            onClick={() => void patch({ enabled: true })}
            disabled={busy}
          >
            {t('feed-create', { defaultValue: 'Create my calendar link' })}
          </Button>
        )}
      </SettingsSection>

      <SettingsSection
        title={t('feed-slots-title', { defaultValue: 'Game nights and scheduled drops' })}
        description={t('feed-slots-body', {
          defaultValue: 'Pick the programming-grid entries you want in your calendar.',
        })}
      >
        {feed === null ? (
          <ul aria-hidden className="space-y-3">
            {[0, 1, 2].map((i) => (
              <li key={i} className="settings-row">
                <span className="min-w-0">
                  <span className="flex h-5 items-center">
                    <Skeleton className={i % 2 ? 'h-3.5 w-32' : 'h-3.5 w-44'} />
                  </span>
                  <span className="flex h-4 items-center">
                    <Skeleton className="h-3 w-28" />
                  </span>
                </span>
                <Skeleton className="h-4 w-11 rounded-site" />
              </li>
            ))}
          </ul>
        ) : feed.slots.length === 0 ? (
          <p className={cn('text-sm text-site-text-muted', arrival)}>
            {t('feed-slots-none', { defaultValue: 'Nothing is scheduled right now.' })}
          </p>
        ) : (
          <ul className={cn('space-y-3', arrival)}>
            {feed.slots.map((s) => (
              <li
                key={s.id}
                className="settings-row"
              >
                <span className="min-w-0">
                  <span className="block truncate text-sm font-semibold text-site-text">
                    {s.title}
                  </span>
                  <span className="block text-xs text-site-text-muted">
                    {new Intl.DateTimeFormat(i18n.language, {
                      weekday: 'short',
                      month: 'short',
                      day: 'numeric',
                      hour: 'numeric',
                      minute: '2-digit',
                    }).format(new Date(s.startsAt))}
                  </span>
                </span>
                <Switch
                  checked={s.optedIn}
                  disabled={busy}
                  onCheckedChange={(v) => toggleSlot(s.id, v)}
                  aria-label={t('feed-slot-toggle', {
                    defaultValue: 'Add {{title}} to my calendar',
                    title: s.title,
                  })}
                />
              </li>
            ))}
          </ul>
        )}
      </SettingsSection>

      <nav aria-label={t('feed-more', { defaultValue: 'More scheduling tools' })}>
        <Link to="/calendar" search={{ tab: 'yours' }} className="settings-row">
          <span className="settings-row__name">
            {t('feed-link-calendar', { defaultValue: 'Your calendar' })}
          </span>
          <ChevronRight className="settings-row__mark rtl:-scale-x-100" aria-hidden />
        </Link>
        <Link to="/when" className="settings-row">
          <span className="settings-row__name">
            {t('feed-link-polls', { defaultValue: 'Find a time (availability polls)' })}
          </span>
          <ChevronRight className="settings-row__mark rtl:-scale-x-100" aria-hidden />
        </Link>
        <Link to="/office-hours" className="settings-row">
          <span className="settings-row__name">
            {t('feed-link-oh', { defaultValue: 'Your office hours' })}
          </span>
          <ChevronRight className="settings-row__mark rtl:-scale-x-100" aria-hidden />
        </Link>
      </nav>
    </>
  );
}
