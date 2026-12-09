/**
 * ScientificCalculator: the expression pad (spec docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md section
 * 5.2). It owns the run: the expression, the angle, the request, the answer, the history and the abort.
 *
 * The reader builds an expression (typing, or the keypad, which types at the caret) and presses `=`. Nothing is
 * evaluated here: the expression is streamed to the model, whose working is written on the tape as it arrives and
 * whose answer lands on the readout. Answers are kept on a ledger for this session (in memory, newest first, twenty,
 * successful answers only); picking one puts its expression back.
 *
 * The parts: `Readout` (the sheet), `Keypad` (the keys), the tape (`ReasoningStream`, a column beside the sheet from
 * 1024px with the ledger under its tear line, a strip under the keys below that) and `HistoryLedger`.
 *
 * The caret: a pointer press on a key never takes focus from the field (`Keypad` prevents the mousedown), the text is
 * typed at the selection, and the caret is put back in a layout effect after the commit, so it is where the reader
 * left it before the next paint. A keyboard press keeps focus on the key.
 */

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { computeStream, CalcStreamError } from '@/lib/rmhcalculator/client';
import type { AngleMode, CalcModel, ComputeResult } from '@/lib/rmhcalculator/types';
import { ReasoningStream, toRows } from '@/components/rmhcalculator/ReasoningStream';
import { RunStatus, type RunState } from '@/components/rmhcalculator/LiveMark';
import { useCalcModel } from '@/components/rmhcalculator/model-context';
import { Readout, useFresh, type ReadoutPhase } from '@/components/rmhcalculator/Readout';
import { Keypad, type KeypadHandle, type KeyVia } from '@/components/rmhcalculator/Keypad';
import { HistoryLedger, type LedgerItem } from '@/components/rmhcalculator/HistoryLedger';
import type { KeyDef } from '@/components/rmhcalculator/keys';
import { STAGGER_LINE, T_LAND, calcStill } from '@/components/rmhcalculator/motion';

interface RunRequest {
  expression: string;
  model: CalcModel;
  angleMode: AngleMode;
}

const HISTORY_MAX = 20;
/** A new ledger row lands a stagger after the answer, with the wash. */
const LEDGER_LAND_MS = STAGGER_LINE + T_LAND + 100;

export function ScientificCalculator({ visible = true }: { visible?: boolean }) {
  const { t } = useTranslation('c-rmhcalculator');
  const { model, setModel } = useCalcModel();
  const fieldRef = useRef<HTMLTextAreaElement>(null);
  const keypadRef = useRef<KeypadHandle>(null);
  const abortRef = useRef<AbortController | null>(null);
  const lastRequest = useRef<RunRequest | null>(null);
  const historySeq = useRef(0);
  // Where the caret goes after the next commit, and whether the field takes focus (a pointer press) or not (a key).
  const caretRef = useRef<{ pos: number; focus: boolean } | null>(null);
  // Set when the system keyboard is asked back while the field already has focus: it is blurred and focused again.
  const refocusRef = useRef(false);

  const [expression, setExpression] = useState('');
  const [angleMode, setAngleMode] = useState<AngleMode>('rad');
  const [computing, setComputing] = useState(false);
  const [reasoning, setReasoning] = useState('');
  const [result, setResult] = useState<ComputeResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [history, setHistory] = useState<LedgerItem[]>([]);
  // The run on the tape: when it was sent (for the chips' seconds) and how it ended.
  const [startedAt, setStartedAt] = useState<number | null>(null);
  const [ended, setEnded] = useState<'done' | 'stopped' | null>(null);
  // The answer shown: which model gave it and how long it took (the strip's tag), and a count of answers landed.
  const [shown, setShown] = useState<{ model: CalcModel; seconds: number } | null>(null);
  const [resultKey, setResultKey] = useState(0);
  const [leaving, setLeaving] = useState<string | null>(null);
  // On a touch screen, the first key press closes the system keyboard so the keypad can be used; a tap on the field
  // opens it again.
  const [inputMode, setInputMode] = useState<'text' | 'none'>('text');
  // Counts caret requests, so one whose text equals the field's (a ledger row or an example already in the field)
  // still commits and runs the caret effect: React skips a render when only the same string is set.
  const [caretTick, setCaretTick] = useState(0);

  // A run in flight when the panel goes (the whole app unmounting) is aborted, not left streaming against the limit.
  useEffect(() => () => abortRef.current?.abort(), []);

  // The caret goes back after the commit that changed the text (or asked for it), before the next paint.
  useLayoutEffect(() => {
    const next = caretRef.current;
    const el = fieldRef.current;
    if (!next || !el) return;
    caretRef.current = null;
    if (next.focus) el.focus({ preventScroll: true });
    el.setSelectionRange(next.pos, next.pos);
  }, [expression, caretTick]);

  /** Put the caret at `pos` after the next commit, taking focus or not. */
  const requestCaret = useCallback((pos: number, focus: boolean) => {
    caretRef.current = { pos, focus };
    setCaretTick((n) => n + 1);
  }, []);

  useLayoutEffect(() => {
    const el = fieldRef.current;
    if (!refocusRef.current || !el) return;
    refocusRef.current = false;
    el.blur();
    el.focus({ preventScroll: true });
  }, [inputMode]);

  /** Type `text` at the field's selection. */
  const insert = useCallback((text: string, focus: boolean) => {
    const el = fieldRef.current;
    if (!el) {
      setExpression((prev) => prev + text);
      return;
    }
    const value = el.value;
    const start = el.selectionStart ?? value.length;
    const end = el.selectionEnd ?? value.length;
    requestCaret(start + text.length, focus);
    setExpression(value.slice(0, start) + text + value.slice(end));
  }, [requestCaret]);

  /** Delete the selection, or the character before the caret. */
  const backspace = useCallback((focus: boolean) => {
    const el = fieldRef.current;
    if (!el) {
      setExpression((prev) => prev.slice(0, -1));
      return;
    }
    const value = el.value;
    const start = el.selectionStart ?? value.length;
    const end = el.selectionEnd ?? value.length;
    if (start === end && start === 0) {
      if (focus) el.focus({ preventScroll: true });
      return;
    }
    const from = start === end ? start - 1 : start;
    requestCaret(from, focus);
    setExpression(value.slice(0, from) + value.slice(end));
  }, [requestCaret]);

  /**
   * Empty the field so the browser's undo brings it back: the text is selected and deleted as an edit, which the
   * undo stack keeps (Ctrl+Z, Cmd+Z). Where `execCommand` is not honoured, the value is set directly.
   */
  const clearField = useCallback((returnFocusTo: HTMLElement | null) => {
    const el = fieldRef.current;
    if (el?.value) {
      el.focus({ preventScroll: true });
      el.select();
      let edited: boolean;
      try {
        edited = document.execCommand('delete');
      } catch {
        edited = false;
      }
      if (!edited || el.value) setExpression('');
    } else if (!el) {
      setExpression('');
    }
    returnFocusTo?.focus({ preventScroll: true });
  }, []);

  const run = useCallback(
    (req: RunRequest) => {
      abortRef.current?.abort();
      // The answer shown leaves as the new run starts (6.5); under Still it is simply gone.
      if (result?.result && !result.error && !calcStill()) setLeaving(result.result);
      lastRequest.current = req;
      const started = performance.now();
      setComputing(true);
      setReasoning('');
      setResult(null);
      setError(null);
      setShown(null);
      setStartedAt(started);
      setEnded(null);

      const { promise, controller } = computeStream(req, {
        onThinking: (d) => setReasoning((r) => r + d),
        onResult: (res) => {
          const seconds = (performance.now() - started) / 1000;
          setResult(res);
          setResultKey((k) => k + 1);
          setShown({ model: req.model, seconds });
          if (res.result && !res.error) {
            historySeq.current += 1;
            const item: LedgerItem = {
              id: historySeq.current,
              expression: req.expression,
              result: res.result,
              model: req.model,
              seconds,
            };
            setHistory((h) => [item, ...h].slice(0, HISTORY_MAX));
          }
        },
      });
      abortRef.current = controller;
      promise
        .then(() => {
          if (!controller.signal.aborted) setEnded('done');
        })
        .catch((err) => {
          // An abort (a new run, or the panel going) is not an error.
          if (controller.signal.aborted) return;
          setError(
            err instanceof CalcStreamError ? err.message : t('error-generic', { defaultValue: 'Something went wrong.' }),
          );
          setEnded('stopped');
        })
        .finally(() => {
          if (abortRef.current === controller) {
            setComputing(false);
            abortRef.current = null;
          }
        });
    },
    [result, t],
  );

  const compute = useCallback(() => {
    const expr = expression.trim();
    if (!expr || computing) return;
    run({ expression: expr, model, angleMode });
  }, [expression, computing, model, angleMode, run]);

  /** Try again: the same expression with the same model and angle as the run that failed. */
  const retry = useCallback(() => {
    if (lastRequest.current && !computing) run(lastRequest.current);
  }, [computing, run]);

  /** AC: the field (undoably), the answer and the tape. A run in flight keeps going. */
  const clearAll = (via: KeyVia | null) => {
    clearField(via && !via.pointer ? via.target : null);
    if (via?.pointer) fieldRef.current?.focus({ preventScroll: true });
    setResult(null);
    setError(null);
    setReasoning('');
    setLeaving(null);
    if (!abortRef.current) {
      setStartedAt(null);
      setEnded(null);
      setShown(null);
    }
  };

  const onPress = (key: KeyDef, via: KeyVia) => {
    if (via.touch) setInputMode('none');
    if (key.action === 'clear') return clearAll(via);
    if (key.action === 'back') return backspace(via.pointer);
    if (key.action === 'equals') return compute();
    if (key.insert) insert(key.insert, via.pointer);
  };

  const onFieldKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.nativeEvent.isComposing) return;
    const plain = !e.ctrlKey && !e.metaKey && !e.altKey;
    // Enter computes; Shift+Enter is a newline, as in every multi-line prompt on the site.
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      if (plain) keypadRef.current?.echo('Enter');
      compute();
      return;
    }
    // Escape empties the field, undoably.
    if (e.key === 'Escape' && e.currentTarget.value) {
      e.preventDefault();
      keypadRef.current?.echo('Escape');
      clearField(null);
      return;
    }
    if (plain && e.key !== 'Enter' && e.key !== 'Escape') keypadRef.current?.echo(e.key);
  };

  const onFieldPointerDown = () => {
    if (inputMode !== 'none') return;
    if (document.activeElement === fieldRef.current) refocusRef.current = true;
    setInputMode('text');
  };

  const pick = (item: LedgerItem) => {
    requestCaret(item.expression.length, true);
    setExpression(item.expression);
    setResult(null);
    setError(null);
  };

  const fillExample = (text: string) => {
    requestCaret(text.length, true);
    setExpression(text);
  };

  const onLeft = useCallback(() => setLeaving(null), []);

  // The run on the tape (spec 5.5): working until something is written, live while it is, then done or stopped.
  const runState: RunState = computing
    ? reasoning
      ? 'live'
      : 'working'
    : (ended ?? (startedAt !== null ? 'done' : 'idle'));

  const phase: ReadoutPhase = computing
    ? 'running'
    : error
      ? 'error'
      : result?.error
        ? 'no-answer'
        : result?.result
          ? 'result'
          : expression.trim()
            ? 'typing'
            : 'empty';

  // The phone's ticker: the tape's newest row and its number, read the same way the tape reads its rows.
  const ticker = useMemo(() => {
    if (!computing) return { n: 0, text: '' };
    const rows = toRows(reasoning);
    return { n: rows.length, text: rows[rows.length - 1] ?? '' };
  }, [computing, reasoning]);
  const newestId = history[0]?.id ?? null;
  const ledgerFresh = useFresh(newestId, LEDGER_LAND_MS);
  const freshId = ledgerFresh ? newestId : null;

  return (
    <div className="rmhcalc-sci">
      <RunStatus state={runState} />
      <div className="rmhcalc-sci__main">
        <Readout
          fieldRef={fieldRef}
          expression={expression}
          onExpressionChange={setExpression}
          onFieldKeyDown={onFieldKeyDown}
          onFieldPointerDown={onFieldPointerDown}
          inputMode={inputMode}
          angleMode={angleMode}
          onAngleMode={setAngleMode}
          model={model}
          onModel={setModel}
          phase={phase}
          runState={runState}
          startedAt={startedAt}
          paused={!visible}
          result={result}
          error={error}
          shown={shown}
          resultKey={resultKey}
          leaving={leaving}
          onLeft={onLeft}
          ticker={ticker}
          onRetry={retry}
          onExample={fillExample}
        />
        <Keypad ref={keypadRef} onPress={onPress} onType={(text) => insert(text, false)} />
      </div>

      {/* The tape: a column beside the readout from 1024px, holding the ledger under a tear line; a strip under the
          keys below that, with the ledger as its own tape after it (CSS shows one of the two ledgers). */}
      <ReasoningStream
        className="rmhcalc-sci__tape"
        variant="column"
        text={reasoning}
        active={computing}
        runState={runState}
        startedAt={startedAt}
        paused={!visible}
        ledger={<HistoryLedger items={history} onPick={pick} freshId={freshId} />}
      />
      <HistoryLedger className="rmhcalc-sci__ledger" asTape items={history} onPick={pick} freshId={freshId} />
    </div>
  );
}
