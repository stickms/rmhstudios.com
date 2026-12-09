/**
 * NotebookTab: one calculation per line, computed on the device (spec docs/superpowers/specs/2026-12-09-
 * rmhcalculator-redesign.md section 5.8). No model is called here.
 *
 * One ruled sheet: a header strip (the saved notebooks, the title, "Not saved" while there are changes, New, Save,
 * Delete and the "On this device" mark), then the body, left to right in every language: the line numbers, the editor
 * and the results tape, each row 1.5rem so every result sits on its own line. The editor never scrolls vertically (it
 * grows by its rows) and the columns share the sheet's rules, so the rows stay aligned at every width.
 *
 * The results are computed as the member types. 500ms after typing stops, each line whose value changed prints in (a
 * 4px land under the wash) and the tape's sprocket margin feeds one pitch, and the status line under the body says the
 * error of the line with the caret (or the hint). Under Still the values change in place and nothing moves. Opening a
 * notebook or starting one prints nothing.
 */
import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { CircleAlert, Plus, RotateCcw, Save, Trash2 } from 'lucide-react';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import { Notice } from '@/components/ui/rules';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { evaluateNotebook, type LineResult } from '@/lib/rmhcalculator/notebook';
import { useNotebookActions, useNotebookList } from '@/components/rmhcalculator/useCalcNotebooks';
import { Paper } from '@/components/rmhcalculator/Paper';
import { calcStill } from '@/components/rmhcalculator/motion';
import { Caps } from '@/components/rmhcalculator/Caps';

interface Notebook {
  id: string | null;
  title: string;
  body: string;
}

const STARTER = '# Notebook - one calculation per line\nrent = $1,450 / 3\n5 ft in cm\n20% of 150\nrent * 12';
/** The editor's least height, in lines. */
const MIN_ROWS = 12;
/** A print, and the status line, wait for the typing to rest. */
const PRINT_MS = 500;

/** What a row shows, as one comparable string: a changed string is a changed row. */
const shown = (r: LineResult) => (r.kind === 'ok' ? `=${r.text}` : r.kind === 'error' ? `!${r.message}` : '');

/** The line (from 0) that holds a caret position. */
const lineAt = (text: string, pos: number) => {
  let line = 0;
  for (let i = 0; i < pos && i < text.length; i++) if (text.charCodeAt(i) === 10) line++;
  return line;
};

export default function NotebookTab() {
  const { t } = useTranslation('f-tools');
  const confirm = useConfirm();
  const list = useNotebookList();
  const { create, update, remove: removeRow } = useNotebookActions();
  const saved = useMemo(() => list.data?.notebooks ?? [], [list.data]);
  // Until the member picks, edits or starts one, the tab shows their newest notebook (the starter before one loads).
  const [picked, setPicked] = useState<Notebook | null>(null);
  const nb = useMemo<Notebook>(() => picked ?? saved[0] ?? { id: null, title: '', body: STARTER }, [picked, saved]);
  const [dirty, setDirty] = useState(false);
  // Each New starts a fresh document, so the print never compares one notebook with another.
  const [generation, setGeneration] = useState(0);
  const busy = create.isPending || update.isPending || removeRow.isPending;

  const results = useMemo(() => evaluateNotebook(nb.body), [nb.body]);
  const lines = nb.body.split('\n').length;

  // ── The print and the status line ───────────────────────────────────────────────────────────────────────────────
  const doc = `${generation}:${nb.id ?? ''}`;
  const printed = useRef<{ doc: string; rows: string[] }>({ doc, rows: results.map(shown) });
  // Per line, how many times it has printed: a row's key carries it, so a print remounts the row and plays its land.
  const [prints, setPrints] = useState<number[]>([]);
  const [feed, setFeed] = useState(0);
  const [caretLine, setCaretLine] = useState(0);
  const [status, setStatus] = useState<{ line: number; message: string } | null>(null);

  useEffect(() => {
    const id = window.setTimeout(() => {
      const rows = results.map(shown);
      const last = printed.current;
      printed.current = { doc, rows };
      const caret = results[caretLine];
      setStatus(caret?.kind === 'error' ? { line: caretLine + 1, message: caret.message } : null);
      // A notebook just opened or started: its values are simply there.
      if (last.doc !== doc) {
        setPrints([]);
        return;
      }
      const changed = results.map((r, i) => r.kind === 'ok' && rows[i] !== last.rows[i]);
      if (!changed.some(Boolean) || calcStill()) return;
      setPrints((p) => results.map((_, i) => (p[i] ?? 0) + (changed[i] ? 1 : 0)));
      setFeed((f) => f + 1);
    }, PRINT_MS);
    return () => window.clearTimeout(id);
  }, [results, doc, caretLine]);

  const trackCaret = (el: HTMLTextAreaElement) => setCaretLine(lineAt(el.value, el.selectionStart ?? 0));

  // ── Saving, opening, starting and deleting ──────────────────────────────────────────────────────────────────────
  const save = useCallback(async () => {
    try {
      const title = nb.title.trim() || t('calc-untitled', { defaultValue: 'Untitled notebook' });
      const payload = { title, body: nb.body };
      if (nb.id) {
        await update.mutateAsync({ id: nb.id, body: payload });
        setPicked({ ...nb, title });
      } else {
        const { id } = await create.mutateAsync(payload);
        setPicked({ id, ...payload });
      }
      setDirty(false);
      toast.success(t('calc-saved', { defaultValue: 'Notebook saved' }));
    } catch (err) {
      toast.error(err instanceof Error ? err.message : t('calc-save-failed', { defaultValue: 'Could not save' }));
    }
  }, [nb, t, create, update]);

  const remove = useCallback(async () => {
    if (!nb.id) return;
    const sure = await confirm({
      title: t('calc-delete-title', { defaultValue: 'Delete this notebook?' }),
      description: t('calc-delete-body', { defaultValue: 'This cannot be undone.' }),
      confirmLabel: t('calc-delete', { defaultValue: 'Delete notebook' }),
      danger: true,
    });
    if (!sure) return;
    try {
      await removeRow.mutateAsync(nb.id);
      const rest = saved.filter((x) => x.id !== nb.id);
      setPicked(rest[0] ?? { id: null, title: '', body: '' });
      setDirty(false);
    } catch {
      toast.error(t('calc-delete-failed', { defaultValue: 'Could not delete' }));
    }
  }, [nb.id, saved, t, removeRow, confirm]);

  const edit = (patch: Partial<Notebook>) => {
    setPicked({ ...nb, ...patch });
    setDirty(true);
  };

  return (
    <Paper as="section" marks arrive className="rmhcalc-nb">
      <div className="rmhcalc-nb__head">
        <Select
          className="rmhcalc-nb__pick"
          containerClassName="rmhcalc-nb__pick-box"
          aria-label={t('calc-pick', { defaultValue: 'Choose a notebook' })}
          value={nb.id ?? ''}
          onChange={(e) => {
            const next = saved.find((x) => x.id === e.target.value);
            if (next) {
              setPicked({ id: next.id, title: next.title, body: next.body });
              setDirty(false);
            }
          }}
        >
          {!nb.id && <option value="">{t('calc-unsaved', { defaultValue: 'Unsaved notebook' })}</option>}
          {saved.map((x) => (
            <option key={x.id} value={x.id}>
              {x.title}
            </option>
          ))}
        </Select>

        <div className="rmhcalc-nb__name">
          <Input
            className="rmhcalc-nb__title"
            value={nb.title}
            onChange={(e) => edit({ title: e.target.value })}
            maxLength={120}
            dir="auto"
            aria-label={t('calc-title', { defaultValue: 'Notebook title' })}
            placeholder={t('calc-title', { defaultValue: 'Notebook title' })}
          />
          {dirty ? (
            // Unsaved changes: the words and a hollow dot, never a colour alone (3.4); Save is enabled too.
            <span className="rmhcalc-nb__unsaved rmhcalc-t-label">
              <span className="rmhcalc-nb__dot" aria-hidden="true" />
              <Caps>{t('calc-not-saved', { defaultValue: 'Not saved' })}</Caps>
            </span>
          ) : null}
        </div>

        <div className="rmhcalc-nb__actions">
          <Button
            variant="default"
            onClick={() => {
              setPicked({ id: null, title: '', body: '' });
              setDirty(false);
              setGeneration((g) => g + 1);
            }}
          >
            <Plus aria-hidden="true" />
            {t('calc-new', { defaultValue: 'New' })}
          </Button>
          <Button variant="primary" onClick={() => void save()} disabled={busy || !dirty}>
            <Save aria-hidden="true" />
            {t('calc-save', { defaultValue: 'Save' })}
          </Button>
          {nb.id ? (
            <IconButton
              icon={Trash2}
              label={t('calc-delete', { defaultValue: 'Delete notebook' })}
              onClick={() => void remove()}
              disabled={busy}
            />
          ) : null}
          {/* Nothing here calls a model: the mark says where the work happens, and has no live state. */}
          <span className="rmhcalc-nb__local rmhcalc-t-label">
            <Caps>{t('calc-local', { defaultValue: 'On this device' })}</Caps>
          </span>
        </div>
      </div>

      {list.isError ? (
        <Notice tone="danger" className="rmhcalc-nb__notice">
          <p className="rmhcalc-t-prose">{t('calc-load-failed-2', { defaultValue: 'Could not load your notebooks.' })}</p>
          <Button variant="default" onClick={() => void list.refetch()}>
            <RotateCcw aria-hidden="true" />
            {t('calc-retry', { defaultValue: 'Try again' })}
          </Button>
        </Notice>
      ) : null}

      {/* Lines, editor and results read left to right in every language, so each result stays beside its line. */}
      <div className="rmhcalc-nb__body" dir="ltr">
        <ol className="rmhcalc-nb__gutter" aria-hidden="true">
          {results.map((_, i) => (
            <li key={i}>{i + 1}</li>
          ))}
        </ol>
        <div className="rmhcalc-nb__editor">
          <Textarea
            className="rmhcalc-nb__input"
            value={nb.body}
            onChange={(e) => {
              edit({ body: e.target.value });
              trackCaret(e.currentTarget);
            }}
            onSelect={(e) => trackCaret(e.currentTarget)}
            rows={Math.max(lines, MIN_ROWS)}
            wrap="off"
            spellCheck={false}
            autoCapitalize="off"
            autoCorrect="off"
            maxLength={10_000}
            dir="auto"
            aria-label={t('calc-editor', { defaultValue: 'Notebook lines' })}
          />
        </div>
        <ol
          className="rmhcalc-nb__results"
          aria-label={t('calc-results', { defaultValue: 'Results' })}
          style={{ '--tape-feed': feed } as CSSProperties}
        >
          {results.map((r, i) => (
            <li
              key={`${i}:${prints[i] ?? 0}`}
              className="rmhcalc-nb__row"
              data-printed={prints[i] ? '' : undefined}
              data-error={r.kind === 'error' ? '' : undefined}
              title={r.kind === 'error' ? r.message : undefined}
            >
              {r.kind === 'ok' ? (
                <span className="rmhcalc-nb__value">
                  <span aria-hidden="true">= </span>
                  {r.text}
                </span>
              ) : r.kind === 'error' ? (
                <>
                  <CircleAlert aria-hidden="true" />
                  {/* Cut by CSS only: the whole message stays for a screen reader, and the status line shows it. */}
                  <span className="rmhcalc-nb__msg">{r.message}</span>
                </>
              ) : null}
            </li>
          ))}
        </ol>
      </div>

      <p className="rmhcalc-nb__status" role="status" data-error={status ? '' : undefined}>
        {status ? (
          <>
            <CircleAlert aria-hidden="true" />
            <span className="rmhcalc-t-label">
              <Caps>{t('calc-line', { defaultValue: 'Line {{n}}', n: status.line })}</Caps>
            </span>
            {/* The calculator's message names the line's own symbols, so it keeps their direction in Arabic. */}
            <span className="rmhcalc-nb__status-text rmhcalc-t-prose" dir="auto">
              {status.message}
            </span>
          </>
        ) : (
          <span className="rmhcalc-nb__status-text rmhcalc-t-prose" dir="auto">
            {t('calc-hint', {
              defaultValue: 'Every line is computed on your device. Try x = 12, 5 ft in cm, 20% of 150, or ans * 2.',
            })}
          </span>
        )}
      </p>
    </Paper>
  );
}
