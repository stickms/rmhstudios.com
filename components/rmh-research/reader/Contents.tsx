/** The reader's Contents: the PDF's own outline, or the headings found in its text, drawn as a tree. */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { formatFigure } from '../notation';
import type { OutlineEntry } from './pdfjs';

/** The outline as a tree: each heading a branch off the trunk, deeper headings further in. The heading the reader is
 *  under is marked by weight, a heavier branch and `aria-current`, never colour alone. */
export default function Contents({
  outline,
  page,
  onGo,
  fallback,
}: {
  outline: OutlineEntry[] | null;
  page: number;
  onGo: (n: number) => void;
  /** what follows "no table of contents": the headings finder */
  fallback?: ReactNode;
}) {
  const { t, i18n } = useTranslation('c-rmh-research');
  if (outline === null) return <span className="rr-skel" style={{ width: '70%' }} />;
  if (!outline.length) {
    return (
      <>
        <p className="rr-mute rd-contents-none">{t('rr-rd-no-outline', { defaultValue: 'This PDF carries no table of contents.' })}</p>
        {fallback}
      </>
    );
  }
  // The heading the reader is under: the last one that starts on or before the current page.
  let here = -1;
  outline.forEach((o, i) => {
    if (o.page <= page) here = i;
  });
  return (
    <ol className="rd-contents">
      {outline.map((o, i) => (
        <li key={`${o.page}-${i}`} data-depth={Math.min(o.depth, 2)}>
          <button type="button" onClick={() => onGo(o.page)} aria-current={i === here ? 'location' : undefined}>
            <span className="rd-contents-title rr-src">{o.title}</span>
            <span className="rd-contents-page rr-num">{t('rr-rd-page-n', { defaultValue: 'p. {{n}}', n: formatFigure(o.page, i18n.language) })}</span>
          </button>
        </li>
      ))}
    </ol>
  );
}
