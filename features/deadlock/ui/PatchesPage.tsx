/**
 * `/deadlock/patches`: the game's latest patch notes from Valve's Steam announcements, as plain text in heads, lists and
 * paragraphs. A filter keeps only the lines that name a hero, item or ability, with the heading each sits under.
 */
import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import type { NewsBlock } from '@/lib/steam/news';
import type { PatchNote } from '@features/deadlock/engine/meta';
import { patchesQuery } from './queries';
import { useDlFormat } from './format';
import { ErrorPanel, Loading } from './parts';
import { useMetaSearch, useSetSearch } from './meta-parts';

export function PatchesPage() {
  const { t } = useTranslation('deadlock');
  const search = useMetaSearch();
  const set = useSetSearch();
  const q = useQuery(patchesQuery());
  const term = (search.q ?? '').trim();
  const [draft, setDraft] = useState(term);
  useEffect(() => setDraft(term), [term]);
  useEffect(() => {
    const next = draft.trim().slice(0, 60);
    if (next === term) return;
    const timer = setTimeout(() => set({ q: next || undefined }), 300);
    return () => clearTimeout(timer);
  }, [draft, term, set]);

  const notes = useMemo(() => (q.data ? filterNotes(q.data.notes, term) : []), [q.data, term]);

  return (
    <>
      <h1 className="dl-title">{t('patches-page-title', { defaultValue: 'Patch notes' })}</h1>
      <p className="dl-lede">
        {t('patches-page-lede', {
          defaultValue:
            'Valve’s latest changes to the game, from its announcements on Steam. Filter to follow one hero or item.',
        })}
      </p>
      <div className="dl-form-row dl-meta-filters">
        <div className="dl-field">
          <label className="dl-label" htmlFor="dl-patches-q">
            {t('patches-filter', { defaultValue: 'Only lines that mention' })}
          </label>
          <input
            id="dl-patches-q"
            name="q"
            className="dl-input"
            type="search"
            value={draft}
            maxLength={60}
            autoComplete="off"
            placeholder={t('patches-filter-hint', { defaultValue: 'A hero, item or ability' })}
            onChange={(e) => setDraft(e.target.value)}
          />
        </div>
      </div>
      {q.isPending && <Loading rows={2} />}
      {q.isError && <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />}
      {q.data &&
        (notes.length === 0 ? (
          <div className="dl-panel dl-empty">
            <h2>{t('patches-none', { defaultValue: 'No recent patch mentions that' })}</h2>
          </div>
        ) : (
          <>
            {term && (
              <p className="dl-scope" role="status">
                {t('patches-found', {
                  defaultValue: '{{lines}} lines in {{patches}} patches mention “{{term}}”.',
                  lines: notes.reduce(
                    (n, p) => n + p.blocks.filter((b) => b.kind === 'item' || b.kind === 'text').length,
                    0,
                  ),
                  patches: notes.length,
                  term,
                })}
              </p>
            )}
            <ol className="dl-patches">
              {notes.map((n, i) => (
                <Patch key={n.id} note={n} open={i < 2 || term.length > 0} />
              ))}
            </ol>
          </>
        ))}
    </>
  );
}

function Patch({ note, open }: { note: PatchNote; open: boolean }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const [shown, setShown] = useState(open);
  useEffect(() => setShown(open), [open]);
  const headId = `dl-patch-${note.id}`;
  return (
    <li className="dl-panel dl-patch">
      <header className="dl-patch__head">
        <h2 className="dl-patch__title" id={headId}>
          {note.title}
        </h2>
        <span className="dl-muted">{f.date(note.date)}</span>
        <a className="dl-patch__link" href={note.url} rel="noopener noreferrer" target="_blank">
          {t('patches-on-steam', { defaultValue: 'On Steam' })}
        </a>
      </header>
      {shown ? (
        <Blocks blocks={note.blocks} />
      ) : (
        <button
          type="button"
          className="dl-btn dl-btn--quiet dl-btn--sm"
          aria-expanded={false}
          onClick={() => setShown(true)}
        >
          {t('patches-show', {
            defaultValue: 'Show {{n}} changes',
            n: note.blocks.filter((b) => b.kind === 'item').length,
          })}
        </button>
      )}
    </li>
  );
}

/** Blocks as headings, lists and paragraphs: list lines that follow one another share one list. */
function Blocks({ blocks }: { blocks: NewsBlock[] }) {
  const out: ReactNode[] = [];
  let list: string[] = [];
  const flush = () => {
    if (!list.length) return;
    out.push(
      <ul key={`ul-${out.length}`} className="dl-patch__list">
        {list.map((l, i) => (
          <li key={i}>{l}</li>
        ))}
      </ul>,
    );
    list = [];
  };
  for (const b of blocks) {
    if (b.kind === 'item') {
      list.push(b.text);
      continue;
    }
    flush();
    if (b.kind === 'head')
      out.push(
        <h3 key={out.length} className="dl-patch__h">
          {b.text}
        </h3>,
      );
    else if (b.kind === 'sub')
      out.push(
        <h4 key={out.length} className="dl-label dl-patch__sub">
          {b.text}
        </h4>,
      );
    else out.push(<p key={out.length}>{b.text}</p>);
  }
  flush();
  return <div className="dl-patch__body">{out}</div>;
}

/** Each note cut to the lines that mention `term`, with the headings they sit under; notes with none are dropped. */
function filterNotes(notes: PatchNote[], term: string): PatchNote[] {
  if (!term) return notes;
  const needle = term.toLowerCase();
  const out: PatchNote[] = [];
  for (const n of notes) {
    const kept: NewsBlock[] = [];
    let head: NewsBlock | null = null;
    let sub: NewsBlock | null = null;
    for (const b of n.blocks) {
      if (b.kind === 'head') {
        head = b;
        sub = null;
      } else if (b.kind === 'sub') sub = b;
      else if (b.text.toLowerCase().includes(needle)) {
        if (head) kept.push(head);
        if (sub) kept.push(sub);
        head = null;
        sub = null;
        kept.push(b);
      }
    }
    if (kept.some((b) => b.kind === 'item' || b.kind === 'text')) out.push({ ...n, blocks: kept });
  }
  return out;
}
