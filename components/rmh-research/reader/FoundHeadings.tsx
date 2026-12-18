/**
 * For a PDF that carries no table of contents: "Find headings in the text" reads the pages on this device and lists
 * the headings its layout shows (PR3, F1), as the same list as an outline. Open to everyone: it is navigation,
 * computed in a worker from the text the reader already has.
 */
import { useTranslation } from 'react-i18next';
import { Act } from '../paper/controls';
import { formatFigure } from '../paper/figures';
import Contents from './Contents';
import type { PassagesState } from './usePassages';

export default function FoundHeadings({
  state,
  onStart,
  onStop,
  page,
  onGo,
}: {
  state: PassagesState;
  onStart: () => void;
  onStop: () => void;
  page: number;
  onGo: (n: number) => void;
}) {
  const { t, i18n } = useTranslation('c-rmh-research');
  if (state.kind === 'idle') {
    return (
      <div className="rd-found">
        <Act onClick={onStart}>{t('rr-fh-find', { defaultValue: 'Find headings in the text' })}</Act>
      </div>
    );
  }
  if (state.kind === 'reading' || state.kind === 'ranking') {
    return (
      <div className="rd-found" role="status">
        <p className="rd-found-note">
          {state.kind === 'reading'
            ? t('rr-ps-reading', {
                defaultValue: 'Reading page {{n}} of {{total}}',
                n: formatFigure(state.done, i18n.language),
                total: formatFigure(state.total, i18n.language),
              })
            : t('rr-fh-sorting', { defaultValue: 'Looking for headings' })}
        </p>
        <Act onClick={onStop}>{t('rr-ps-stop', { defaultValue: 'Stop' })}</Act>
      </div>
    );
  }
  if (state.kind === 'failed') {
    return (
      <div className="rd-found" role="alert">
        <p className="rd-found-note">{t('rr-fh-failed', { defaultValue: 'The headings could not be found.' })}</p>
        <Act onClick={onStart}>{t('rr-retry', { defaultValue: 'Try again' })}</Act>
      </div>
    );
  }
  const { report } = state;
  if (report.status === 'no-text') {
    return <p className="rd-found-note">{t('rr-ps-no-text', { defaultValue: 'This PDF has no text layer. It may be a scanned image.' })}</p>;
  }
  if (!report.headings.length) {
    return <p className="rd-found-note">{t('rr-fh-none', { defaultValue: 'No headings were found in the text.' })}</p>;
  }
  return (
    <div className="rd-found">
      <p className="rd-found-h">{t('rr-fh-found', { defaultValue: 'Headings found in the text' })}</p>
      <Contents outline={report.headings.map((h) => ({ title: h.text, page: h.page, depth: h.level - 1 }))} page={page} onGo={onGo} />
    </div>
  );
}
