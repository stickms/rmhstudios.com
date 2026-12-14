/**
 * "Your highlights": the passages a member marked in this paper, by page, with their notes and their own tags (FINAL.md
 * section 8.8; PR3 F2). Everything here is the reader's own hand, so their words are set in the pencil's ink and every
 * mark carries a pencil tick in the margin. A kept key passage says the passages method chose it. A highlight that
 * cannot be found in this copy's text is listed with its words and never dropped.
 */
import { useEffect, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { HIGHLIGHT_LIMITS, HIGHLIGHT_TAGS, highlightExportUrl, type HighlightTag, type HighlightView } from '@/lib/rmh-research/highlights.contract';
import { pageText, reanchor } from '@/lib/rmh-research/passages/anchor';
import { orFallback } from '@/lib/errors/settle';
import type { PageItem } from '@/lib/rmh-research/passages';
import { formatFigure } from '../notation';
import { useSignInHref } from '../SaveControl';
import type { HighlightsState, PendingHighlight } from './useHighlights';
import type { ReaderApi } from './usePassages';

function useTagWord() {
  const { t } = useTranslation('c-rmh-research');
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
function useOrphans(api: ReaderApi, items: readonly HighlightView[]): ReadonlySet<string> {
  const [orphans, setOrphans] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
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
  const { t, i18n } = useTranslation('c-rmh-research');
  return (
    <p className="rd-hl-at">
      {section ? (
        <>
          <bdi dir="auto" className="rr-src">
            {section}
          </bdi>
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
  const { t } = useTranslation('c-rmh-research');
  const tagWord = useTagWord();
  const [note, setNote] = useState(item.note);
  const [tag, setTag] = useState<HighlightTag>(item.tag);
  const [state, setState] = useState<'idle' | 'saving' | 'failed'>('idle');
  const noteId = useId();
  const tagId = useId();
  const save = async () => {
    setState('saving');
    try {
      await onSave({ note, tag });
    } catch {
      setState('failed');
    }
  };
  return (
    <div className="rd-hl-edit">
      <label className="rd-hl-k" htmlFor={noteId}>
        {t('rr-hl-note', { defaultValue: 'Your note' })}
      </label>
      {/* ui-handrolled-ok: the microsite's own field (rr-field), styled by rmh-research.css */}
      <textarea
        id={noteId}
        data-hl-note={item.id}
        className="rr-field rd-hl-note-field"
        value={note}
        maxLength={HIGHLIGHT_LIMITS.note}
        rows={4}
        onChange={(e) => setNote(e.target.value)}
      />
      <label className="rd-hl-k" htmlFor={tagId}>
        {t('rr-hl-tag', { defaultValue: 'Your tag' })}
      </label>
      {/* ui-handrolled-ok: the microsite's own field (rr-field), styled by rmh-research.css */}
      <select id={tagId} className="rr-field" value={tag} onChange={(e) => setTag(e.target.value as HighlightTag)}>
        {HIGHLIGHT_TAGS.map((x) => (
          <option key={x} value={x}>
            {tagWord(x)}
          </option>
        ))}
      </select>
      <p className="rd-hl-acts">
        <button type="button" className="rr-btn rr-btn--sm rr-btn--primary" disabled={state === 'saving'} onClick={() => void save()}>
          {state === 'saving' ? t('rr-hl-saving', { defaultValue: 'Saving' }) : t('rr-hl-save', { defaultValue: 'Save' })}
        </button>
        <button type="button" className="rr-btn rr-btn--sm" onClick={onCancel}>
          {t('rr-hl-cancel', { defaultValue: 'Cancel' })}
        </button>
      </p>
      {state === 'failed' ? (
        <p className="rd-hl-note-line" role="alert">
          {t('rr-hl-not-saved', { defaultValue: 'Not saved.' })}
        </p>
      ) : null}
    </div>
  );
}

function Item({
  item,
  orphan,
  editing,
  onEdit,
  onShow,
  hl,
}: {
  item: HighlightView;
  orphan: boolean;
  editing: boolean;
  onEdit: (id: string | null) => void;
  onShow: (item: HighlightView) => void;
  hl: HighlightsState;
}) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const tagWord = useTagWord();
  const [confirm, setConfirm] = useState(false);
  const [failed, setFailed] = useState(false);
  const remove = async () => {
    try {
      await hl.remove(item.id);
    } catch {
      setFailed(true);
    }
  };
  return (
    <li className="rd-hl-item" data-orphan={orphan ? 'true' : undefined}>
      <blockquote className="rd-hl-q">
        <p dir="auto" className="rr-src">
          {item.exact}
        </p>
      </blockquote>
      <Where page={item.page} section={item.section} />
      {orphan ? (
        <p className="rd-hl-note-line">{t('rr-hl-orphan', { defaultValue: 'Could not find this passage in this copy.' })}</p>
      ) : null}
      {item.origin === 'passage' ? (
        <p className="rd-hl-mine">{t('rr-hl-from-passages', { defaultValue: 'Kept from the key passages, chosen by the passages method.' })}</p>
      ) : null}
      {item.tag !== 'none' ? (
        <p className="rd-hl-mine">{t('rr-hl-your-tag', { defaultValue: 'Your tag: {{tag}}', tag: tagWord(item.tag) })}</p>
      ) : null}
      {item.note && !editing ? (
        <p className="rd-hl-mine rd-hl-note" dir="auto">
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
        <p className="rd-hl-acts">
          {!orphan ? (
            <button type="button" className="rr-btn rr-btn--sm" onClick={() => onShow(item)}>
              {t('rr-ps-go', { defaultValue: 'Go to page {{n}}', n: formatFigure(item.page, i18n.language) })}
            </button>
          ) : null}
          <button type="button" className="rr-btn rr-btn--sm" onClick={() => onEdit(item.id)}>
            {item.note ? t('rr-hl-edit', { defaultValue: 'Edit note' }) : t('rr-hl-add-note', { defaultValue: 'Add a note' })}
          </button>
          {confirm ? (
            <button type="button" className="rr-btn rr-btn--sm" onClick={() => void remove()}>
              {t('rr-hl-delete-sure', { defaultValue: 'Delete it' })}
            </button>
          ) : (
            <button type="button" className="rr-btn rr-btn--sm" onClick={() => setConfirm(true)}>
              {t('rr-hl-delete', { defaultValue: 'Delete' })}
            </button>
          )}
        </p>
      )}
      {failed ? (
        <p className="rd-hl-note-line" role="alert">
          {t('rr-hl-delete-failed', { defaultValue: 'The highlight could not be deleted just now.' })}
        </p>
      ) : null}
    </li>
  );
}

function Pending({ p, hl }: { p: PendingHighlight; hl: HighlightsState }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <li className="rd-hl-item" data-state={p.state}>
      <blockquote className="rd-hl-q">
        <p dir="auto" className="rr-src">
          {p.sel.text}
        </p>
      </blockquote>
      <Where page={p.sel.page} section={p.section} />
      {p.state === 'saving' ? (
        <p className="rd-hl-note-line" role="status">
          {t('rr-hl-saving', { defaultValue: 'Saving' })}
        </p>
      ) : p.state === 'quota' ? (
        <p className="rd-hl-note-line" role="alert">
          {t('rr-hl-quota', { defaultValue: 'The limit on highlights is reached, so this one was not saved.' })}
        </p>
      ) : (
        <>
          <p className="rd-hl-note-line" role="alert">
            {t('rr-hl-not-saved', { defaultValue: 'Not saved.' })}
          </p>
          <p className="rd-hl-acts">
            <button type="button" className="rr-btn rr-btn--sm" onClick={() => hl.retry(p.key)}>
              {t('rr-retry', { defaultValue: 'Try again' })}
            </button>
            <button type="button" className="rr-btn rr-btn--sm" onClick={() => hl.discard(p.key)}>
              {t('rr-hl-discard', { defaultValue: 'Discard' })}
            </button>
          </p>
        </>
      )}
    </li>
  );
}

export default function HighlightsRail({
  api,
  hl,
  editing,
  onEdit,
  onShow,
}: {
  api: ReaderApi;
  hl: HighlightsState;
  /** The highlight whose note is open, lifted so the reader's Note action can open it. */
  editing: string | null;
  onEdit: (id: string | null) => void;
  onShow: (item: HighlightView) => void;
}) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const signIn = useSignInHref();
  const orphans = useOrphans(api, hl.items);
  const headId = useId();

  let body;
  if (!hl.member) {
    body = (
      <p className="rd-hl-empty">
        {t('rr-hl-members', { defaultValue: 'Members can highlight passages and keep notes on them.' })}{' '}
        <a className="rr-link" href={signIn}>
          {t('rr-sign-in', { defaultValue: 'Sign in' })}
        </a>
      </p>
    );
  } else if (hl.loading) {
    body = (
      <p className="rd-hl-empty" role="status">
        {t('rr-hl-loading', { defaultValue: 'Reading your highlights…' })}
      </p>
    );
  } else if (hl.failed) {
    body = (
      <>
        <p className="rd-hl-empty" role="alert">
          {t('rr-hl-load-failed', { defaultValue: 'Your highlights could not be read just now.' })}
        </p>
        <p className="rd-hl-acts">
          <button type="button" className="rr-btn rr-btn--sm" onClick={() => void hl.reload()}>
            {t('rr-retry', { defaultValue: 'Try again' })}
          </button>
        </p>
      </>
    );
  } else if (!hl.items.length && !hl.pending.length) {
    body = <p className="rd-hl-empty">{t('rr-hl-empty', { defaultValue: 'Select text on a page to highlight it or add a note.' })}</p>;
  } else {
    body = (
      <>
        <p className="rd-hl-count">
          {t('rr-hl-count', {
            defaultValue_one: '{{n}} highlight',
            defaultValue: '{{n}} highlights',
            n: formatFigure(hl.items.length, i18n.language),
            count: hl.items.length,
          })}
        </p>
        <ol className="rd-hl-list">
          {hl.items.map((item) => (
            <Item
              key={item.id}
              item={item}
              orphan={orphans.has(item.id)}
              editing={editing === item.id}
              onEdit={onEdit}
              onShow={onShow}
              hl={hl}
            />
          ))}
          {hl.pending.map((p) => (
            <Pending key={p.key} p={p} hl={hl} />
          ))}
        </ol>
        <p className="rd-hl-export">
          {t('rr-hl-export', { defaultValue: 'Every quote you kept:' })}{' '}
          <a className="rr-link" href={highlightExportUrl('md')} download>
            {t('rr-hl-export-md', { defaultValue: 'Markdown' })}
          </a>{' '}
          <a className="rr-link" href={highlightExportUrl('csv')} download>
            {t('rr-hl-export-csv', { defaultValue: 'CSV' })}
          </a>
        </p>
      </>
    );
  }

  return (
    <section className="rd-hl" aria-labelledby={headId}>
      <h3 id={headId} className="rd-hl-title">
        {t('rr-hl-title', { defaultValue: 'Your highlights' })}
      </h3>
      {hl.savedPaper ? (
        <p className="rd-hl-mine" role="status">
          {t('rr-hl-saved-paper', { defaultValue: 'Saved to your library with this highlight.' })}
        </p>
      ) : null}
      {body}
    </section>
  );
}
