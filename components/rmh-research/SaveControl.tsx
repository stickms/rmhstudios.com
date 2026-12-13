/**
 * The reader's own shelf, on a paper: save it, mark how far along it is, tag it, keep a note, and the reader resumes
 * at the page they reached. Saving needs an account (the library is stored for the person); signed out, the control
 * says so and offers the sign-in, and every other part of the page works the same.
 */
import { useCallback, useEffect, useId, useState, type KeyboardEvent } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { removeSaved, saveWork, updateSaved } from '@/lib/rmh-research/library-actions';
import type { SavedWorkView } from '@/lib/rmh-research/library.contract';
import { LIBRARY_KEY, savedItemQueryOptions } from '@/lib/rmh-research/library.queries';
import { BookmarkIcon, CloseIcon, LockIcon, TrashIcon } from './icons';

export type ReadStatus = SavedWorkView['status'];

export function useStatusNames(): Record<ReadStatus, string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    to_read: t('rr-lib-to-read', { defaultValue: 'To read' }),
    reading: t('rr-lib-reading', { defaultValue: 'Reading' }),
    done: t('rr-lib-done', { defaultValue: 'Read' }),
  };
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
      if (!item || item.lastPage === page) return;
      void updateSaved({ id: item.workId, lastPage: page }).then(
        (r) => put(r.item),
        // The place is remembered on this device too; a missed sync costs nothing.
        () => undefined,
      );
    },
    [item, put],
  );
  return { signedIn, item, loading: signedIn && !!workId && q.isPending, put, rememberPage };
}

function useSignInHref() {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  return `/login?callbackURL=${encodeURIComponent(pathname)}`;
}

/** The one-tap save: a toggle. Signed out, a link to sign in. */
export function SaveButton({ workId, size = 'md' }: { workId: string; size?: 'md' | 'lg' }) {
  const { t } = useTranslation('c-rmh-research');
  const saved = useSavedPaper(workId);
  const signIn = useSignInHref();
  const qc = useQueryClient();
  const toggle = useMutation({
    mutationFn: () => (saved.item ? removeSaved(workId).then(() => null) : saveWork(workId).then((r) => r.item)),
    onSuccess: (next) => {
      saved.put(next);
      void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
    },
  });
  const cls = `rr-btn rr-save-btn${size === 'lg' ? ' rr-btn--lg' : ''}`;
  if (!saved.signedIn) {
    return (
      <a className={cls} href={signIn}>
        <BookmarkIcon />
        {t('rr-save-sign-in', { defaultValue: 'Sign in to save' })}
      </a>
    );
  }
  return (
    <button type="button" className={cls} aria-pressed={!!saved.item} disabled={saved.loading || toggle.isPending} onClick={() => toggle.mutate()}>
      <BookmarkIcon />
      {saved.item ? t('rr-saved', { defaultValue: 'Saved' }) : t('rr-save', { defaultValue: 'Save' })}
    </button>
  );
}

function TagEditor({ tags, onChange, busy }: { tags: string[]; onChange: (next: string[]) => void; busy: boolean }) {
  const { t } = useTranslation('c-rmh-research');
  const id = useId();
  const [draft, setDraft] = useState('');
  const add = () => {
    const tag = draft.trim().slice(0, 40);
    setDraft('');
    if (!tag || tags.some((x) => x.toLowerCase() === tag.toLowerCase()) || tags.length >= 20) return;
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
        className="rr-input"
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={onKey}
        onBlur={add}
        placeholder={t('rr-save-tag-hint', { defaultValue: 'Add a tag, then Enter' })}
        maxLength={40}
        disabled={busy || tags.length >= 20}
        autoComplete="off"
      />
    </div>
  );
}

/** The shelf editor for a saved paper: how far along, tags, a note, and removing it. */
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
  const { t } = useTranslation('c-rmh-research');
  const names = useStatusNames();
  const group = useId();
  const noteId = useId();
  const qc = useQueryClient();
  const [note, setNote] = useState(item.note);
  const [said, setSaid] = useState('');
  useEffect(() => setNote(item.note), [item.note]);
  const patch = useMutation({
    mutationFn: (body: Partial<Pick<SavedWorkView, 'tags' | 'note' | 'status'>>) => updateSaved({ id: item.workId, ...body }),
    onSuccess: (r) => {
      onChange(r.item);
      setSaid(t('rr-save-kept', { defaultValue: 'Saved.' }));
      void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
    },
    onError: () => setSaid(t('rr-save-failed', { defaultValue: 'That did not save. Try again.' })),
  });
  const remove = useMutation({
    mutationFn: () => removeSaved(item.workId),
    onSuccess: () => {
      onChange(null);
      void qc.invalidateQueries({ queryKey: LIBRARY_KEY });
    },
  });
  const statuses: ReadStatus[] = ['to_read', 'reading', 'done'];
  return (
    <div className="rr-save">
      <fieldset className="rr-cite-styles">
        <legend className="rr-field-label">{t('rr-save-status', { defaultValue: 'How far along' })}</legend>
        <div className="rr-tabs">
          {statuses.map((s) => (
            <label key={s} className="rr-tab rr-tab--radio">
              <input
                type="radio"
                className="rr-vh"
                name={group}
                checked={item.status === s}
                onChange={() => patch.mutate({ status: s })}
                disabled={patch.isPending}
              />
              {names[s]}
            </label>
          ))}
        </div>
      </fieldset>
      <TagEditor tags={item.tags} busy={patch.isPending} onChange={(tags) => patch.mutate({ tags })} />
      <div className="rr-field">
        <label htmlFor={noteId}>{t('rr-save-note', { defaultValue: 'Note' })}</label>
        <textarea
          id={noteId}
          className="rr-textarea rr-save-note"
          value={note}
          maxLength={4000}
          onChange={(e) => setNote(e.target.value)}
          onBlur={() => {
            if (note !== item.note) patch.mutate({ note });
          }}
          placeholder={t('rr-save-note-hint', { defaultValue: 'What this paper is for, what to check, where it disagrees.' })}
        />
      </div>
      <div className="rr-save-row">
        <button type="button" className="rr-btn rr-btn--sm rr-btn--quiet rr-btn--danger" onClick={() => remove.mutate()} disabled={remove.isPending}>
          <TrashIcon />
          {t('rr-save-remove', { defaultValue: 'Remove from your library' })}
        </button>
        {inLibrary ? null : (
          <Link to="/rmh-research/library" className="rr-btn rr-btn--sm rr-btn--quiet">
            {t('rr-save-open-library', { defaultValue: 'Open your library' })}
          </Link>
        )}
      </div>
      <p className="rr-status" aria-live="polite">
        {said}
      </p>
    </div>
  );
}

/** The shelf block on a paper: signed out, an invitation; signed in, the save toggle and then the editor. */
export function SaveControl({ workId, headingLevel = 2, withToggle = true }: { workId: string; headingLevel?: 2 | 3; withToggle?: boolean }) {
  const { t } = useTranslation('c-rmh-research');
  const saved = useSavedPaper(workId);
  const signIn = useSignInHref();
  const H = headingLevel === 2 ? 'h2' : 'h3';
  const heading = (
    <H className="rr-label">
      {t('rr-save-title', { defaultValue: 'Your library' })}
    </H>
  );
  if (!saved.signedIn) {
    return (
      <section className="rr-save">
        {heading}
        <div className="rr-lock">
          <p>
            <LockIcon className="rr-lock-glyph" />{' '}
            {t('rr-save-locked', {
              defaultValue: 'Sign in to keep papers in a library of your own, with tags, notes and the page you reached, and export it for a reference manager.',
            })}
          </p>
          <a className="rr-btn rr-btn--sm rr-btn--ink" href={signIn}>
            {t('rr-sign-in', { defaultValue: 'Sign in' })}
          </a>
        </div>
      </section>
    );
  }
  if (saved.loading) {
    return (
      <section className="rr-save">
        {heading}
        <span className="rr-skel" style={{ width: '60%' }} />
      </section>
    );
  }
  return (
    <section className="rr-save">
      {heading}
      {saved.item ? (
        <ShelfEditor item={saved.item} onChange={saved.put} />
      ) : (
        <>
          <p className="rr-mute">
            {t('rr-save-empty', { defaultValue: 'Not in your library yet. Saved papers keep your tags, notes and place, and export to BibTeX or RIS.' })}
          </p>
          {withToggle ? (
            <div className="rr-save-row">
              <SaveButton workId={workId} />
            </div>
          ) : null}
        </>
      )}
    </section>
  );
}
