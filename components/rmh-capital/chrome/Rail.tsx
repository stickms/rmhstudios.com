/**
 * The x-axis along the foot of every page, glass over the tape (`rc-glass rc-glass--bar`): the axis label at the
 * inline start, the minimap (chrome/Minimap.tsx: the whole page to scale with the part on screen as a glass window you
 * can drag), and the stop count with Back and Forward at the inline end. Above the axis, the marker at `--rc-mark`
 * with the readout of the value under it in a glass flag. While a stack is pinned (`.rc-tape[data-rc-pinned]`) the
 * axis reads y, in the marker's colour, with the stack's label (`data-rc-ylabel`, written by useTape).
 *
 * The rail takes the ground under the middle of the screen (`data-rc-ground`, written by useTape, first set by the
 * server): paper, or deep once a deep ground fills half the screen; the top bar follows it.
 *
 * The readout and the count are a visual echo of headings already in the page, so they are `aria-hidden`; `useTape`
 * rewrites their text (and the buttons' `aria-disabled`) on scroll. Server HTML carries the first values. The
 * minimap is the rail's one slider for assistive tech.
 */
import { useRef } from 'react';
import type { RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { useGlass } from '../glass/useGlass';
import type { TapeControls } from '../tape/useTape';
import { Minimap } from './Minimap';

export interface RailProps {
  label: string;
  readout: string;
  count: string;
  onBack: () => void;
  onForward: () => void;
  /** The tape's controls, for the minimap. Without them the minimap is left out. */
  controls?: RefObject<TapeControls | null>;
  /** The ground the rail starts on (the server's guess; useTape keeps it true from then on). */
  ground?: 'paper' | 'deep';
}

function Chevron({ back }: { back?: boolean }) {
  return (
    <svg className="rc-rail-icon" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      <path d={back ? 'M10 3 5 8l5 5' : 'M6 3l5 5-5 5'} fill="none" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  );
}

export function Rail({ label, readout, count, onBack, onForward, controls, ground = 'paper' }: RailProps) {
  const { t } = useTranslation('c-rmh-capital');
  const rail = useRef<HTMLDivElement>(null);
  const flag = useRef<HTMLSpanElement>(null);
  const back = useRef<HTMLButtonElement>(null);
  const fwd = useRef<HTMLButtonElement>(null);
  useGlass(rail, 'bar-bottom');
  useGlass(flag, 'flag');
  useGlass(back, 'control');
  useGlass(fwd, 'control');
  return (
    <div
      ref={rail}
      className="rc-rail rc-glass rc-glass--bar"
      role="group"
      aria-label={t('ax-chrome-rail-label', { defaultValue: 'Page position' })}
      data-rc-ground={ground}
    >
      <p className="rc-rail-axis rc-t-axis">
        <span className="rc-rail-x" aria-hidden="true">
          x
        </span>
        <span className="rc-rail-label">{label}</span>
        <span className="rc-rail-ywrap" aria-hidden="true">
          <span className="rc-rail-y">y</span>
          <span className="rc-rail-ylabel" data-rc-ylabel="" />
        </span>
      </p>
      {controls ? <Minimap controls={controls} /> : <span className="rc-mm-room" aria-hidden="true" />}
      <div className="rc-rail-mark" data-rc-mark="" aria-hidden="true">
        <span ref={flag} className="rc-rail-flag rc-glass rc-t-axis" data-rc-readout="">
          {readout}
        </span>
      </div>
      <div className="rc-rail-nav">
        <span className="rc-rail-count rc-t-axis" data-rc-count="" aria-hidden="true">
          {count}
        </span>
        <button
          ref={back}
          type="button"
          className="rc-rail-btn rc-glass rc-glass--round"
          data-rc-back=""
          aria-disabled="true"
          aria-label={t('ax-chrome-rail-back', { defaultValue: 'Back' })}
          onClick={onBack}
        >
          <Chevron back />
        </button>
        <button
          ref={fwd}
          type="button"
          className="rc-rail-btn rc-glass rc-glass--round"
          data-rc-forward=""
          aria-disabled="false"
          aria-label={t('ax-chrome-rail-forward', { defaultValue: 'Forward' })}
          onClick={onForward}
        >
          <Chevron />
        </button>
      </div>
    </div>
  );
}
