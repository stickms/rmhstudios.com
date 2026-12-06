/**
 * A party's journal tab: the game master's dated write-ups of each session, read by every member.
 *
 * A list (the pinned entry first, then newest session first), a reader for one entry, and an editor that loads only when
 * the game master opens it (it carries the zod schema, which stays off the party's first chunk). Titles and bodies are
 * member text: `dir="auto"`, plain text with its paragraphs kept, never made into links. A taken-down entry reads
 * "Removed by a moderator" for the game master and is absent for the players. Asks again every 30 seconds while the page
 * is visible; there is no socket.
 */
import { lazy, useState } from 'react';
import { ArrowLeft, Flag, Pencil, Pin, PinOff, Plus, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { EmptyState } from '@/components/ui/empty-state';
import { ListRow } from '@/components/ui/list-row';
import { Skeleton } from '@/components/ui/skeleton';
import { ArrivalSuspense, useArrival, useArrivingKeys } from '@/components/ui/arrive';
import { api, apiQuery } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { cn } from '@/lib/utils';
import { JOURNAL_REFETCH_MS } from '@features/rmhcharacters/engine/journal';
import {
  deleteJournalEntryApi,
  listJournalApi,
  updateJournalEntryApi,
  type JournalEntry,
} from '@features/rmhcharacters/engine/journal.contract';

// The editor carries the schema (zod); the report dialog carries the report schema. Both load behind a click.
const PartyJournalEditor = lazy(() => import('./PartyJournalEditor').then((m) => ({ default: m.PartyJournalEditor })));
const ReportDialog = lazy(() =>
  import('@/components/moderation/ReportDialog').then((m) => ({ default: m.ReportDialog })),
);

export const partyJournalKey = (id: string) => apiQuery(listJournalApi, { params: { id } }).queryKey;

/** A calendar day (`YYYY-MM-DD`) in the reader's language. A day has no time zone, so it is formatted as UTC. */
function useDayLabel() {
  const { i18n } = useTranslation('party-journal');
  return (day: string): string => {
    const [y, m, d] = day.split('-').map(Number);
    if (!y || !m || !d) return day;
    return new Intl.DateTimeFormat(i18n.language, { dateStyle: 'medium', timeZone: 'UTC' }).format(
      new Date(Date.UTC(y, m - 1, d)),
    );
  };
}

type View = { kind: 'list' } | { kind: 'edit'; entry: JournalEntry | null } | { kind: 'read'; id: string };

export function PartyJournal({ partyId }: { partyId: string }) {
  const { t } = useTranslation('party-journal');
  const q = useQuery({
    ...apiQuery(listJournalApi, { params: { id: partyId } }),
    refetchInterval: JOURNAL_REFETCH_MS,
    refetchIntervalInBackground: false,
    refetchOnWindowFocus: true,
    retry: false,
  });
  const arrive = useArrival(q.isSuccess);
  const [view, setView] = useState<View>({ kind: 'list' });
  // Older pages read from a click; the first page is the query's and is read again by the poll.
  const [older, setOlder] = useState<{ entries: JournalEntry[]; next: string | null } | null>(null);
  const [loadingMore, setLoadingMore] = useState(false);
  const queryClient = useQueryClient();
  const refusalText = useRefusalText();

  const refresh = () => {
    setOlder(null);
    void queryClient.invalidateQueries({ queryKey: partyJournalKey(partyId) });
  };

  const frame = (children: React.ReactNode) => (
    <section className="flex flex-col gap-4" aria-labelledby="party-journal-title">
      {children}
    </section>
  );

  if (q.isPending)
    return frame(
      <div
        className="flex flex-col gap-3"
        role="status"
        aria-label={t('loading', { defaultValue: 'Loading the journal…' })}
      >
        <Skeleton className="h-7 w-40" />
        <Skeleton className="h-12 w-full" />
        <Skeleton className="h-12 w-full" />
      </div>,
    );
  if (q.isError)
    return frame(
      <div className="flex flex-col items-start gap-3">
        <p role="alert" className="text-sm text-app-text">
          {t('unavailable', { defaultValue: 'The journal is not available. You may have left this party.' })}
        </p>
        <Button type="button" onClick={() => void q.refetch()}>
          {t('retry', { defaultValue: 'Try again' })}
        </Button>
      </div>,
    );

  const list = q.data;
  const entries = [...list.entries, ...(older?.entries ?? [])].filter(
    (e, i, all) => all.findIndex((x) => x.id === e.id) === i,
  );
  const all = list.pinned ? [list.pinned, ...entries] : entries;
  const next = older ? older.next : list.next;

  const loadMore = async () => {
    if (!next) return;
    setLoadingMore(true);
    try {
      const page = await api(listJournalApi, { params: { id: partyId }, query: { after: next } });
      setOlder((cur) => ({ entries: [...(cur?.entries ?? []), ...page.entries], next: page.next }));
    } catch (error) {
      toast.error(refusalText(error));
    } finally {
      setLoadingMore(false);
    }
  };

  if (view.kind === 'edit')
    return frame(
      <ArrivalSuspense fallback={<Skeleton className="h-64 w-full" />}>
        <PartyJournalEditor
          partyId={partyId}
          entry={view.entry}
          onCancel={() => setView(view.entry ? { kind: 'read', id: view.entry.id } : { kind: 'list' })}
          onSaved={(entry) => {
            refresh();
            setView(view.entry ? { kind: 'read', id: entry.id } : { kind: 'list' });
          }}
        />
      </ArrivalSuspense>,
    );

  const open = view.kind === 'read' ? all.find((e) => e.id === view.id && !e.removed) : undefined;
  if (view.kind === 'read' && open)
    return frame(
      <Reader
        partyId={partyId}
        entry={open}
        canWrite={list.canWrite}
        onBack={() => setView({ kind: 'list' })}
        onEdit={() => setView({ kind: 'edit', entry: open })}
        onChanged={refresh}
        onDeleted={() => {
          refresh();
          setView({ kind: 'list' });
        }}
      />,
    );

  return frame(
    <div className={cn('flex flex-col gap-4', arrive)}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 id="party-journal-title" className="text-lg font-semibold text-app-text">
          {t('title', { defaultValue: 'Journal' })}
        </h2>
        {list.canWrite ? (
          <Button type="button" onClick={() => setView({ kind: 'edit', entry: null })}>
            <Plus aria-hidden /> {t('write', { defaultValue: 'Write an entry' })}
          </Button>
        ) : null}
      </div>
      {all.length === 0 ? (
        <EmptyState
          title={t('empty.title', { defaultValue: 'Nothing in the journal yet' })}
          description={
            list.canWrite
              ? t('empty.gm', {
                  defaultValue:
                    'Write what happened after each session. Your players read it here and are told when you add one.',
                })
              : t('empty.player', { defaultValue: 'The game master has not written an entry yet.' })
          }
        />
      ) : (
        <EntryList
          entries={all}
          canWrite={list.canWrite}
          partyId={partyId}
          onOpen={(id) => setView({ kind: 'read', id })}
          onDeleted={refresh}
        />
      )}
      {next ? (
        <div>
          <Button type="button" disabled={loadingMore} onClick={() => void loadMore()}>
            {t('older', { defaultValue: 'Show older entries' })}
          </Button>
        </div>
      ) : null}
    </div>,
  );
}

export function EntryList({
  entries,
  canWrite,
  partyId,
  onOpen,
  onDeleted,
}: {
  entries: JournalEntry[];
  canWrite: boolean;
  partyId: string;
  onOpen: (id: string) => void;
  onDeleted: () => void;
}) {
  const { t } = useTranslation('party-journal');
  const day = useDayLabel();
  const arriving = useArrivingKeys(entries.map((e) => e.id));
  const remove = useDeleteEntry(partyId, onDeleted);
  return (
    <ul>
      {entries.map((e) => (
        <li key={e.id} className={cn('flex items-center gap-2 border-b border-app-border', arriving(e.id) && 'arrive')}>
          {e.removed ? (
            <p className="min-w-0 flex-1 py-3 text-sm text-app-text-muted">
              {t('removed', { defaultValue: 'Removed by a moderator' })}
            </p>
          ) : (
            <ListRow onClick={() => onOpen(e.id)} className="min-w-0 flex-1 flex-wrap gap-x-3 gap-y-0">
              <span className="min-w-0 max-w-full truncate text-app-text" dir="auto">
                {e.pinned ? (
                  <Pin className="me-1 inline size-3.5" aria-label={t('pinned', { defaultValue: 'Pinned' })} />
                ) : null}
                {e.title}
              </span>
              {e.sessionOn ? (
                <span className="shrink-0 font-mono text-xs text-app-text-muted">{day(e.sessionOn)}</span>
              ) : null}
            </ListRow>
          )}
          {e.removed && canWrite ? (
            <Button
              type="button"
              variant="ghost"
              size="icon-sm"
              aria-label={t('deleteRemoved', { defaultValue: 'Delete the removed entry' })}
              onClick={() => void remove(e)}
            >
              <Trash2 aria-hidden />
            </Button>
          ) : null}
        </li>
      ))}
    </ul>
  );
}

/** Delete one entry after a confirmation; the caller refreshes the list. */
function useDeleteEntry(partyId: string, onDeleted: () => void) {
  const { t } = useTranslation('party-journal');
  const confirm = useConfirm();
  const refusalText = useRefusalText();
  return async (entry: JournalEntry) => {
    const ok = await confirm({
      title: t('delete.title', { defaultValue: 'Delete this entry?' }),
      description: t('delete.body', {
        defaultValue: 'The entry is removed for the whole party. This cannot be undone.',
      }),
      confirmLabel: t('delete.confirm', { defaultValue: 'Delete entry' }),
      danger: true,
    });
    if (!ok) return;
    try {
      await api(deleteJournalEntryApi, { params: { id: partyId, entryId: entry.id } });
      onDeleted();
    } catch (error) {
      toast.error(refusalText(error));
      onDeleted();
    }
  };
}

export function Reader({
  partyId,
  entry,
  canWrite,
  onBack,
  onEdit,
  onChanged,
  onDeleted,
}: {
  partyId: string;
  entry: JournalEntry;
  canWrite: boolean;
  onBack: () => void;
  onEdit: () => void;
  onChanged: () => void;
  onDeleted: () => void;
}) {
  const { t } = useTranslation('party-journal');
  const day = useDayLabel();
  const refusalText = useRefusalText();
  const remove = useDeleteEntry(partyId, onDeleted);
  const [reporting, setReporting] = useState(false);
  const [busy, setBusy] = useState(false);

  const togglePin = async () => {
    setBusy(true);
    try {
      await api(updateJournalEntryApi, {
        params: { id: partyId, entryId: entry.id },
        body: { pinned: !entry.pinned },
      });
    } catch (error) {
      toast.error(refusalText(error));
    } finally {
      setBusy(false);
      onChanged();
    }
  };

  return (
    <article className="flex flex-col gap-4">
      <div>
        <Button type="button" variant="ghost" onClick={onBack}>
          <ArrowLeft aria-hidden /> {t('back', { defaultValue: 'Journal' })}
        </Button>
      </div>
      <header className="flex flex-col gap-1 border-b border-app-border pb-3">
        <h2 id="party-journal-title" className="break-words text-xl font-semibold text-app-text" dir="auto">
          {entry.title}
        </h2>
        <p className="text-sm text-app-text-muted">
          {entry.sessionOn ? day(entry.sessionOn) : t('undated', { defaultValue: 'No session date' })}
          {entry.pinned ? ` · ${t('pinned', { defaultValue: 'Pinned' })}` : ''}
        </p>
      </header>
      <p className="max-w-2xl whitespace-pre-wrap break-words text-base text-app-text" dir="auto">
        {entry.body}
      </p>
      <div className="flex flex-wrap gap-2">
        {canWrite ? (
          <>
            <Button type="button" onClick={onEdit}>
              <Pencil aria-hidden /> {t('edit', { defaultValue: 'Edit' })}
            </Button>
            <Button type="button" disabled={busy} onClick={() => void togglePin()}>
              {entry.pinned ? <PinOff aria-hidden /> : <Pin aria-hidden />}{' '}
              {entry.pinned ? t('unpin', { defaultValue: 'Unpin' }) : t('pin', { defaultValue: 'Pin' })}
            </Button>
            <Button type="button" variant="danger" onClick={() => void remove(entry)}>
              <Trash2 aria-hidden /> {t('delete.action', { defaultValue: 'Delete' })}
            </Button>
          </>
        ) : (
          <Button type="button" variant="ghost" onClick={() => setReporting(true)}>
            <Flag aria-hidden /> {t('report', { defaultValue: 'Report' })}
          </Button>
        )}
      </div>
      {reporting ? (
        <ArrivalSuspense wrap={false}>
          <ReportDialog open onOpenChange={setReporting} entityType="party-journal-entry" entityId={entry.id} />
        </ArrivalSuspense>
      ) : null}
    </article>
  );
}
