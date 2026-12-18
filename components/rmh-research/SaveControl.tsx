/**
 * Keep: the reader's own shelf on a paper (FINAL.md sections 3, 8.9 and 8.10). Keep is a check box: the word says its
 * state ("Keep", then "Kept"), the box is ticked, and a real checkbox sits under it, so it works by keyboard and says
 * its state to a screen reader.
 *
 * Signed in, a kept paper is in the account's library (`library-actions.ts`), with status, tags, a note and the page
 * reached. Signed out, Keep still works: the paper is kept in this browser (`lib/rmh-research/browser-keeps.ts`), with
 * the same shelf, and "in this browser" is said beside the word. On sign-in `BrowserKeepsSync` (mounted once by the
 * layout) merges the browser's keeps into the library and clears them, and announces it.
 *
 * These pieces are mounted by the paper, the reader and the library, whose stylesheets differ, so their layout is
 * written inline from the paper's tokens.
 */
import { useCallback, useEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import {
  dropKeep,
  keepInBrowser,
  mergeKeeps,
  readKeeps,
  serverKeeps,
  subscribeKeeps,
  updateKeep,
  type BrowserKeep,
  type KeepPatch,
} from '@/lib/rmh-research/browser-keeps';
import { toCiteRecord, type CiteRecord } from '@/lib/rmh-research/cite-record';
import { removeSaved, saveWork, updateSaved } from '@/lib/rmh-research/library-actions';
import { LIBRARY_LIMITS, type SavedWorkView } from '@/lib/rmh-research/library.contract';
import { LIBRARY_KEY, savedItemQueryOptions } from '@/lib/rmh-research/library.queries';
import { highlightsKey } from '@/lib/rmh-research/highlights.queries';
import { workQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { Act, Check, Choice, Confirm, Field } from './paper/controls';

const NS = 'c-rmh-research';

const GRID: CSSProperties = { display: 'grid', rowGap: 12, minInlineSize: 0 };
const ROW: CSSProperties = { display: 'flex', flexWrap: 'wrap', alignItems: 'center', columnGap: 28 };
const SMALL: CSSProperties = { font: 'var(--pp-t-data)', color: 'var(--pp-ink2)' };
const HEADING: CSSProperties = { font: 'var(--pp-t-h3)', color: 'var(--pp-ink)' };

/**
 * Taking a paper out of the library takes its highlights and notes with it (the rows cascade). When it has any, the
 * press asks first, in words, with the count; "Take it out" then does it and "Leave it" puts the question away.
 */
function TakeOutQuestion({ n, onYes, onNo }: { n: number; onYes: () => void; onNo: () => void }) {
  const { t } = useTranslation(NS);
  return (
    <Confirm
      title={t('rr-keep-takeout-q', {
        defaultValue_one: 'Take this paper and its highlight out of your library?',
        defaultValue: 'Take this paper and its {{count}} highlights out of your library?',
        count: n,
      })}
      confirm={t('rr-keep-take-out', { defaultValue: 'Take it out' })}
      cancel={t('rr-keep-leave-it', { defaultValue: 'Leave it' })}
      onConfirm={onYes}
      onCancel={onNo}
    />
  );
}

export type ReadStatus = SavedWorkView['status'];
const STATUSES: readonly ReadStatus[] = ['to_read', 'reading', 'done'];

export function useStatusNames(): Record<ReadStatus, string> {
  const { t } = useTranslation(NS);
  return {
    to_read: t('rr-lib-to-read', { defaultValue: 'To read' }),
    reading: t('rr-lib-reading', { defaultValue: 'Reading' }),
    done: t('rr-keep-done', { defaultValue: 'Done' }),
  };
}

/** Kept so the library page's import stands: the word beside it carries the status, so nothing is drawn. */
export function StatusStroke(_props: { status: ReadStatus }) {
  return null;
}

/**
 * Whether a paper is in the signed-in reader's library, and its shelf state. `workId` is the paper's own address
 * (`work.id`, `W…` or `pmid:…`), not whatever the address bar held: undefined until the paper is known.
 */
export function useSavedPaper(workId: string | undefined) {
  const { data: session } = useSession();
  const signedIn = !!session;
  const qc = useQueryClient();
  const opts = savedItemQueryOptions(workId ?? '', signedIn && !!workId);
  const q = useQuery(opts);
  const item = signedIn && workId ? (q.data?.item ?? null) : null;
  const put = useCallback((next: SavedWorkView | null) => qc.setQueryData(opts.queryKey, { item: next }), [qc, opts.queryKey]);
  const rememberPage = useCallback(
    (page: number) => {
      if (workId && !signedIn && readKeeps().some((k) => k.id === workId)) {
        updateKeep(workId, { page });
        return;
      }
      if (!item || item.lastPage === page) return;
      void updateSaved({ id: item.workId, lastPage: page }).then(
        (r) => put(r.item),
        // The place is remembered on this device too; a missed sync costs nothing.
        () => undefined,
      );
    },
    [item, put, signedIn, workId],
  );
  return { signedIn, item, loading: signedIn && !!workId && q.isPending, put, rememberPage };
}

/** The papers kept in this browser, shared by every view on the page and every tab (`storage` events). */
export function useBrowserKeeps(): readonly BrowserKeep[] {
  return useSyncExternalStore(subscribeKeeps, readKeeps, serverKeeps);
}

export function useBrowserKeep(workId: string | undefined): BrowserKeep | undefined {
  const keeps = useBrowserKeeps();
  return workId ? keeps.find((k) => k.id === workId) : undefined;
}

/** Where Sign in goes from here: the login page, coming back to this page with its search (a paper, a topic, a page). */
export function useSignInHref() {
  const here = useRouterState({ select: (s) => s.location.pathname + s.location.searchStr });
  return `/login?callbackURL=${encodeURIComponent(here)}`;
}

/**
 * Keep: one press keeps the paper, a second takes it back out. Signed in, in the library; signed out, in this
 * browser, said in small words beside "Keep". `rec` saves a request when the page already has the paper; without it
 * the paper is read through the same cached query its page uses. `size` is kept for callers that pass it; Keep is one
 * size on paper.
 */
export function KeepButton({ workId, rec, className }: { workId: string; rec?: CiteRecord; size?: 'md' | 'lg'; className?: string }) {
  const { t } = useTranslation(NS);
  const saved = useSavedPaper(workId);
  const local = useBrowserKeep(workId);
  const qc = useQueryClient();
  const [said, setSaid] = useState('');
  const [trouble, setTrouble] = useState('');
  const [asking, setAsking] = useState(false);
  const failed = () => {
    const words = t('rr-keep-failed', { defaultValue: 'That was not kept. Try again.' });
    setSaid(words);
    setTrouble(words);
  };
  const account = useMutation({
    mutationFn: () => (saved.item ? removeSaved(workId).then(() => null) : saveWork(workId).then((r) => r.item)),
    onSuccess: (next) => {
      setAsking(false);
      setTrouble('');
      saved.put(next);
      void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
      if (!next) void qc.invalidateQueries({ queryKey: highlightsKey(workId) });
      setSaid(next ? t('rr-keep-kept', { defaultValue: 'Kept.' }) : t('rr-keep-unkept', { defaultValue: 'Taken out of your library.' }));
    },
    onError: failed,
  });
  const browser = useMutation({
    mutationFn: async () => {
      if (local) {
        dropKeep(workId);
        return 'dropped' as const;
      }
      const record = rec ?? toCiteRecord((await qc.fetchQuery(workQueryOptions(workId))).work);
      const out = keepInBrowser(record);
      return out.ok ? ('kept' as const) : out.reason;
    },
    onSuccess: (r) => {
      const words =
        r === 'kept'
          ? t('rr-keep-kept-here', { defaultValue: 'Kept in this browser.' })
          : r === 'dropped'
            ? t('rr-keep-dropped-here', { defaultValue: 'Taken out of this browser.' })
            : r === 'full'
              ? t('rr-keep-full-here', { defaultValue: 'This browser holds 200 papers. Sign in to keep more.' })
              : t('rr-keep-blocked-here', { defaultValue: 'This browser does not allow keeping. Sign in to keep it.' });
      setSaid(words);
      setTrouble(r === 'kept' || r === 'dropped' ? '' : words);
    },
    onError: failed,
  });
  const kept = saved.signedIn ? !!saved.item : !!local;
  const busy = saved.signedIn ? saved.loading || account.isPending : browser.isPending;
  return (
    <span style={{ display: 'inline-flex', flexWrap: 'wrap', alignItems: 'center', columnGap: 12 }} className={className}>
      <Check
        label={kept ? t('rr-keep-kept-word', { defaultValue: 'Kept' }) : t('rr-keep', { defaultValue: 'Keep' })}
        checked={kept}
        aria-busy={busy || undefined}
        onChange={() => {
          // Not disabled while it works: a disabled box would drop the keyboard's place.
          if (busy) return;
          setTrouble('');
          if (!saved.signedIn) browser.mutate();
          else if (saved.item && saved.item.highlights > 0) setAsking(true);
          else account.mutate();
        }}
      />
      {saved.signedIn ? null : <small style={SMALL}>{t('rr-keep-here-small', { defaultValue: 'in this browser' })}</small>}
      {trouble ? (
        <span role="alert" style={{ font: 'var(--pp-t-small)', color: 'var(--pp-stamp)' }}>
          {trouble}
        </span>
      ) : null}
      {asking && saved.item ? <TakeOutQuestion n={saved.item.highlights} onYes={() => account.mutate()} onNo={() => setAsking(false)} /> : null}
      <span className="pp-vh" role="status" aria-live="polite">
        {said}
      </span>
    </span>
  );
}

/** The bench's name for Keep, kept so the pages that have not been rebuilt yet need no change. */
export function SaveButton({ workId, size = 'md' }: { workId: string; size?: 'md' | 'lg' }) {
  return <KeepButton workId={workId} size={size} />;
}

function TagEditor({ tags, onChange, busy }: { tags: string[]; onChange: (next: string[]) => void; busy: boolean }) {
  const { t } = useTranslation(NS);
  const [draft, setDraft] = useState('');
  const add = () => {
    const tag = draft.trim().slice(0, LIBRARY_LIMITS.tagLength);
    setDraft('');
    if (!tag || tags.some((x) => x.toLowerCase() === tag.toLowerCase()) || tags.length >= LIBRARY_LIMITS.tags) return;
    onChange([...tags, tag]);
  };
  const onKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Enter' || e.key === ',') {
      e.preventDefault();
      add();
    } else if (e.key === 'Backspace' && !draft && tags.length) {
      onChange(tags.slice(0, -1));
    }
  };
  return (
    <div style={GRID}>
      {tags.length ? (
        <div role="group" aria-label={t('rr-save-tags', { defaultValue: 'Tags' })} style={{ ...ROW, columnGap: 20 }}>
          {tags.map((tag) => (
            <Check key={tag} label={<bdi dir="auto">{tag}</bdi>} checked disabled={busy} onChange={() => onChange(tags.filter((x) => x !== tag))} />
          ))}
        </div>
      ) : null}
      <Field
        label={t('pp-save-add-tag', { defaultValue: 'Add a tag' })}
        hint={t('rr-save-tag-hint', { defaultValue: 'Add a tag, then Enter' })}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={onKey}
        onBlur={add}
        maxLength={LIBRARY_LIMITS.tagLength}
        disabled={busy || tags.length >= LIBRARY_LIMITS.tags}
        autoComplete="off"
      />
    </div>
  );
}

interface ShelfValue {
  status: ReadStatus;
  tags: string[];
  note: string;
}

/** Status, tags and note: the fields one kept paper carries, wherever it is kept. */
function ShelfFields({
  value,
  busy,
  onPatch,
  actions,
  said,
}: {
  value: ShelfValue;
  busy: boolean;
  onPatch: (patch: Partial<ShelfValue>) => void;
  actions: ReactNode;
  said: string;
}) {
  const { t } = useTranslation(NS);
  const names = useStatusNames();
  const [note, setNote] = useState(value.note);
  useEffect(() => setNote(value.note), [value.note]);
  return (
    <div style={{ ...GRID, rowGap: 16 }}>
      <Choice
        label={t('rr-save-status', { defaultValue: 'How far along' })}
        value={value.status}
        options={STATUSES.map((s) => ({ value: s, label: names[s], disabled: busy }))}
        onChange={(status) => onPatch({ status })}
      />
      <TagEditor tags={value.tags} busy={busy} onChange={(tags) => onPatch({ tags })} />
      <Field
        multiline
        label={t('rr-save-note', { defaultValue: 'Note' })}
        value={note}
        maxLength={LIBRARY_LIMITS.note}
        onChange={(e) => setNote(e.target.value)}
        onBlur={() => {
          if (note !== value.note) onPatch({ note });
        }}
        placeholder={t('rr-save-note-hint', { defaultValue: 'What this paper is for, what to check, where it disagrees.' })}
      />
      <div style={ROW}>{actions}</div>
      <p style={{ font: 'var(--pp-t-small)', color: 'var(--pp-ink2)' }} role="status" aria-live="polite">
        {said}
      </p>
    </div>
  );
}

/** The shelf editor for a paper in the account's library: how far along, tags, a note, and taking it out. */
export function ShelfEditor({
  item,
  onChange,
  inLibrary = false,
}: {
  item: SavedWorkView;
  onChange: (next: SavedWorkView | null) => void;
  /** On the library page itself, which needs no link to the library. */
  inLibrary?: boolean;
}) {
  const { t } = useTranslation(NS);
  const qc = useQueryClient();
  const [said, setSaid] = useState('');
  const patch = useMutation({
    mutationFn: (body: Partial<Pick<SavedWorkView, 'tags' | 'note' | 'status'>>) => updateSaved({ id: item.workId, ...body }),
    onSuccess: (r) => {
      onChange(r.item);
      setSaid(t('rr-save-kept', { defaultValue: 'Saved.' }));
      void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
    },
    onError: () => setSaid(t('rr-save-failed', { defaultValue: 'That did not save. Try again.' })),
  });
  const [asking, setAsking] = useState(false);
  const remove = useMutation({
    mutationFn: () => removeSaved(item.workId),
    onSuccess: () => {
      setAsking(false);
      onChange(null);
      void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
      void qc.invalidateQueries({ queryKey: highlightsKey(item.workId) });
    },
    onError: () => {
      setAsking(false);
      setSaid(t('rr-keep-takeout-failed', { defaultValue: 'It was not taken out. Try again.' }));
    },
  });
  return (
    <ShelfFields
      value={item}
      busy={patch.isPending}
      onPatch={(p) => patch.mutate(p)}
      said={said}
      actions={
        <>
          <Act tone="stamp" disabled={remove.isPending} onClick={() => (item.highlights > 0 ? setAsking(true) : remove.mutate())}>
            {t('rr-keep-take-out', { defaultValue: 'Take it out' })}
          </Act>
          {asking ? <TakeOutQuestion n={item.highlights} onYes={() => remove.mutate()} onNo={() => setAsking(false)} /> : null}
          {inLibrary ? null : <Act to="/rmh-research/library">{t('rr-save-open-library', { defaultValue: 'Open your library' })}</Act>}
        </>
      }
    />
  );
}

/** The same editor for a paper kept in this browser. Every change is written at once; nothing is sent anywhere. */
export function BrowserShelfEditor({ keep, inLibrary = false }: { keep: BrowserKeep; inLibrary?: boolean }) {
  const { t } = useTranslation(NS);
  const [said, setSaid] = useState('');
  const onPatch = (p: KeepPatch) => {
    setSaid(updateKeep(keep.id, p) ? t('rr-keep-kept-here', { defaultValue: 'Kept in this browser.' }) : '');
  };
  return (
    <ShelfFields
      value={keep}
      busy={false}
      onPatch={onPatch}
      said={said}
      actions={
        <>
          <Act tone="stamp" onClick={() => dropKeep(keep.id)}>
            {t('rr-keep-take-out', { defaultValue: 'Take it out' })}
          </Act>
          {inLibrary ? null : <Act to="/rmh-research/library">{t('rr-keep-open-kept', { defaultValue: 'Open your keeps' })}</Act>}
        </>
      }
    />
  );
}

/** "Sign in to keep them everywhere.": the one line a browser keep shows about the account. */
export function SignInToKeep() {
  const { t } = useTranslation(NS);
  const signIn = useSignInHref();
  return <Act href={signIn}>{t('rr-keep-signin-line', { defaultValue: 'Sign in to keep them everywhere.' })}</Act>;
}

/**
 * The Keep block on a paper. Signed in: the library's shelf editor, or Keep. Signed out: the same shelf, kept in this
 * browser, and the sign-in line. `rec` is the paper's citation snapshot when the page has it.
 */
export function SaveControl({
  workId,
  rec,
  headingLevel = 2,
  withToggle = true,
}: {
  workId: string;
  rec?: CiteRecord;
  headingLevel?: 2 | 3;
  withToggle?: boolean;
}) {
  const { t } = useTranslation(NS);
  const saved = useSavedPaper(workId);
  const local = useBrowserKeep(workId);
  const H = headingLevel === 2 ? 'h2' : 'h3';
  if (!saved.signedIn) {
    return (
      <section style={GRID}>
        <H style={HEADING}>{t('rr-keep-title-here', { defaultValue: 'Kept in this browser' })}</H>
        {local ? (
          <BrowserShelfEditor keep={local} />
        ) : (
          <>
            <p style={{ font: 'var(--pp-t-body)', color: 'var(--pp-ink2)' }}>
              {t('rr-keep-empty-here', { defaultValue: 'Keep it here with a note and tags. No account is needed.' })}
            </p>
            {withToggle ? <KeepButton workId={workId} {...(rec ? { rec } : {})} /> : null}
          </>
        )}
        <div>
          <SignInToKeep />
        </div>
      </section>
    );
  }
  const heading = <H style={HEADING}>{t('rr-save-title', { defaultValue: 'Your library' })}</H>;
  if (saved.loading) {
    return (
      <section style={GRID} aria-busy="true">
        {heading}
        <span style={SMALL}>{t('pp-loading', { defaultValue: 'Loading' })}</span>
      </section>
    );
  }
  return (
    <section style={GRID}>
      {heading}
      {saved.item ? (
        <ShelfEditor item={saved.item} onChange={saved.put} />
      ) : (
        <>
          <p style={{ font: 'var(--pp-t-body)', color: 'var(--pp-ink2)' }}>
            {t('rr-keep-empty-in', { defaultValue: 'Not in your library yet. Kept papers keep your tags, notes and place.' })}
          </p>
          {withToggle ? <KeepButton workId={workId} {...(rec ? { rec } : {})} /> : null}
        </>
      )}
    </section>
  );
}

/**
 * Mounted once by the layout. When a reader signs in with papers kept in this browser, they are saved into the
 * library (one upsert per paper, so nothing is doubled), their shelf is carried over, and each is cleared from this
 * browser once it has landed. A paper that did not land stays here and is tried again on the next visit.
 */
export function BrowserKeepsSync() {
  const { data: session } = useSession();
  const keeps = useBrowserKeeps();
  const [said, setSaid] = useState('');
  // Only a live session: the cached user the shell shows while the session loads is a hint, not a sign-in.
  const live = session?.session ? session.user.id : null;
  return (
    <>
      {live && keeps.length ? <KeepsMerger userId={live} onSaid={setSaid} /> : null}
      <p className="pp-vh" role="status" aria-live="polite">
        {said}
      </p>
    </>
  );
}

/** The merge itself, once per signed-in member per page load; drawn only while there is something to merge. */
function KeepsMerger({ userId, onSaid }: { userId: string; onSaid: (s: string) => void }) {
  const { t } = useTranslation(NS);
  const qc = useQueryClient();
  const ranFor = useRef<string | null>(null);
  useEffect(() => {
    if (ranFor.current === userId) return;
    ranFor.current = userId;
    void mergeKeeps({ save: saveWork, update: updateSaved }).then((r) => {
      if (r.merged.length) void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
      if (r.failed.length) {
        onSaid(t('rr-keep-merge-some', { defaultValue: 'Some papers stayed in this browser. They are tried again on your next visit.' }));
      } else if (r.merged.length) {
        onSaid(t('rr-keep-merged', { defaultValue: 'Kept. The papers from this browser are in your library now.' }));
      }
    });
  }, [userId, qc, t, onSaid]);
  return null;
}
