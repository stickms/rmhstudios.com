/** The reader's Contents: the PDF's own outline, or the headings found in its text, as a list under the strip. */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { formatFigure } from '../paper/figures';
import { Loading } from '../paper/lists';
import type { OutlineEntry } from './pdfjs';

/** The outline as a list: deeper headings sit further in. The heading the reader is under is marked by weight, an
 *  underline and `aria-current`, never colour alone. */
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
  if (outline === null) return <Loading lines={3} />;
  if (!outline.length) {
    return (
      <>
        <p className="rd-contents-none">{t('rr-rd-no-outline', { defaultValue: 'This PDF carries no table of contents.' })}</p>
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
          <button type="button" className="rd-contents-item" onClick={() => onGo(o.page)} aria-current={i === here ? 'location' : undefined}>
            <bdi dir="auto" className="rd-contents-title">
              {o.title}
            </bdi>
            <span className="rd-contents-page">{t('rr-rd-page-n', { defaultValue: 'p. {{n}}', n: formatFigure(o.page, i18n.language) })}</span>
          </button>
        </li>
      ))}
    </ol>
  );
}
