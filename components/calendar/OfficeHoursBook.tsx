/** K2 — `/office-hours/$userId`: a host's open slots, and the booking flow. */

import { useCallback, useEffect, useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { CalendarClock, X } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton } from '@/components/ui/skeleton';
import { Textarea } from '@/components/ui/textarea';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { useConfirm } from '@/components/ui/confirm-dialog';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import type { OfficeHoursPublicView, OfficeHoursSlotView } from '@/lib/calendar/types';
import { api, viewerTimeZone } from './api';
import { BookingRow } from './BookingRow';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

export default function OfficeHoursBook({ hostId }: { hostId: string }) {
  const { t, i18n } = useTranslation('f-calendar');
  const { data: session } = useSession();
  const confirm = useConfirm();
  const [view, setView] = useState<OfficeHoursPublicView | null>(null);
  const [state, setState] = useState<'loading' | 'ready' | 'missing'>('loading');
  const arrival = useArrival(state !== 'loading');
  const [picked, setPicked] = useState<OfficeHoursSlotView | null>(null);
  const [note, setNote] = useState('');
  const [busy, setBusy] = useState(false);
  const tz = useMemo(() => viewerTimeZone(), []);
  const signedIn = !!session?.user;

  const load = useCallback(async () => {
    const res = await api<{ view: OfficeHoursPublicView }>(
      `/api/office-hours/host/${encodeURIComponent(hostId)}`,
    );
    if (res.ok && res.data) {
      setView(res.data.view);
      setState('ready');
    } else setState('missing');
  }, [hostId]);

  useEffect(() => {
    void load();
  }, [load, signedIn]);

  const dayFmt = useMemo(
    () =>
      new Intl.DateTimeFormat(i18n.language, {
        weekday: 'long',
        month: 'long',
        day: 'numeric',
        timeZone: tz,
      }),
    [i18n.language, tz],
  );
  const timeFmt = useMemo(
    () =>
      new Intl.DateTimeFormat(i18n.language, { hour: 'numeric', minute: '2-digit', timeZone: tz }),
    [i18n.language, tz],
  );

  const byDay = useMemo(() => {
    const groups = new Map<string, OfficeHoursSlotView[]>();
    for (const s of view?.slots ?? []) {
      const key = dayFmt.format(new Date(s.startsAt));
      groups.set(key, [...(groups.get(key) ?? []), s]);
    }
    return [...groups.entries()];
  }, [view, dayFmt]);

  // The host's header (avatar, title, "with" line, the sessions note) and "Open times" with two days of slot buttons,
  // instead of one 256px block.
  if (state === 'loading') {
    return (
      <div className="space-y-[var(--site-section-gap)] px-4 pt-4 pb-12" aria-busy="true">
        <div aria-hidden className="flex items-start gap-3">
          <Skeleton className="size-12 shrink-0 rounded-full" />
          <div className="min-w-0 flex-1">
            <div className="flex h-7 items-center">
              <Skeleton className="h-5 w-48" />
            </div>
            <div className="flex h-5 items-center">
              <Skeleton className="h-3.5 w-28" />
            </div>
            <div className="mt-1 flex h-4 items-center">
              <Skeleton className="h-3 w-72 max-w-full" />
            </div>
          </div>
        </div>
        <section className="space-y-4">
          <h3 className="site-section-label">{t('oh-open-slots', { defaultValue: 'Open times' })}</h3>
          {[4, 3].map((n, d) => (
            <div key={d} aria-hidden className="space-y-2">
              <div className="flex h-4 items-center">
                <Skeleton className="h-3 w-32" />
              </div>
              <div className="flex flex-wrap gap-2">
                {Array.from({ length: n }, (_, i) => (
                  <Skeleton key={i} className="h-9 w-20 pointer-coarse:h-11" />
                ))}
              </div>
            </div>
          ))}
        </section>
      </div>
    );
  }
  if (state === 'missing' || !view) {
    return (
      <EmptyState
        icon={CalendarClock}
        className={arrival}
        title={t('oh-missing-title', { defaultValue: 'No office hours here' })}
        description={t('oh-missing-body', {
          defaultValue: 'This member has not published any bookable times.',
        })}
      />
    );
  }

  const book = async () => {
    if (!picked) return;
    setBusy(true);
    const res = await api(`/api/office-hours/host/${encodeURIComponent(hostId)}`, {
      method: 'POST',
      body: { startsAt: picked.startsAt, note },
    });
    setBusy(false);
    if (res.ok) {
      toast.success(
        t('oh-booked', {
          defaultValue: 'Booked. You will get a notification and a calendar file.',
        }),
      );
      setPicked(null);
      setNote('');
    } else {
      toast.error(res.error ?? t('oh-book-failed', { defaultValue: 'Could not book that slot.' }));
    }
    void load();
  };

  const cancel = async (id: string) => {
    const sure = await confirm({
      title: t('oh-cancel-title', { defaultValue: 'Cancel this booking?' }),
      description: t('oh-cancel-body', {
        defaultValue: 'The slot opens up again and the other person is told.',
      }),
      confirmLabel: t('oh-cancel-confirm', { defaultValue: 'Cancel booking' }),
      danger: true,
    });
    if (!sure) return;
    const res = await api(`/api/office-hours/bookings/${id}`, { method: 'DELETE' });
    if (res.ok) void load();
    else toast.error(res.error ?? t('oh-cancel-failed', { defaultValue: 'Could not cancel.' }));
  };

  return (
    <div className={cn('space-y-[var(--site-section-gap)] px-4 pt-4 pb-12', arrival)}>
      <header className="flex items-start gap-3">
        <UserAvatar src={view.host.image} alt="" size={48} />
        <div className="min-w-0">
          <h2 className="text-xl font-medium text-site-text">
            {view.title || t('oh-default-title', { defaultValue: 'Office hours' })}
          </h2>
          <p className="text-sm text-site-text-muted">
            {t('oh-with', {
              defaultValue: 'with {{name}}',
              name: view.host.name ?? view.host.handle ?? '',
            })}
          </p>
          {view.blurb && (
            <p className="mt-1 whitespace-pre-wrap text-sm text-site-text-muted">{view.blurb}</p>
          )}
          <p className="mt-1 text-xs text-site-text-muted">
            {t('oh-slot-info', {
              defaultValue: '{{count}}-minute sessions. Times are shown in your timezone ({{tz}}).',
              count: view.slotMin,
              tz,
            })}
          </p>
        </div>
      </header>

      {view.isHost && (
        <p className="text-sm">
          <Link to="/office-hours" className="font-medium text-site-accent hover:underline">
            {t('oh-edit-link', { defaultValue: 'Edit your office hours' })}
          </Link>
        </p>
      )}

      {view.bookings.length > 0 && (
        <section className="space-y-3" aria-labelledby="oh-bookings">
          <h3 id="oh-bookings" className="site-section-label">
            {view.isHost
              ? t('oh-upcoming-host', { defaultValue: 'Upcoming bookings' })
              : t('oh-upcoming-mine', { defaultValue: 'Your bookings' })}
          </h3>
          <ul>
            {view.bookings.map((b) => (
              <BookingRow
                key={b.id}
                booking={b}
                viewerId={session?.user?.id ?? ''}
                onCancel={() => void cancel(b.id)}
              />
            ))}
          </ul>
        </section>
      )}

      {!view.isHost && (
        <section className="space-y-4" aria-labelledby="oh-slots">
          <h3 id="oh-slots" className="site-section-label">
            {t('oh-open-slots', { defaultValue: 'Open times' })}
          </h3>
          {byDay.length === 0 ? (
            <p className="text-sm text-site-text-muted">
              {t('oh-no-slots', { defaultValue: 'Nothing is open in the next four weeks.' })}
            </p>
          ) : (
            byDay.map(([day, slots]) => (
              <div key={day} className="space-y-2">
                <h4 className="text-xs font-semibold text-site-text-muted">{day}</h4>
                <ul className="flex flex-wrap gap-2">
                  {slots.map((s) => (
                    <li key={s.startsAt}>
                      <Button
                        size="sm"
                        variant={s.mine ? 'default' : 'default'}
                        disabled={s.mine}
                        onClick={() => (signedIn ? setPicked(s) : undefined)}
                        aria-label={`${day} ${timeFmt.format(new Date(s.startsAt))}`}
                        asChild={!signedIn}
                      >
                        {signedIn ? (
                          <span>{timeFmt.format(new Date(s.startsAt))}</span>
                        ) : (
                          <Link to="/login" search={{ callbackURL: `/office-hours/${hostId}` }}>
                            {timeFmt.format(new Date(s.startsAt))}
                          </Link>
                        )}
                      </Button>
                    </li>
                  ))}
                </ul>
              </div>
            ))
          )}
          {!signedIn && (
            <p className="text-xs text-site-text-muted">
              {t('oh-sign-in-hint', { defaultValue: 'Sign in to book a time.' })}
            </p>
          )}
        </section>
      )}

      <Dialog open={!!picked} onOpenChange={(o) => !o && setPicked(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t('oh-book-title', { defaultValue: 'Book this time' })}</DialogTitle>
            <DialogDescription>
              {picked
                ? `${dayFmt.format(new Date(picked.startsAt))}, ${timeFmt.format(new Date(picked.startsAt))}`
                : ''}
            </DialogDescription>
          </DialogHeader>
          <label className="block space-y-1 text-sm text-site-text">
            {t('oh-note', { defaultValue: 'What would you like to cover? (optional)' })}
            <Textarea
              value={note}
              onChange={(e) => setNote(e.target.value)}
              maxLength={300}
              rows={3}
            />
          </label>
          <DialogFooter>
            <Button variant="default" onClick={() => setPicked(null)}>
              <X /> {t('cancel', { defaultValue: 'Cancel' })}
            </Button>
            <Button variant="default" onClick={book} disabled={busy}>
              {t('oh-confirm', { defaultValue: 'Book it' })}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
