/** K2 — `/office-hours`: publish weekly windows and manage bookings. */

import { useEffect, useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { CalendarClock, Plus, Trash2 } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { Switch } from '@/components/ui/switch';
import { Textarea } from '@/components/ui/textarea';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { CopyButton } from '@/components/ui/copy-button';
import { OFFICE_HOURS_SLOT_LENGTHS } from '@/lib/calendar/office-hours';
import { SITE_URL } from '@/lib/seo';
import type { OfficeHoursBookingView, OfficeHoursConfigView } from '@/lib/calendar/types';
import { api, viewerTimeZone } from './api';
import { BookingRow } from './BookingRow';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

interface Draft extends OfficeHoursConfigView {
  /** Window times as HH:MM strings for the inputs. */
  rows: { weekday: number; start: string; end: string }[];
}

const pad = (n: number) => String(n).padStart(2, '0');
const toHHMM = (m: number) => `${pad(Math.floor(m / 60))}:${pad(m % 60)}`;
const fromHHMM = (v: string) => {
  const [h, m] = v.split(':').map(Number);
  return (h || 0) * 60 + (m || 0);
};

export default function OfficeHoursManage() {
  const { t, i18n } = useTranslation('f-calendar');
  const { data: session, isPending } = useSession();
  const confirm = useConfirm();
  const tz = useMemo(() => viewerTimeZone(), []);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [asHost, setAsHost] = useState<OfficeHoursBookingView[]>([]);
  const [asGuest, setAsGuest] = useState<OfficeHoursBookingView[]>([]);
  const [saving, setSaving] = useState(false);
  const userId = session?.user?.id;
  const arrival = useArrival(!isPending && !(userId && !draft));

  const load = async () => {
    const res = await api<{
      config: OfficeHoursConfigView | null;
      asHost: OfficeHoursBookingView[];
      asGuest: OfficeHoursBookingView[];
    }>('/api/office-hours');
    const cfg = res.data?.config;
    setDraft({
      title: cfg?.title ?? '',
      blurb: cfg?.blurb ?? '',
      tz: cfg?.tz ?? tz,
      slotMin: cfg?.slotMin ?? 30,
      maxPerWeek: cfg?.maxPerWeek ?? null,
      enabled: cfg?.enabled ?? true,
      windows: cfg?.windows ?? [],
      rows: (cfg?.windows ?? []).map((w) => ({
        weekday: w.weekday,
        start: toHHMM(w.startMinute),
        end: toHHMM(w.endMinute),
      })),
    });
    setAsHost(res.data?.asHost ?? []);
    setAsGuest(res.data?.asGuest ?? []);
  };

  useEffect(() => {
    if (!isPending && userId) void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isPending, userId]);

  const weekdayName = (d: number) =>
    new Intl.DateTimeFormat(i18n.language, { weekday: 'long', timeZone: 'UTC' }).format(
      new Date(Date.UTC(2026, 9, 11 + d)),
    );

  if (isPending || (userId && !draft)) return <OfficeHoursManageSkeleton />;
  if (!userId || !draft) {
    return (
      <SignedOutPrompt
        icon={CalendarClock}
        className={arrival}
        title={t('oh-manage-signed-out', { defaultValue: 'Sign in to offer office hours' })}
        callbackURL="/office-hours"
      />
    );
  }

  const set = (patch: Partial<Draft>) => setDraft({ ...draft, ...patch });

  const save = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    const res = await api('/api/office-hours', {
      method: 'PUT',
      body: {
        title: draft.title,
        blurb: draft.blurb,
        tz: draft.tz,
        slotMin: draft.slotMin,
        maxPerWeek: draft.maxPerWeek,
        enabled: draft.enabled,
        windows: draft.rows.map((r) => ({
          weekday: r.weekday,
          startMinute: fromHHMM(r.start),
          endMinute: fromHHMM(r.end) || 1440,
        })),
      },
    });
    setSaving(false);
    if (res.ok) toast.success(t('oh-saved', { defaultValue: 'Office hours saved.' }));
    else toast.error(res.error ?? t('oh-save-failed', { defaultValue: 'Could not save.' }));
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

  const publicUrl = `${SITE_URL}/office-hours/${userId}`;

  return (
    <div className={cn('space-y-[var(--site-section-gap)] px-4 pt-4 pb-12', arrival)}>
      <form onSubmit={save} className="space-y-4 py-5">
        <div className="flex items-center justify-between gap-3">
          <h2 className="text-lg font-medium text-site-text">
            {t('oh-manage-title', { defaultValue: 'Your office hours' })}
          </h2>
          <label className="flex items-center gap-2 text-sm text-site-text-muted">
            <Switch
              checked={draft.enabled}
              onCheckedChange={(v) => set({ enabled: v })}
              aria-label={t('oh-enabled', { defaultValue: 'Accepting bookings' })}
            />
            {t('oh-enabled', { defaultValue: 'Accepting bookings' })}
          </label>
        </div>
        <label className="block space-y-1 text-sm text-site-text">
          {t('oh-title-label', { defaultValue: 'Title' })}
          <Input
            value={draft.title}
            maxLength={80}
            onChange={(e) => set({ title: e.target.value })}
            placeholder={t('oh-title-ph', { defaultValue: 'Feedback on your build' })}
          />
        </label>
        <label className="block space-y-1 text-sm text-site-text">
          {t('oh-blurb-label', { defaultValue: 'What can people book you for?' })}
          <Textarea
            value={draft.blurb}
            maxLength={300}
            rows={2}
            onChange={(e) => set({ blurb: e.target.value })}
          />
        </label>
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="block space-y-1 text-sm text-site-text">
            {t('oh-slot-label', { defaultValue: 'Session length' })}
            <Select
              value={String(draft.slotMin)}
              onChange={(e) => set({ slotMin: Number(e.target.value) })}
            >
              {OFFICE_HOURS_SLOT_LENGTHS.map((n) => (
                <option key={n} value={n}>
                  {t('oh-minutes', { defaultValue_one: '{{count}} minute', defaultValue: '{{count}} minutes', count: n })}
                </option>
              ))}
            </Select>
          </label>
          <label className="block space-y-1 text-sm text-site-text">
            {t('oh-max-label', { defaultValue: 'Max bookings per week' })}
            <Input
              type="number"
              min={1}
              max={100}
              value={draft.maxPerWeek ?? ''}
              placeholder={t('oh-max-ph', { defaultValue: 'No limit' })}
              onChange={(e) => set({ maxPerWeek: e.target.value ? Number(e.target.value) : null })}
            />
          </label>
        </div>

        <fieldset className="space-y-2">
          <legend className="text-sm font-medium text-site-text">
            {t('oh-windows', { defaultValue: 'Weekly windows' })}
          </legend>
          <p className="text-xs text-site-text-muted">
            {t('oh-windows-help', {
              defaultValue: 'Times are in your timezone ({{tz}}) and repeat every week.',
              tz: draft.tz,
            })}
          </p>
          {draft.rows.map((r, i) => (
            <div key={i} className="flex flex-wrap items-end gap-2">
              <label className="space-y-1 text-xs text-site-text-muted">
                {t('oh-day', { defaultValue: 'Day' })}
                <Select
                  value={String(r.weekday)}
                  onChange={(e) =>
                    set({
                      rows: draft.rows.map((x, j) =>
                        j === i ? { ...x, weekday: Number(e.target.value) } : x,
                      ),
                    })
                  }
                >
                  {[1, 2, 3, 4, 5, 6, 0].map((d) => (
                    <option key={d} value={d}>
                      {weekdayName(d)}
                    </option>
                  ))}
                </Select>
              </label>
              <label className="space-y-1 text-xs text-site-text-muted">
                {t('oh-from', { defaultValue: 'From' })}
                <Input
                  type="time"
                  step={900}
                  value={r.start}
                  onChange={(e) =>
                    set({
                      rows: draft.rows.map((x, j) =>
                        j === i ? { ...x, start: e.target.value } : x,
                      ),
                    })
                  }
                />
              </label>
              <label className="space-y-1 text-xs text-site-text-muted">
                {t('oh-to', { defaultValue: 'To' })}
                <Input
                  type="time"
                  step={900}
                  value={r.end}
                  onChange={(e) =>
                    set({
                      rows: draft.rows.map((x, j) => (j === i ? { ...x, end: e.target.value } : x)),
                    })
                  }
                />
              </label>
              <Button
                type="button"
                variant="default"
                size="icon"
                aria-label={t('oh-remove-window', { defaultValue: 'Remove window' })}
                onClick={() => set({ rows: draft.rows.filter((_, j) => j !== i) })}
              >
                <Trash2 />
              </Button>
            </div>
          ))}
          {draft.rows.length < 14 && (
            <Button
              type="button"
              variant="default"
              size="sm"
              onClick={() =>
                set({ rows: [...draft.rows, { weekday: 2, start: '18:00', end: '20:00' }] })
              }
            >
              <Plus /> {t('oh-add-window', { defaultValue: 'Add a window' })}
            </Button>
          )}
        </fieldset>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <CopyButton
            value={publicUrl}
            variant="default"
            size="sm"
            label={t('oh-copy-link', { defaultValue: 'Copy booking link' })}
          >
            {t('oh-copy-link', { defaultValue: 'Copy booking link' })}
          </CopyButton>
          <div className="flex gap-2">
            <Link to="/office-hours/$userId" params={{ userId }}>
              <Button type="button" variant="default">
                {t('oh-preview', { defaultValue: 'View page' })}
              </Button>
            </Link>
            <Button type="submit" variant="default" disabled={saving}>
              {t('oh-save', { defaultValue: 'Save' })}
            </Button>
          </div>
        </div>
      </form>

      <section className="space-y-3" aria-labelledby="oh-host-list">
        <h2 id="oh-host-list" className="site-section-label">
          {t('oh-upcoming-host', { defaultValue: 'Upcoming bookings' })}
        </h2>
        {asHost.length === 0 ? (
          <p className="text-sm text-site-text-muted">
            {t('oh-none-host', { defaultValue: 'No one has booked you yet.' })}
          </p>
        ) : (
          <ul>
            {asHost.map((b) => (
              <BookingRow
                key={b.id}
                booking={b}
                viewerId={userId}
                onCancel={() => void cancel(b.id)}
              />
            ))}
          </ul>
        )}
      </section>

      <section className="space-y-3" aria-labelledby="oh-guest-list">
        <h2 id="oh-guest-list" className="site-section-label">
          {t('oh-upcoming-mine', { defaultValue: 'Your bookings' })}
        </h2>
        {asGuest.length === 0 ? (
          <p className="text-sm text-site-text-muted">
            {t('oh-none-guest', { defaultValue: 'You have not booked anyone.' })}
          </p>
        ) : (
          <ul>
            {asGuest.map((b) => (
              <BookingRow
                key={b.id}
                booking={b}
                viewerId={userId}
                onCancel={() => void cancel(b.id)}
              />
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

/**
 * The settings page before the member's draft arrives: the form's heading, every label and the legend are static, so
 * they render; the switch, fields, one weekly window and the two booking lists wait at their controls' sizes. It used to
 * be one 256px block in place of a form about three times that height.
 */
function OfficeHoursManageSkeleton() {
  const { t } = useTranslation('f-calendar');
  const field = <Skeleton className="h-10 w-full" />;
  return (
    <div className="space-y-[var(--site-section-gap)] px-4 pt-4 pb-12" aria-busy="true">
      <div className="space-y-4 py-5">
        <div className="flex items-center justify-between gap-3">
          <h2 className="text-lg font-medium text-site-text">
            {t('oh-manage-title', { defaultValue: 'Your office hours' })}
          </h2>
          <span className="flex items-center gap-2 text-sm text-site-text-muted">
            <Skeleton className="h-4 w-11 rounded-site" />
            {t('oh-enabled', { defaultValue: 'Accepting bookings' })}
          </span>
        </div>
        <div className="space-y-1 text-sm text-site-text">
          <p>{t('oh-title-label', { defaultValue: 'Title' })}</p>
          {field}
        </div>
        <div className="space-y-1 text-sm text-site-text">
          <p>{t('oh-blurb-label', { defaultValue: 'What can people book you for?' })}</p>
          <Skeleton className="h-28 w-full" />
        </div>
        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1 text-sm text-site-text">
            <p>{t('oh-slot-label', { defaultValue: 'Session length' })}</p>
            {field}
          </div>
          <div className="space-y-1 text-sm text-site-text">
            <p>{t('oh-max-label', { defaultValue: 'Max bookings per week' })}</p>
            {field}
          </div>
        </div>
        <div className="space-y-2">
          <p className="text-sm font-medium text-site-text">{t('oh-windows', { defaultValue: 'Weekly windows' })}</p>
          <div className="flex h-4 items-center">
            <Skeleton className="h-3 w-64 max-w-full" />
          </div>
          <div className="flex flex-wrap items-end gap-2">
            {[t('oh-day', { defaultValue: 'Day' }), t('oh-from', { defaultValue: 'From' }), t('oh-to', { defaultValue: 'To' })].map(
              (label) => (
                <div key={label} className="space-y-1 text-xs text-site-text-muted">
                  <p>{label}</p>
                  <Skeleton className="h-10 w-32" />
                </div>
              ),
            )}
            <Skeleton className="size-9 pointer-coarse:size-11" />
          </div>
          <Button type="button" variant="default" size="sm" disabled>
            <Plus /> {t('oh-add-window', { defaultValue: 'Add a window' })}
          </Button>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <Button type="button" variant="default" size="sm" disabled>
            {t('oh-copy-link', { defaultValue: 'Copy booking link' })}
          </Button>
          <div className="flex gap-2">
            <Button type="button" variant="default" disabled>
              {t('oh-preview', { defaultValue: 'View page' })}
            </Button>
            <Button type="button" variant="default" disabled>
              {t('oh-save', { defaultValue: 'Save' })}
            </Button>
          </div>
        </div>
      </div>
      <section className="space-y-3">
        <h2 className="site-section-label">{t('oh-upcoming-host', { defaultValue: 'Upcoming bookings' })}</h2>
        <SkeletonText variant="t-body" widths={['12rem']} />
      </section>
      <section className="space-y-3">
        <h2 className="site-section-label">{t('oh-upcoming-mine', { defaultValue: 'Your bookings' })}</h2>
        <SkeletonText variant="t-body" widths={['12rem']} />
      </section>
    </div>
  );
}
