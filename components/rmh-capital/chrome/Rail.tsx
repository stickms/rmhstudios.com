/**
 * The x-axis along the foot of every page: the axis label at the inline start, the marker at `--rc-mark` with the
 * readout of the value under it, and Back/Forward with the stop count at the inline end.
 *
 * The readout and the count are a visual echo of headings already in the page, so they are `aria-hidden`; `useTape`
 * rewrites their text (and the buttons' `aria-disabled`) on scroll. Server HTML carries the first values.
 */
import { useTranslation } from 'react-i18next';

export interface RailProps {
  label: string;
  readout: string;
  count: string;
  onBack: () => void;
  onForward: () => void;
}

function Chevron({ back }: { back?: boolean }) {
  return (
    <svg className="rc-rail-icon" viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      <path d={back ? 'M10 3 5 8l5 5' : 'M6 3l5 5-5 5'} fill="none" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  );
}

export function Rail({ label, readout, count, onBack, onForward }: RailProps) {
  const { t } = useTranslation('c-rmh-capital');
  return (
    <div className="rc-rail" role="group" aria-label={t('ax-chrome-rail-label', { defaultValue: 'Page position' })}>
      <p className="rc-rail-axis rc-t-axis">
        <span className="rc-rail-x" aria-hidden="true">
          x
        </span>
        <span className="rc-rail-label">{label}</span>
      </p>
      <div className="rc-rail-mark" data-rc-mark="" aria-hidden="true">
        <span className="rc-rail-flag rc-t-axis" data-rc-readout="">
          {readout}
        </span>
      </div>
      <div className="rc-rail-nav">
        <span className="rc-rail-count rc-t-axis" data-rc-count="" aria-hidden="true">
          {count}
        </span>
        <button
          type="button"
          className="rc-rail-btn"
          data-rc-back=""
          aria-disabled="true"
          aria-label={t('ax-chrome-rail-back', { defaultValue: 'Back' })}
          onClick={onBack}
        >
          <Chevron back />
        </button>
        <button
          type="button"
          className="rc-rail-btn"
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
