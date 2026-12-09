/**
 * ReasoningStream: the tape, a printing tape the model's working is written on as it computes (spec
 * docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md section 5.5).
 *
 * The reasoning is split into paragraphs at blank lines; each is a numbered row, and the newest ends in the write head
 * while the model writes. A new row lands under the wash and the sprocket margin feeds one pitch, so the tape moves a
 * few times a run, never per token. Two variants:
 *  - `strip` (default): a fixed block size showing the newest two lines until the reader opens it (the chevron), then
 *    up to half the window, scrolling inside.
 *  - `column`: the same strip below 1024px; from 1024px it stands full height beside the readout, with the `ledger`
 *    (the history) below a tear line, each its own scroller.
 *
 * Props stay compatible with the two every caller had: `text` and `active` alone give the right chip (the run state is
 * derived), and `runState` and `startedAt` add Stopped and the seconds.
 *
 * Not a live region: a token stream would flood a screen reader. The panel's `RunStatus` speaks the run's state once,
 * and the rows are plain list items a reader can walk.
 */
import { useId, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { ChevronDown } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { cn } from '@/lib/utils';
import { useStickToBottom } from '@/hooks/useStickToBottom';
import { IconButton } from '@/components/ui/icon-button';
import { LiveMark, deriveRunState, type RunState } from '@/components/rmhcalculator/LiveMark';
import { useCalcModel } from '@/components/rmhcalculator/model-context';
import { useOnScreen } from '@/components/rmhcalculator/useOnScreen';
import { Caps } from '@/components/rmhcalculator/Caps';

/** The reasoning as rows: paragraphs split at blank lines, empty ones dropped. The phone's ticker reads the last. */
export function toRows(text: string): string[] {
  return text
    .split(/\n[ \t]*\n/)
    .map((p) => p.trim())
    .filter(Boolean);
}

export function ReasoningStream({
  text,
  active,
  runState,
  startedAt,
  variant = 'strip',
  ledger,
  paused,
  className,
}: {
  /** Accumulated reasoning text so far. */
  text: string;
  /** True while the model is still streaming. */
  active: boolean;
  /** The run's state; derived from `text` and `active` when absent (which cannot say Stopped). */
  runState?: RunState;
  /** `performance.now()` when the run was sent, for the chip's seconds. */
  startedAt?: number | null;
  variant?: 'strip' | 'column';
  /** The history, drawn below a tear line in the column variant from 1024px. */
  ledger?: ReactNode;
  /** True while the tape's panel is hidden: the chip's clock holds. */
  paused?: boolean;
  className?: string;
}) {
  const { t } = useTranslation('c-rmhcalculator');
  const { model } = useCalcModel();
  const [open, setOpen] = useState(false);
  const sectionRef = useRef<HTMLElement>(null);
  const titleId = useId();
  const bodyId = useId();
  const ledgerId = useId();
  // `useStickToBottom`, not `scrollTop = scrollHeight` in an effect: reading `scrollHeight` forces a synchronous
  // layout on every new entry, and a reader scrolled up to an earlier line must not be pulled back down. See
  // docs/archive/2026/performance-audit-2026-08-12.md section 1.5.
  const { containerRef, contentRef } = useStickToBottom<HTMLDivElement, HTMLDivElement>();

  const state = runState ?? deriveRunState(text, active);
  const rows = useMemo(() => toRows(text), [text]);
  const writing = state === 'live' || (active && rows.length > 0);
  // The write head blinks while the model writes: it holds while the tape is scrolled out of view (spec 6.8).
  const onScreen = useOnScreen(sectionRef, writing);

  const sentence =
    model === 'chat'
      ? t('tape-chat', { defaultValue: 'Chat shows no reasoning. Its answer arrives in one piece.' })
      : t('tape-reasoner-idle', { defaultValue: 'Reasoner writes out its working as it computes.' });

  return (
    <section
      ref={sectionRef}
      className={cn('rmhcalc-tape', className)}
      data-variant={variant}
      data-open={open ? '' : undefined}
      data-offscreen={writing && !onScreen ? '' : undefined}
      aria-labelledby={titleId}
      // The sprocket margin's feed: one pitch per row (styles/base.css).
      style={{ '--tape-feed': rows.length } as CSSProperties}
    >
      <div className="rmhcalc-tape__head">
        <h2 id={titleId} className="rmhcalc-tape__title rmhcalc-t-label">
          <Caps>{t('reasoning-done', { defaultValue: 'Reasoning' })}</Caps>
        </h2>
        <LiveMark state={state} startedAt={startedAt} paused={paused} />
        <IconButton
          className="rmhcalc-tape__toggle"
          icon={ChevronDown}
          size="icon-sm"
          label={
            open
              ? t('tape-hide', { defaultValue: 'Hide reasoning' })
              : t('tape-show', { defaultValue: 'Show reasoning' })
          }
          aria-expanded={open}
          aria-controls={bodyId}
          onClick={() => setOpen((o) => !o)}
        />
      </div>
      <div className="rmhcalc-tape__body" id={bodyId}>
        <div ref={containerRef} className="rmhcalc-tape__scroll">
          <div ref={contentRef}>
            {rows.length > 0 ? (
              <ol className="rmhcalc-tape__rows">
                {rows.map((row, i) => (
                  <li
                    key={i}
                    className="rmhcalc-tape__row"
                    data-writing={writing && i === rows.length - 1 ? '' : undefined}
                  >
                    <span className="rmhcalc-tape__index rmhcalc-t-label" aria-hidden="true">
                      {String(i + 1).padStart(2, '0')}
                    </span>
                    <p className="rmhcalc-tape__text rmhcalc-t-prose" dir="auto">
                      {row}
                    </p>
                  </li>
                ))}
              </ol>
            ) : state === 'working' && model !== 'chat' ? null : (
              <p className="rmhcalc-tape__idle rmhcalc-t-prose">{sentence}</p>
            )}
          </div>
        </div>
      </div>
      {variant === 'column' && ledger !== undefined ? (
        <div className="rmhcalc-tape__ledger">
          <h2 id={ledgerId} className="rmhcalc-tape__tear rmhcalc-t-label">
            <Caps>{t('history', { defaultValue: 'History' })}</Caps>
          </h2>
          <div className="rmhcalc-tape__ledger-scroll" role="region" aria-labelledby={ledgerId}>
            {ledger}
          </div>
        </div>
      ) : null}
    </section>
  );
}
