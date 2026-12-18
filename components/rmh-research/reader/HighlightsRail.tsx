/**
 * What the reader marked in this paper: highlights with their notes and tags (FINAL.md section 8.8; PR3 F2).
 * From 861px each page's marks stand beside that page (`PageNotes`); on a phone they are one list under "Notes"
 * (`AllNotes`). A highlight is drawn in the page with an underline as well as the highlighter, so it is never told by
 * tint alone. A kept key passage says the passages method chose it. A highlight that cannot be found in this copy's
 * text is listed with its words and never dropped.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { HIGHLIGHT_LIMITS, HIGHLIGHT_TAGS, highlightExportUrl, type HighlightTag, type HighlightView } from '@/lib/rmh-research/highlights.contract';
import { pageText, reanchor } from '@/lib/rmh-research/passages/anchor';
import { orFallback } from '@/lib/errors/settle';
import type { PageItem } from '@/lib/rmh-research/passages';
import { Act, ActLine, Confirm, Field, Pick } from '../paper/controls';
import { formatFigure } from '../paper/figures';
import { useSignInHref } from '../SaveControl';
import type { HighlightsState, PendingHighlight } from './useHighlights';
import type { ReaderApi } from './usePassages';

const NS = 'c-rmh-research';

function useTagWord() {
  const { t } = useTranslation(NS);
  return (tag: HighlightTag): string => {
    switch (tag) {
      case 'finding':
        return t('rr-hl-tag-finding', { defaultValue: 'finding' });
      case 'limitation':
        return t('rr-hl-tag-limitation', { defaultValue: 'limitation' });
      case 'method':
        return t('rr-hl-tag-method', { defaultValue: 'method' });
      case 'question':
        return t('rr-hl-tag-question', { defaultValue: 'question' });
      case 'none':
        return t('rr-hl-tag-none', { defaultValue: 'no tag' });
    }
  };
}

/** The highlights whose words cannot be found on their page, or the page either side, in this copy. */
export function useOrphans(api: ReaderApi | null, items: readonly HighlightView[]): ReadonlySet<string> {
  const [orphans, setOrphans] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    if (!api) return;
    let live = true;
    void (async () => {
      const texts = new Map<number, string>();
      const textOf = async (n: number) => {
        if (n < 1 || n > api.pages) return null;
        if (!texts.has(n)) {
          const items = await orFallback(api.readItems(n), [] as PageItem[], { source: 'rmh-research:highlight-page' });
          texts.set(n, pageText(items));
        }
        return texts.get(n)!;
      };
      const lost = new Set<string>();
      for (const h of items) {
        let found = false;
        for (const n of [h.page, h.page - 1, h.page + 1]) {
          const text = await textOf(n);
          if (text && reanchor(text, { exact: h.exact, prefix: h.prefix, suffix: h.suffix, ...(n === h.page ? { start: h.startOffset } : {}) })) {
            found = true;
            break;
          }
        }
        if (!found) lost.add(h.id);
      }
      if (live) setOrphans(lost);
    })();
    return () => {
      live = false;
    };
  }, [api, items]);
  return orphans;
}

function Where({ page, section }: { page: number; section: string | null }) {
  const { t, i18n } = useTranslation(NS);
  return (
    <p className="rd-hl-at">
      {section ? (
        <>
          <bdi dir="auto">{section}</bdi>
          {t('rr-ps-at-sep', { defaultValue: ', ' })}
        </>
      ) : null}
      {t('rr-rd-page-n', { defaultValue: 'p. {{n}}', n: formatFigure(page, i18n.language) })}
    </p>
  );
}

function Editor({
  item,
  onSave,
  onCancel,
}: {
  item: HighlightView;
  onSave: (patch: { note: string; tag: HighlightTag }) => Promise<void>;
  onCancel: () => void;
}) {
  const { t } = useTranslation(NS);
  const tagWord = useTagWord();
  const [note, setNote] = useState(item.note);
  const [tag, setTag] = useState<HighlightTag>(item.tag);
  const [state, setState] = useState<'idle' | 'saving' | 'failed'>('idle');
  const root = useRef<HTMLDivElement>(null);
  // Opening the note takes the caret, so a note is written from the keyboard the moment it is asked for.
  useEffect(() => {
    root.current?.querySelector<HTMLElement>('textarea')?.focus({ preventScroll: false });
  }, []);
  const save = async () => {
    setState('saving');
    try {
      await onSave({ note, tag });
    } catch {
      setState('failed');
    }
  };
  return (
    <div className="rd-hl-edit" ref={root}>
      <Field
        multiline
        label={t('rr-hl-note', { defaultValue: 'Your note' })}
        data-hl-note={item.id}
        value={note}
        maxLength={HIGHLIGHT_LIMITS.note}
        rows={4}
        onChange={(e) => setNote(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') {
            e.stopPropagation();
            onCancel();
          }
        }}
      />
      <Pick label={t('rr-hl-tag', { defaultValue: 'Your tag' })} value={tag} onChange={(e) => setTag(e.target.value as HighlightTag)}>
        {HIGHLIGHT_TAGS.map((x) => (
          <option key={x} value={x}>
            {tagWord(x)}
          </option>
        ))}
      </Pick>
      <ActLine>
        <Act primary onClick={() => void save()} disabled={state === 'saving'}>
          {state === 'saving' ? t('rr-hl-saving', { defaultValue: 'Saving' }) : t('rr-hl-save', { defaultValue: 'Save' })}
        </Act>
        <Act onClick={onCancel}>{t('rr-hl-cancel', { defaultValue: 'Cancel' })}</Act>
      </ActLine>
      {state === 'failed' ? (
        <p className="rd-hl-line" role="alert">
          {t('rr-hl-not-saved', { defaultValue: 'Not saved.' })}
        </p>
      ) : null}
    </div>
  );
}

interface ItemProps {
  item: HighlightView;
  orphan: boolean;
  editing: boolean;
  onEdit: (id: string | null) => void;
  onShow: (item: HighlightView) => void;
  hl: HighlightsState;
  /** In the list under "Notes" the page is named and offered; beside its page it is neither. */
  listed: boolean;
}

function Item({ item, orphan, editing, onEdit, onShow, hl, listed }: ItemProps) {
  const { t, i18n } = useTranslation(NS);
  const tagWord = useTagWord();
  const [confirm, setConfirm] = useState(false);
  const [failed, setFailed] = useState(false);
  const remove = async () => {
    setConfirm(false);
    try {
      await hl.remove(item.id);
    } catch {
      setFailed(true);
    }
  };
  return (
    <li className="rd-hl-item" data-orphan={orphan ? 'true' : undefined}>
      <blockquote className="rd-hl-q">
        <p dir="auto">{item.exact}</p>
      </blockquote>
      {listed || item.section ? <Where page={item.page} section={item.section} /> : null}
      {orphan ? <p className="rd-hl-line">{t('rr-hl-orphan', { defaultValue: 'Could not find this passage in this copy.' })}</p> : null}
      {item.origin === 'passage' ? (
        <p className="rd-hl-line">{t('rr-hl-from-passages', { defaultValue: 'Kept from the key passages, chosen by the passages method.' })}</p>
      ) : null}
      {item.tag !== 'none' ? (
        <p className="rd-hl-line">{t('rr-hl-your-tag', { defaultValue: 'Your tag: {{tag}}', tag: tagWord(item.tag) })}</p>
      ) : null}
      {item.note && !editing ? (
        <p className="rd-hl-note" dir="auto">
          {item.note}
        </p>
      ) : null}
      {editing ? (
        <Editor
          item={item}
          onCancel={() => onEdit(null)}
          onSave={async (patch) => {
            await hl.update(item.id, patch);
            onEdit(null);
          }}
        />
      ) : (
        <ActLine className="rd-hl-acts">
          {listed && !orphan ? (
            <Act onClick={() => onShow(item)}>{t('rr-ps-go', { defaultValue: 'Go to page {{n}}', n: formatFigure(item.page, i18n.language) })}</Act>
          ) : null}
          <Act onClick={() => onEdit(item.id)}>
            {item.note ? t('rr-hl-edit', { defaultValue: 'Edit note' }) : t('rr-hl-add-note', { defaultValue: 'Add a note' })}
          </Act>
          <Act tone="stamp" onClick={() => setConfirm(true)}>
            {t('rr-hl-delete', { defaultValue: 'Delete' })}
          </Act>
        </ActLine>
      )}
      {failed ? (
        <p className="rd-hl-line" role="alert">
          {t('rr-hl-delete-failed', { defaultValue: 'The highlight could not be deleted just now.' })}
        </p>
      ) : null}
      {confirm ? (
        <Confirm
          title={t('pp-hl-delete-title', { defaultValue: 'Delete this highlight?' })}
          confirm={t('rr-hl-delete', { defaultValue: 'Delete' })}
          onConfirm={() => void remove()}
          onCancel={() => setConfirm(false)}
        />
      ) : null}
    </li>
  );
}

function Pending({ p, hl, listed }: { p: PendingHighlight; hl: HighlightsState; listed: boolean }) {
  const { t } = useTranslation(NS);
  return (
    <li className="rd-hl-item" data-state={p.state}>
      <blockquote className="rd-hl-q">
        <p dir="auto">{p.sel.text}</p>
      </blockquote>
      {listed || p.section ? <Where page={p.sel.page} section={p.section} /> : null}
      {p.state === 'saving' ? (
        <p className="rd-hl-line" role="status">
          {t('rr-hl-saving', { defaultValue: 'Saving' })}
        </p>
      ) : p.state === 'quota' ? (
        <p className="rd-hl-line" role="alert">
          {t('rr-hl-quota', { defaultValue: 'The limit on highlights is reached, so this one was not saved.' })}
        </p>
      ) : (
        <>
          <p className="rd-hl-line" role="alert">
            {t('rr-hl-not-saved', { defaultValue: 'Not saved.' })}
          </p>
          <ActLine className="rd-hl-acts">
            <Act onClick={() => hl.retry(p.key)}>{t('rr-retry', { defaultValue: 'Try again' })}</Act>
            <Act onClick={() => hl.discard(p.key)}>{t('rr-hl-discard', { defaultValue: 'Discard' })}</Act>
          </ActLine>
        </>
      )}
    </li>
  );
}

export interface NotesProps {
  api: ReaderApi;
  hl: HighlightsState;
  orphans: ReadonlySet<string>;
  /** The highlight whose note is open, lifted so the reader's Note action can open it. */
  editing: string | null;
  onEdit: (id: string | null) => void;
  onShow: (item: HighlightView) => void;
}

/** The marks on one page, beside it. Nothing when the page has none. */
export function PageNotes({ page, hl, orphans, editing, onEdit, onShow }: NotesProps & { page: number }) {
  const items = hl.items.filter((h) => h.page === page);
  const pending = hl.pending.filter((p) => p.sel.page === page);
  if (!items.length && !pending.length) return null;
  return (
    <ul className="rd-hl-list">
      {items.map((item) => (
        <Item key={item.id} item={item} orphan={orphans.has(item.id)} editing={editing === item.id} onEdit={onEdit} onShow={onShow} hl={hl} listed={false} />
      ))}
      {pending.map((p) => (
        <Pending key={p.key} p={p} hl={hl} listed={false} />
      ))}
    </ul>
  );
}

/** Every mark of the paper in one list, in the order of the pages (a phone's "Notes"). */
export function AllNotes({ hl, orphans, editing, onEdit, onShow }: NotesProps) {
  if (!hl.items.length && !hl.pending.length) return null;
  return (
    <ol className="rd-hl-list">
      {hl.items.map((item) => (
        <Item key={item.id} item={item} orphan={orphans.has(item.id)} editing={editing === item.id} onEdit={onEdit} onShow={onShow} hl={hl} listed />
      ))}
      {hl.pending.map((p) => (
        <Pending key={p.key} p={p} hl={hl} listed />
      ))}
    </ol>
  );
}

/** What stands above the marks: who may make them, how many there are and how to take them away as a file. */
export function NotesBar({ hl }: { hl: HighlightsState }) {
  const { t, i18n } = useTranslation(NS);
  const signIn = useSignInHref();
  let body;
  if (!hl.member) {
    body = (
      <p className="rd-hl-line">
        {t('rr-hl-members', { defaultValue: 'Members can highlight passages and keep notes on them.' })}{' '}
        <a className="pp-act" href={signIn}>
          {t('rr-sign-in', { defaultValue: 'Sign in' })}
        </a>
      </p>
    );
  } else if (hl.loading) {
    body = (
      <p className="rd-hl-line" role="status">
        {t('pp-hl-loading', { defaultValue: 'Reading your highlights' })}
      </p>
    );
  } else if (hl.failed) {
    body = (
      <div className="rd-hl-line" role="alert">
        <p>{t('rr-hl-load-failed', { defaultValue: 'Your highlights could not be read just now.' })}</p>
        <Act onClick={() => void hl.reload()}>{t('rr-retry', { defaultValue: 'Try again' })}</Act>
      </div>
    );
  } else if (!hl.items.length && !hl.pending.length) {
    body = <p className="rd-hl-line">{t('rr-hl-empty', { defaultValue: 'Select text on a page to highlight it or add a note.' })}</p>;
  } else {
    body = (
      <>
        <p className="rd-hl-line">
          {t('rr-hl-count', {
            defaultValue_one: '{{n}} highlight',
            defaultValue: '{{n}} highlights',
            n: formatFigure(hl.items.length, i18n.language),
            count: hl.items.length,
          })}
        </p>
        <ActLine className="rd-hl-export" label={t('rr-hl-export', { defaultValue: 'Every quote you kept:' })}>
          <a className="pp-act" href={highlightExportUrl('md')} download>
            {t('rr-hl-export-md', { defaultValue: 'Markdown' })}
          </a>
          <a className="pp-act" href={highlightExportUrl('csv')} download>
            {t('rr-hl-export-csv', { defaultValue: 'CSV' })}
          </a>
        </ActLine>
      </>
    );
  }
  return (
    <div className="rd-hl-bar">
      {hl.savedPaper ? (
        <p className="rd-hl-line" role="status">
          {t('rr-hl-saved-paper', { defaultValue: 'Saved to your library with this highlight.' })}
        </p>
      ) : null}
      {body}
    </div>
  );
}
