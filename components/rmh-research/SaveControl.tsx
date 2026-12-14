/**
 * Keep: the reader's own shelf on a paper (FINAL.md sections 3, 8.9 and 8.10). The Keep button carries the notation's
 * ∈ ("put this object in your library") and says its state in words and `aria-pressed`, never by colour alone.
 *
 * Signed in, a kept paper is in the account's library (`library-actions.ts`), with status, tags, a note and the page
 * reached. Signed out, Keep still works: the paper is kept in this browser (`lib/rmh-research/browser-keeps.ts`), with
 * the same shelf, and "in this browser" is said beside the word. On sign-in `BrowserKeepsSync` (mounted once by the
 * layout) merges the browser's keeps into the library and clears them, and announces it.
 *
 * Status is a word and a stroke state: to read (dashed), reading (half drawn), done (whole). The reader's own words,
 * tags and notes, are in the pencil ink (rmh-research.css, KEEP).
 */
import { useCallback, useEffect, useId, useRef, useState, useSyncExternalStore, type KeyboardEvent, type ReactNode } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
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
import { CloseIcon, KeepIcon } from './icons';

const NS = 'c-rmh-research';

/**
 * Taking a paper out of the library takes its highlights and notes with it (the rows cascade). When it has any, the
 * press asks first, in words, with the count; "Take it out" then does it and "Leave it" puts the question away.
 */
function TakeOutQuestion({ n, busy, onYes, onNo }: { n: number; busy: boolean; onYes: () => void; onNo: () => void }) {
  const { t } = useTranslation(NS);
  return (
    <span className="rr-takeout" role="group" aria-label={t('rr-keep-takeout-q-label', { defaultValue: 'Take this paper out?' })}>
      <span className="rr-takeout-q" role="status">
        {t('rr-keep-takeout-q', {
          defaultValue_one: 'Take this paper and its highlight out of your library?',
          defaultValue: 'Take this paper and its {{count}} highlights out of your library?',
          count: n,
        })}
      </span>
      <button type="button" className="rr-btn rr-btn--sm" onClick={onYes} disabled={busy}>
        {t('rr-keep-take-out', { defaultValue: 'Take it out' })}
      </button>
      <button type="button" className="rr-btn rr-btn--sm rr-btn--quiet" onClick={onNo}>
        {t('rr-keep-leave-it', { defaultValue: 'Leave it' })}
      </button>
    </span>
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

/** The status as a stroke: dashed to read, half drawn while reading, whole once done. The word beside it carries it. */
export function StatusStroke({ status }: { status: ReadStatus }) {
  return <span className="rr-keep-stroke" data-status={status} aria-hidden="true" />;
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
 * Keep ∈: one press keeps the paper, a second takes it back out. Signed in, in the library; signed out, in this
 * browser, said in small words beside "Keep". `rec` saves a request when the page already has the paper; without it
 * the paper is read through the same cached query its page uses.
 */
export function KeepButton({ workId, rec, size = 'md', className }: { workId: string; rec?: CiteRecord; size?: 'md' | 'lg'; className?: string }) {
  const { t } = useTranslation(NS);
  const saved = useSavedPaper(workId);
  const local = useBrowserKeep(workId);
  const qc = useQueryClient();
  const [said, setSaid] = useState('');
  const [asking, setAsking] = useState(false);
  const account = useMutation({
    mutationFn: () => (saved.item ? removeSaved(workId).then(() => null) : saveWork(workId).then((r) => r.item)),
    onSuccess: (next) => {
      setAsking(false);
      saved.put(next);
      void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
      if (!next) void qc.invalidateQueries({ queryKey: highlightsKey(workId) });
      setSaid(next ? t('rr-keep-kept', { defaultValue: 'Kept.' }) : t('rr-keep-unkept', { defaultValue: 'Taken out of your library.' }));
    },
    onError: () => setSaid(t('rr-keep-failed', { defaultValue: 'That was not kept. Try again.' })),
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
    onSuccess: (r) =>
      setSaid(
        r === 'kept'
          ? t('rr-keep-kept-here', { defaultValue: 'Kept in this browser.' })
          : r === 'dropped'
            ? t('rr-keep-dropped-here', { defaultValue: 'Taken out of this browser.' })
            : r === 'full'
              ? t('rr-keep-full-here', { defaultValue: 'This browser holds 200 papers. Sign in to keep more.' })
              : t('rr-keep-blocked-here', { defaultValue: 'This browser does not allow keeping. Sign in to keep it.' }),
      ),
    onError: () => setSaid(t('rr-keep-failed', { defaultValue: 'That was not kept. Try again.' })),
  });
  const kept = saved.signedIn ? !!saved.item : !!local;
  const busy = saved.signedIn ? saved.loading || account.isPending : browser.isPending;
  const cls = ['rr-btn', 'rr-keep-btn', size === 'lg' ? 'rr-btn--lg' : '', className ?? ''].filter(Boolean).join(' ');
  return (
    <>
      <button
        type="button"
        className={cls}
        aria-pressed={kept}
        disabled={busy}
        onClick={() => {
          if (!saved.signedIn) browser.mutate();
          else if (saved.item && saved.item.highlights > 0) setAsking((a) => !a);
          else account.mutate();
        }}
      >
        <KeepIcon />
        {kept ? t('rr-keep-kept-word', { defaultValue: 'Kept' }) : t('rr-keep', { defaultValue: 'Keep' })}
        {saved.signedIn ? null : <small>{t('rr-keep-here-small', { defaultValue: 'in this browser' })}</small>}
      </button>
      {asking && saved.item ? (
        <TakeOutQuestion n={saved.item.highlights} busy={account.isPending} onYes={() => account.mutate()} onNo={() => setAsking(false)} />
      ) : null}
      <span className="rr-vh" aria-live="polite">
        {said}
      </span>
    </>
  );
}

/** The bench's name for Keep, kept so the pages phase B has not rebuilt yet (paper, rows) need no change. */
export function SaveButton({ workId, size = 'md' }: { workId: string; size?: 'md' | 'lg' }) {
  return <KeepButton workId={workId} size={size} />;
}

function TagEditor({ tags, onChange, busy }: { tags: string[]; onChange: (next: string[]) => void; busy: boolean }) {
  const { t } = useTranslation(NS);
  const id = useId();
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
    <div className="rr-field">
      <label htmlFor={id}>{t('rr-save-tags', { defaultValue: 'Tags' })}</label>
      {tags.length ? (
        <ul className="rr-save-tags">
          {tags.map((tag) => (
            <li key={tag} className="rr-save-tag rr-src">
              {tag}
              <button
                type="button"
                onClick={() => onChange(tags.filter((x) => x !== tag))}
                aria-label={t('rr-save-tag-remove', { defaultValue: 'Remove the tag {{tag}}', tag })}
                disabled={busy}
              >
                <CloseIcon />
              </button>
            </li>
          ))}
        </ul>
      ) : null}
      <input
        id={id}
        className="rr-input rr-keep-ink"
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={onKey}
        onBlur={add}
        placeholder={t('rr-save-tag-hint', { defaultValue: 'Add a tag, then Enter' })}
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
  const group = useId();
  const noteId = useId();
  const [note, setNote] = useState(value.note);
  useEffect(() => setNote(value.note), [value.note]);
  return (
    <div className="rr-save">
      <fieldset className="rr-cite-styles">
        <legend className="rr-field-label">{t('rr-save-status', { defaultValue: 'How far along' })}</legend>
        <div className="rr-tabs rr-keep-status">
          {STATUSES.map((s) => (
            <label key={s} className="rr-tab rr-tab--radio">
              <input type="radio" className="rr-vh" name={group} checked={value.status === s} onChange={() => onPatch({ status: s })} disabled={busy} />
              <StatusStroke status={s} />
              {names[s]}
            </label>
          ))}
        </div>
      </fieldset>
      <TagEditor tags={value.tags} busy={busy} onChange={(tags) => onPatch({ tags })} />
      <div className="rr-field">
        <label htmlFor={noteId}>{t('rr-save-note', { defaultValue: 'Note' })}</label>
        <textarea
          id={noteId}
          className="rr-textarea rr-save-note"
          value={note}
          maxLength={LIBRARY_LIMITS.note}
          onChange={(e) => setNote(e.target.value)}
          onBlur={() => {
            if (note !== value.note) onPatch({ note });
          }}
          placeholder={t('rr-save-note-hint', { defaultValue: 'What this paper is for, what to check, where it disagrees.' })}
        />
      </div>
      <div className="rr-save-row">{actions}</div>
      <p className="rr-status" aria-live="polite">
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
    onError: () => setSaid(t('rr-keep-takeout-failed', { defaultValue: 'It was not taken out. Try again.' })),
  });
  return (
    <ShelfFields
      value={item}
      busy={patch.isPending}
      onPatch={(p) => patch.mutate(p)}
      said={said}
      actions={
        <>
          {asking ? (
            <TakeOutQuestion n={item.highlights} busy={remove.isPending} onYes={() => remove.mutate()} onNo={() => setAsking(false)} />
          ) : (
            <button
              type="button"
              className="rr-btn rr-btn--sm rr-btn--quiet"
              onClick={() => (item.highlights > 0 ? setAsking(true) : remove.mutate())}
              disabled={remove.isPending}
            >
              {t('rr-keep-take-out', { defaultValue: 'Take it out' })}
            </button>
          )}
          {inLibrary ? null : (
            <Link to="/rmh-research/library" className="rr-btn rr-btn--sm rr-btn--quiet">
              {t('rr-save-open-library', { defaultValue: 'Open your library' })}
            </Link>
          )}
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
          <button type="button" className="rr-btn rr-btn--sm rr-btn--quiet" onClick={() => dropKeep(keep.id)}>
            {t('rr-keep-take-out', { defaultValue: 'Take it out' })}
          </button>
          {inLibrary ? null : (
            <Link to="/rmh-research/library" className="rr-btn rr-btn--sm rr-btn--quiet">
              {t('rr-keep-open-kept', { defaultValue: 'Open your keeps' })}
            </Link>
          )}
        </>
      }
    />
  );
}

/** "Sign in to keep them everywhere.": the one line a browser keep shows about the account. */
export function SignInToKeep() {
  const { t } = useTranslation(NS);
  const signIn = useSignInHref();
  return (
    <p className="rr-keep-signin">
      <a className="rr-link" href={signIn}>
        {t('rr-keep-signin-line', { defaultValue: 'Sign in to keep them everywhere.' })}
      </a>
    </p>
  );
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
      <section className="rr-save rr-keep">
        <H className="rr-keep-h">{t('rr-keep-title-here', { defaultValue: 'Kept in this browser' })}</H>
        {local ? (
          <BrowserShelfEditor keep={local} />
        ) : (
          <>
            <p className="rr-mute">
              {t('rr-keep-empty-here', { defaultValue: 'Keep it here with a note and tags. No account is needed.' })}
            </p>
            {withToggle ? (
              <div className="rr-save-row">
                <KeepButton workId={workId} {...(rec ? { rec } : {})} />
              </div>
            ) : null}
          </>
        )}
        <SignInToKeep />
      </section>
    );
  }
  const heading = <H className="rr-keep-h">{t('rr-save-title', { defaultValue: 'Your library' })}</H>;
  if (saved.loading) {
    return (
      <section className="rr-save rr-keep">
        {heading}
        <span className="rr-skel" style={{ width: '60%' }} />
      </section>
    );
  }
  return (
    <section className="rr-save rr-keep">
      {heading}
      {saved.item ? (
        <ShelfEditor item={saved.item} onChange={saved.put} />
      ) : (
        <>
          <p className="rr-mute">{t('rr-keep-empty-in', { defaultValue: 'Not in your library yet. Kept papers keep your tags, notes and place.' })}</p>
          {withToggle ? (
            <div className="rr-save-row">
              <KeepButton workId={workId} {...(rec ? { rec } : {})} />
            </div>
          ) : null}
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
      <p className="rr-vh" aria-live="polite">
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
