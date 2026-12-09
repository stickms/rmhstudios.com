/**
 * Readout: the Scientific sheet of graph paper (spec docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md
 * section 5.2). Its rows, in order:
 *
 *  - the top strip: the angle and model choices where a run starts, and at the inline end the model and seconds of the
 *    answer shown;
 *  - the expression field, transparent over the grid with a writing line under it, a 44px target at one line and
 *    growing by lines to five;
 *  - the typeset echo of what can be parsed (STIX Two Math), a line of one fixed size, empty or holding a fraction;
 *  - a perforated rule;
 *  - the answer line: an `<output>` holding only the answer ("No answer" or "Not computed" and the sentence when there
 *    is none), so it announces once per result; the value is set to fill its line, up to 64px;
 *  - the meta line: the exact form and Show steps, the sentence of an error, or (on a phone, while a run goes) a ticker
 *    of the newest row on the tape, its index first, so it reads as a tape line and not a second answer;
 *  - the steps, only while the reader has opened them; a new result closes them again (spec 5.2), so a result never
 *    moves the keypad.
 *
 * Every row but the field and the steps keeps its block size in every state, so a result never moves the keypad.
 * Maths is left to right in every language (the echo, the answer and the exact form are isolated); a worded question
 * takes its own direction (`dir="auto"`).
 */
import {
  useEffect,
  useId,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type MouseEvent,
  type RefObject,
} from 'react';
import { useTranslation } from 'react-i18next';
import { Check, CircleAlert, CircleSlash, Copy } from 'lucide-react';
import { toast } from '@/lib/toast';
import { useClipboard } from '@/hooks/useClipboard';
import type { AngleMode, CalcModel, ComputeResult } from '@/lib/rmhcalculator/types';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Textarea } from '@/components/ui/textarea';
import { ChoiceGroup } from '@/components/ui/choice-group';
import { HorizontalScroller } from '@/components/ui/horizontal-scroller';
import { ModelToggle } from '@/components/rmhcalculator/ModelToggle';
import { Paper } from '@/components/rmhcalculator/Paper';
import { Caps } from '@/components/rmhcalculator/Caps';
import { MathEcho } from '@/components/rmhcalculator/MathEcho';
import { LiveMark, type RunState } from '@/components/rmhcalculator/LiveMark';
import { STAGGER_LINE, T_LAND, T_WIPE } from '@/components/rmhcalculator/motion';

/** What the answer line is showing. */
export type ReadoutPhase = 'empty' | 'typing' | 'running' | 'result' | 'no-answer' | 'error';

/**
 * True from the render in which `key` changes until `ms` later, so a one-shot land plays when something arrives and
 * not again when the panel is hidden and shown (a `display` change restarts CSS animations). False at mount.
 */
export function useFresh(key: number | string | null, ms: number): boolean {
  const [settled, setSettled] = useState(key);
  useEffect(() => {
    if (settled === key) return;
    const id = window.setTimeout(() => setSettled(key), ms);
    return () => window.clearTimeout(id);
  }, [key, settled, ms]);
  return settled !== key;
}

/** How long a new answer's lines take to land: the value after one stagger, the meta line after two. */
const ANSWER_LAND_MS = 2 * STAGGER_LINE + Math.max(T_WIPE, T_LAND) + 100;
/** Opened steps land a stagger apart, the sixth and later together. */
const STEPS_LAND_MS = 5 * STAGGER_LINE + T_LAND + 100;

export function Readout({
  fieldRef,
  expression,
  onExpressionChange,
  onFieldKeyDown,
  onFieldPointerDown,
  inputMode,
  angleMode,
  onAngleMode,
  model,
  onModel,
  phase,
  runState,
  startedAt,
  paused,
  result,
  error,
  shown,
  resultKey,
  leaving,
  onLeft,
  ticker,
  onRetry,
  onExample,
}: {
  fieldRef: RefObject<HTMLTextAreaElement | null>;
  expression: string;
  onExpressionChange: (value: string) => void;
  onFieldKeyDown: (e: KeyboardEvent<HTMLTextAreaElement>) => void;
  onFieldPointerDown: () => void;
  inputMode: 'text' | 'none';
  angleMode: AngleMode;
  onAngleMode: (mode: AngleMode) => void;
  model: CalcModel;
  onModel: (model: CalcModel) => void;
  phase: ReadoutPhase;
  runState: RunState;
  startedAt: number | null;
  paused: boolean;
  result: ComputeResult | null;
  error: string | null;
  /** The model and seconds of the answer shown, for the strip's tag. */
  shown: { model: CalcModel; seconds: number } | null;
  /** Counts results that have landed, so each lands once. */
  resultKey: number;
  /** The previous answer, leaving as a new run starts. */
  leaving: string | null;
  onLeft: () => void;
  /** The newest row on the tape and its number, for the phone's ticker while a run goes. */
  ticker: { n: number; text: string };
  onRetry: () => void;
  onExample: (text: string) => void;
}) {
  const { t } = useTranslation('c-rmhcalculator');
  const stepsId = useId();
  const { copied, copy } = useClipboard();
  // The steps are the reader's to open; a new result closes them, so a result never moves the keypad.
  const [stepsFor, setStepsFor] = useState<number | null>(null);
  const stepsOpen = stepsFor === resultKey;
  const fresh = useFresh(resultKey, ANSWER_LAND_MS);
  const stepsFresh = useFresh(stepsOpen ? resultKey : null, STEPS_LAND_MS);

  /**
   * Grow the field to fit what is in it, then stop and scroll: **fallback only.** `field-sizing: content` in
   * styles/scientific.css does this natively, inside the layout pass the browser is already running. The `CSS.supports`
   * guard is the point: a height write followed by a `scrollHeight` read forces layout on every keystroke, so it must
   * not run anywhere the browser is already doing the work (docs/archive/2026/performance-audit-2026-08-12.md 1.7).
   */
  useEffect(() => {
    if (typeof CSS !== 'undefined' && CSS.supports?.('field-sizing', 'content')) return;
    const el = fieldRef.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${el.scrollHeight}px`;
  }, [expression, fieldRef]);

  // A leaving answer that never gets its animation end (a hidden panel) is dropped after its time.
  useEffect(() => {
    if (!leaving) return;
    const id = window.setTimeout(onLeft, 400);
    return () => window.clearTimeout(id);
  }, [leaving, onLeft]);

  const value = phase === 'result' ? (result?.result ?? '') : '';
  const steps = phase === 'result' ? (result?.steps ?? []) : [];
  const exact = phase === 'result' ? (result?.exact ?? '') : '';
  const sentence = phase === 'error' ? (error ?? '') : phase === 'no-answer' ? (result?.error ?? '') : '';
  const modelName = (m: CalcModel) =>
    m === 'reasoner' ? t('model-reasoner', { defaultValue: 'Reasoner' }) : t('model-chat', { defaultValue: 'Chat' });

  const examples = [
    t('example-1', { defaultValue: 'integral of x^2 from 0 to 3' }),
    t('example-2', { defaultValue: 'solve x^2 - 5x + 6 = 0' }),
    t('example-3', { defaultValue: '15% of 240' }),
    t('example-4', { defaultValue: 'derivative of x sin(x)' }),
  ];

  const onCopy = (e: MouseEvent<HTMLButtonElement>) => {
    if (!value) return;
    const button = e.currentTarget;
    void copy(value).then((ok) => {
      // Where the clipboard API is refused, the hook copies through a hidden field it focuses and removes, which drops
      // focus on the body; a keyboard reader stays on Copy.
      if (document.activeElement === document.body && button.isConnected) button.focus({ preventScroll: true });
      if (ok) toast.success(t('copied', { defaultValue: 'Copied to clipboard' }));
    });
  };

  return (
    <Paper className="rmhcalc-readout" grid marks arrive>
      {/* The top strip: the choices a run is sent with, and the tag of the answer shown. */}
      <div className="rmhcalc-readout__strip">
        <div className="rmhcalc-readout__choices">
          <ChoiceGroup
            value={angleMode}
            onChange={onAngleMode}
            aria-label={t('angle-mode', { defaultValue: 'Angle mode' })}
            options={(['rad', 'deg'] as AngleMode[]).map((m) => ({
              value: m,
              label: m === 'rad' ? t('rad', { defaultValue: 'RAD' }) : t('deg', { defaultValue: 'DEG' }),
              // The painted abbreviation is spelled by some screen readers; the option is named by its whole word.
              name:
                m === 'rad' ? t('rad-name', { defaultValue: 'Radians' }) : t('deg-name', { defaultValue: 'Degrees' }),
            }))}
          />
          {/* The hint is the group's description, read with it; it is not painted here or in Graphing, because the tape
              under both says the same thing in a sentence and this strip is one 32px line (spec 5.2). */}
          <ModelToggle value={model} onChange={onModel} descriptionClassName="sr-only" />
        </div>
        {shown ? (
          <p className="rmhcalc-readout__tag rmhcalc-t-label">
            <Caps>
              {modelName(shown.model)}{' '}
              <bdi className="rmhcalc-readout__secs">
                {t('run-elapsed', { defaultValue: '{{seconds}} s', seconds: shown.seconds.toFixed(1) })}
              </bdi>
            </Caps>
          </p>
        ) : null}
      </div>

      {/* A textarea, not a single line: what goes in here is a prompt for a model, a long integral or a worded question,
          and it must all stay in view. One row at rest; it grows with the text (field-sizing, styles/scientific.css). */}
      <Textarea
        ref={fieldRef}
        rows={1}
        inputMode={inputMode}
        autoComplete="off"
        autoCorrect="off"
        autoCapitalize="off"
        spellCheck={false}
        dir="auto"
        className="rmhcalc-readout__field"
        placeholder={t('expr-placeholder', { defaultValue: 'Enter an expression…' })}
        aria-label={t('expr-label', { defaultValue: 'Expression' })}
        value={expression}
        onChange={(e) => onExpressionChange(e.target.value)}
        onKeyDown={onFieldKeyDown}
        onPointerDown={onFieldPointerDown}
      />

      {/* The typeset echo. The field holds the same text, so a screen reader skips it. */}
      <div className="rmhcalc-readout__echo" aria-hidden="true">
        <MathEcho source={expression} decorative />
      </div>

      <div className="rmhcalc-readout__rule" aria-hidden="true" />

      <div className="rmhcalc-readout__out" data-state={phase}>
        <div className="rmhcalc-readout__answer">
          <div
            className="rmhcalc-readout__slot"
            style={value ? ({ '--answer-len': value.length + 2 } as CSSProperties) : undefined}
          >
            <output className="rmhcalc-readout__output" aria-label={t('answer', { defaultValue: 'Answer' })}>
              {phase === 'running' && !leaving ? (
                <span className="rmhcalc-readout__wait" aria-hidden="true">
                  <span className="rmhcalc-readout__eq">=</span>
                  <LiveMark state={runState} startedAt={startedAt} paused={paused} />
                </span>
              ) : phase === 'result' ? (
                <bdi dir="ltr" className="rmhcalc-readout__value" data-fresh={fresh ? '' : undefined}>
                  <span className="rmhcalc-readout__eq">=</span>
                  <span className="rmhcalc-readout__num">{value}</span>
                </bdi>
              ) : phase === 'no-answer' ? (
                <span className="rmhcalc-readout__flag" data-fresh={fresh ? '' : undefined}>
                  <CircleSlash className="rmhcalc-readout__glyph" aria-hidden="true" />
                  <span>{t('no-answer', { defaultValue: 'No answer' })}</span>
                  <span className="sr-only">{sentence}</span>
                </span>
              ) : phase === 'error' ? (
                <span className="rmhcalc-readout__flag">
                  <CircleAlert className="rmhcalc-readout__glyph" data-danger="" aria-hidden="true" />
                  <span>{t('not-computed', { defaultValue: 'Not computed' })}</span>
                  <span className="sr-only">{sentence}</span>
                </span>
              ) : null}
            </output>
            {leaving ? (
              <bdi
                dir="ltr"
                className="rmhcalc-readout__value rmhcalc-readout__leaving"
                aria-hidden="true"
                onAnimationEnd={onLeft}
              >
                <span className="rmhcalc-readout__eq">=</span>
                <span className="rmhcalc-readout__num">{leaving}</span>
              </bdi>
            ) : null}
            {phase === 'typing' ? (
              <span className="rmhcalc-readout__hint">
                {t('press-equals', { defaultValue: 'Press = to calculate' })}
              </span>
            ) : null}
            {phase === 'empty' ? (
              <div className="rmhcalc-readout__try">
                <span className="rmhcalc-readout__try-label rmhcalc-t-label" aria-hidden="true">
                  {t('examples', { defaultValue: 'Try' })}
                </span>
                <HorizontalScroller
                  aria-label={t('examples', { defaultValue: 'Try' })}
                  surface="none"
                  className="rmhcalc-readout__chips"
                >
                  {examples.map((ex) => (
                    <Button
                      key={ex}
                      size="sm"
                      variant="default"
                      className="rmhcalc-readout__chip"
                      onClick={() => onExample(ex)}
                    >
                      <span dir="auto">{ex}</span>
                    </Button>
                  ))}
                </HorizontalScroller>
              </div>
            ) : null}
          </div>
          {phase === 'result' && value ? (
            <IconButton
              className="rmhcalc-readout__copy"
              data-copied={copied ? '' : undefined}
              icon={copied ? Check : Copy}
              label={
                copied
                  ? t('answer-copied', { defaultValue: 'Copied' })
                  : t('copy-answer', { defaultValue: 'Copy answer' })
              }
              onClick={onCopy}
            />
          ) : phase === 'error' ? (
            <Button size="sm" variant="default" className="rmhcalc-readout__retry" onClick={onRetry}>
              {t('retry', { defaultValue: 'Try again' })}
            </Button>
          ) : null}
        </div>

        <div className="rmhcalc-readout__meta" data-fresh={fresh ? '' : undefined}>
          {phase === 'running' ? (
            // The phone's ticker: the newest row on the tape, its number first, set on its foot. The tape is the record.
            <p className="rmhcalc-readout__ticker rmhcalc-t-prose" aria-hidden="true">
              {ticker.n > 0 ? (
                <span className="rmhcalc-readout__ticker-n rmhcalc-t-label">{String(ticker.n).padStart(2, '0')}</span>
              ) : (
                <span />
              )}
              <span className="rmhcalc-readout__ticker-line">
                <span dir="auto">{ticker.text}</span>
              </span>
            </p>
          ) : sentence ? (
            <p className="rmhcalc-readout__sentence rmhcalc-t-prose" dir="auto" aria-hidden="true">
              {sentence}
            </p>
          ) : phase === 'result' ? (
            <>
              {exact ? (
                <p className="rmhcalc-readout__exact">
                  <span className="rmhcalc-t-label">
                    <Caps>{t('exact', { defaultValue: 'Exact' })}</Caps>
                  </span>
                  <span className="rmhcalc-readout__exact-value">
                    <MathEcho source={exact} fallback />
                  </span>
                </p>
              ) : null}
              {steps.length > 0 ? (
                <Button
                  variant="ghost"
                  className="rmhcalc-readout__steps-toggle"
                  aria-expanded={stepsOpen}
                  aria-controls={stepsId}
                  onClick={() => setStepsFor(stepsOpen ? null : resultKey)}
                >
                  {stepsOpen
                    ? t('steps-hide', { defaultValue: 'Hide steps' })
                    : t('steps-show', { defaultValue: 'Show steps' })}
                </Button>
              ) : null}
            </>
          ) : null}
        </div>
      </div>

      {steps.length > 0 ? (
        <ol
          id={stepsId}
          className="rmhcalc-readout__steps"
          aria-label={t('steps', { defaultValue: 'Steps' })}
          hidden={!stepsOpen}
          data-fresh={stepsFresh ? '' : undefined}
        >
          {steps.map((step, i) => (
            <li key={i} className="rmhcalc-readout__step" style={{ '--i': Math.min(i, 5) } as CSSProperties}>
              <span className="rmhcalc-readout__step-n rmhcalc-t-label" aria-hidden="true">
                {String(i + 1).padStart(2, '0')}
              </span>
              <p className="rmhcalc-readout__step-text rmhcalc-t-prose" dir="auto">
                {step}
              </p>
            </li>
          ))}
        </ol>
      ) : null}
    </Paper>
  );
}
