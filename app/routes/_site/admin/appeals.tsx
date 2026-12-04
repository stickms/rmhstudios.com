/**
 * Strike-appeal review queue. Admin only.
 *
 * Pending appeals are served oldest-first by the API — an appeal queue is a
 * commitment about response time, so the longest-waiting user is always the
 * next card. Overturning an appeal voids the strike and lifts the auto-ban it
 * caused; that happens server-side in POST /api/admin/appeals/$id.
 */

import { useRefusalText } from '@/components/errors/useRefusalText';
import { createFileRoute } from '@tanstack/react-router';
import { useCallback, useEffect, useState } from 'react';
import { Gavel, ShieldCheck, ShieldX, Clock } from 'lucide-react';
import { toast } from '@/lib/toast';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import type { TabItem } from '@/components/ui/tabs';
import { PageTabs } from '@/components/feed/PageTabs';
import { AdminBody } from '@/components/admin/AdminBody';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { EmptyState } from '@/components/ui/empty-state';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { Textarea } from '@/components/ui/textarea';
import { api } from '@/lib/contract/client';
import { decideAdminAppealApi, getAdminAppealsApi } from '@/lib/admin/admin-ops.contract';
import { useArrival } from '@/components/ui/arrive';
import { RemovalReviewsPanel } from '@/components/admin/RemovalReviewsPanel';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

export const Route = createFileRoute('/_site/admin/appeals')({
  head: () => ({ meta: [{ title: 'Strike Appeals | RMH Studios' }] }),
  component: AdminAppealsPage,
});

type View = 'PENDING' | 'UPHELD' | 'OVERTURNED';
/** The strike views plus s15-16's "Removal reviews" tab, which has its own panel and queries. */
type Tab = View | 'REMOVALS';

interface QueueUser {
  id: string;
  name: string | null;
  image: string | null;
  handle: string | null;
}

interface Appeal {
  id: string;
  reason: string;
  createdAt: string;
  expiresAt: string | null;
  entityType: string | null;
  entityId: string | null;
  appealStatus: View;
  appealText: string | null;
  appealedAt: string | null;
  appealNote: string | null;
  decidedAt: string | null;
  user: QueueUser;
  issuedBy: QueueUser;
  decidedBy: QueueUser | null;
}

function AdminAppealsPage() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('admin');
  const refusalText = useRefusalText();
  const [tab, setTab] = useState<Tab>('PENDING');
  const view: View = tab === 'REMOVALS' ? 'PENDING' : tab;
  const [items, setItems] = useState<Appeal[]>([]);
  const [counts, setCounts] = useState<Record<string, number>>({});
  const [loading, setLoading] = useState(true);
  const [busyId, setBusyId] = useState<string | null>(null);
  const arrival = useArrival(!loading);
  const [notes, setNotes] = useState<Record<string, string>>({});

  const load = useCallback(async (v: View) => {
    setLoading(true);
    try {
      const data = await api(getAdminAppealsApi, { query: { status: v }, retries: 0 });
      setItems(data.items ?? []);
      setCounts(data.counts ?? {});
    } catch {
      // A failed load leaves the queue as it was (the old code ignored non-2xx).
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (tab !== 'REMOVALS') load(view);
  }, [tab, view, load]);

  const decide = async (id: string, action: 'uphold' | 'overturn') => {
    setBusyId(id);
    try {
      let data;
      try {
        data = await api(decideAdminAppealApi, {
          params: { id },
          body: { action, note: notes[id]?.trim() || undefined },
        });
      } catch (e) {
        toast.error(refusalText.maybe(e) ?? t('action-failed-appeals', { defaultValue: 'Action failed' }));
        return;
      }
      toast.success(
        action === 'overturn'
          ? data.banLifted
            ? t('appeal-overturned-unbanned', {
                defaultValue: 'Strike removed and the automatic ban was lifted.',
              })
            : t('appeal-overturned-toast', { defaultValue: 'Strike removed.' })
          : t('appeal-upheld-toast', { defaultValue: 'Strike upheld.' }),
      );
      setItems((prev) => prev.filter((a) => a.id !== id));
      load(view);
    } finally {
      setBusyId(null);
    }
  };

  const tabs: TabItem[] = [
    {
      id: 'PENDING',
      label: t('appeals-pending', { defaultValue: 'Pending' }),
      icon: Clock,
      badge: counts.PENDING || undefined,
    },
    {
      id: 'OVERTURNED',
      label: t('appeals-overturned', { defaultValue: 'Overturned' }),
      icon: ShieldCheck,
      count: counts.OVERTURNED || undefined,
    },
    {
      id: 'UPHELD',
      label: t('appeals-upheld', { defaultValue: 'Upheld' }),
      icon: ShieldX,
      count: counts.UPHELD || undefined,
    },
    {
      id: 'REMOVALS',
      label: t('appeals-removal-reviews', { defaultValue: 'Removal reviews' }),
      icon: Gavel,
    },
  ];

  return (
    <PageLayout
      title={t('appeals-queue', { defaultValue: 'Strike Appeals' })}
      description={t('appeals-queue-description', {
        defaultValue:
          'Users contesting a strike. Overturning removes the strike and lifts any ban it triggered.',
      })}
      wide
      backTo="/admin"
    >
      <PageTabs
          tabs={tabs}
          value={tab}
          onChange={(id) => setTab(id as Tab)}
          aria-label={t('appeals-queue', { defaultValue: 'Strike Appeals' })}
        />
      <AdminBody>

        {tab === 'REMOVALS' ? (
          <RemovalReviewsPanel />
        ) : loading ? (
          <AdminRowsSkeleton
            label={t('appeals-loading', { defaultValue: 'Loading appeals' })}
            rows={4}
            lines={['t-meta', 't-body', 't-body']}
            widths={['30%', '85%', '45%']}
            lineClassName="mt-2"
            actions={2}
            listClassName="divide-y divide-site-border"
            rowClassName="py-4 first:pt-0 last:pb-0"
          />
        ) : items.length === 0 ? (
          <EmptyState
            className={arrival}
            icon={Gavel}
            title={t('appeals-empty', { defaultValue: 'No appeals here. The queue is clear.' })}
          />
        ) : (
          <ul className={cn('divide-y divide-site-border', arrival)}>
            {items.map((a) => (
              <li key={a.id} className="py-4 first:pt-0 last:pb-0">
                <div className="flex flex-wrap items-center gap-2">
                  <Badge variant="danger">
                    {t('strike', { defaultValue: 'Strike' })}
                  </Badge>
                  {a.entityType && (
                    <Badge variant="default">
                      {a.entityType}
                    </Badge>
                  )}
                  <span className="t-meta">
                    {t('issued-ago', {
                      defaultValue: 'issued {{when}}',
                      when: fmt.relative(new Date(a.createdAt)),
                    })}
                  </span>
                  {a.appealedAt && (
                    <span className="t-meta">
                      ·{' '}
                      {t('appealed-ago', {
                        defaultValue: 'appealed {{when}}',
                        when: fmt.relative(new Date(a.appealedAt)),
                      })}
                    </span>
                  )}
                </div>

                <p className="mt-2 t-body text-site-text">{a.reason}</p>

                <div className="t-body mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 text-site-text-muted">
                  <span className="inline-flex items-center gap-1.5">
                    <UserAvatar
                      src={a.user.image}
                      alt={a.user.name || t('user', { defaultValue: 'User' })}
                      size={20}
                      fallbackName={a.user.name || 'U'}
                    />
                    <strong className="font-semibold text-site-text">{a.user.name || a.user.handle}</strong>
                  </span>
                  <span className="inline-flex items-center gap-1.5">
                    {t('issued-by', { defaultValue: 'issued by' })}
                    <strong className="font-semibold text-site-text">
                      {a.issuedBy.name || a.issuedBy.handle}
                    </strong>
                  </span>
                  {a.decidedBy && (
                    <span className="inline-flex items-center gap-1.5">
                      {t('decided-by', { defaultValue: 'decided by' })}
                      <strong className="font-semibold text-site-text">
                        {a.decidedBy.name || a.decidedBy.handle}
                      </strong>
                    </span>
                  )}
                </div>

                {a.appealText && (
                  <div className="mt-3 border-s-2 border-site-border ps-3">
                    <p className="t-label">
                      {t('user-appeal', { defaultValue: "User's appeal" })}
                    </p>
                    <p className="mt-1 whitespace-pre-wrap t-body text-site-text">
                      {a.appealText}
                    </p>
                  </div>
                )}

                {a.appealNote && view !== 'PENDING' && (
                  <div className="mt-3 border-s-2 border-site-border ps-3">
                    <p className="t-label">
                      {t('decision-note', { defaultValue: 'Decision note' })}
                    </p>
                    <p className="mt-1 whitespace-pre-wrap t-body text-site-text">
                      {a.appealNote}
                    </p>
                  </div>
                )}

                {view === 'PENDING' && (
                  <div className="mt-3 space-y-2">
                    <Textarea
                      rows={2}
                      value={notes[a.id] ?? ''}
                      onChange={(e) => setNotes((n) => ({ ...n, [a.id]: e.target.value }))}
                      maxLength={1000}
                      placeholder={t('decision-note-placeholder', {
                        defaultValue: 'Optional note — the user sees this verbatim.',
                      })}
                      aria-label={t('decision-note', { defaultValue: 'Decision note' })}
                    />
                    <div className="flex flex-wrap gap-2">
                      <Button
                        variant="default"
                        disabled={busyId === a.id}
                        onClick={() => decide(a.id, 'overturn')}
                      >
                        <ShieldCheck className="size-4" aria-hidden />
                        {t('overturn', { defaultValue: 'Overturn strike' })}
                      </Button>
                      <Button
                        variant="danger"
                        disabled={busyId === a.id}
                        onClick={() => decide(a.id, 'uphold')}
                      >
                        <ShieldX className="size-4" aria-hidden />
                        {t('uphold', { defaultValue: 'Uphold strike' })}
                      </Button>
                    </div>
                  </div>
                )}
              </li>
            ))}
          </ul>
        )}
      </AdminBody>
    </PageLayout>
  );
}
