/**
 * The reader's head: the one strip that stays on screen (plan 5.12). It is the only sticky part of the microsite
 * besides the folded corner, it clears `--rr-top` (the iOS bars), and it is hidden for the leg of a trip (reader.css).
 * In it, in order: the paper's title on one line (once the placard has scrolled away), the page field, Contents,
 * Find, Smaller and Larger, Download, then what the page adds at the end (Cite and Keep). Below 861px the strip holds
 * the page field and "Tools", which opens the rest as a block under it, in flow. Find and Contents open under the
 * strip too, in flow, so nothing floats over the pages.
 *
 * The strip's measured height is written on the reader as `--pp-head-h`, so a page scrolled to clears the strip.
 */
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Act } from '../paper/controls';
import { formatFigure } from '../paper/figures';

const NS = 'c-rmh-research';

/** The page field: "Page 3 of 18", a number you can type a page into. */
function PageField({ page, total, onGo }: { page: number; total: number; onGo: (n: number) => void }) {
  const { t, i18n } = useTranslation(NS);
  const id = useId();
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <form
      className="rd-pager"
      onSubmit={(e) => {
        e.preventDefault();
        const n = Number.parseInt(draft ?? '', 10);
        if (Number.isFinite(n)) onGo(Math.min(Math.max(1, n), total));
        setDraft(null);
      }}
    >
      <label className="rd-pager-k" htmlFor={id}>
        {t('rr-rd-page-field', { defaultValue: 'Page' })}
      </label>
      <input
        id={id}
        className="rd-pager-input"
        inputMode="numeric"
        autoComplete="off"
        value={draft ?? String(page)}
        onChange={(e) => setDraft(e.target.value.replace(/[^\d]/g, '').slice(0, 5))}
        onFocus={(e) => e.target.select()}
        onBlur={() => setDraft(null)}
        size={Math.max(2, String(total).length)}
      />
      <span className="rd-pager-total">
        {t('rr-rd-page-of', { defaultValue: 'of' })} {total ? formatFigure(total, i18n.language) : ''}
      </span>
    </form>
  );
}

export interface ReaderToolsProps {
  /** The paper's title as a link, or the file's name. Drawn once the placard has gone up out of sight. */
  lead: ReactNode;
  /** More acts at the end of the strip: Cite and Keep for a paper, Open another for a file. */
  trail?: ReactNode;
  page: number;
  total: number;
  onGo: (n: number) => void;
  contents: { open: boolean; toggle: () => void; controls: string };
  find: { open: boolean; toggle: () => void; controls: string };
  zoom: { pct: string; fit: boolean; canLess: boolean; canMore: boolean; less: () => void; more: () => void; reset: () => void };
  download?: { href: string; name: string } | null;
  /** True once the placard is out of view: then the title shows in the strip. */
  past: boolean;
  /** The find row and the contents block, drawn under the strip's line. */
  children?: ReactNode;
}

export default function ReaderTools({ lead, trail, page, total, onGo, contents, find, zoom, download, past, children }: ReaderToolsProps) {
  const { t } = useTranslation(NS);
  const ref = useRef<HTMLDivElement>(null);
  const [more, setMore] = useState(false);
  const moreId = useId();

  // The strip's height, for what scrolls under it: written on the reader (the strip's parent), once per change.
  useEffect(() => {
    const el = ref.current;
    const host = el?.parentElement;
    if (!el || !host) return;
    const write = () => host.style.setProperty('--pp-head-h', `${Math.ceil(el.getBoundingClientRect().height)}px`);
    write();
    const ro = new ResizeObserver(write);
    ro.observe(el);
    return () => {
      ro.disconnect();
      host.style.removeProperty('--pp-head-h');
    };
  }, []);

  return (
    <div className="rd-tools" ref={ref} role="group" aria-label={t('rr-rd-tools', { defaultValue: 'Reader tools' })}>
      <div className="rd-tools-row">
        <div className="rd-tools-lead" data-past={past ? '' : undefined}>
          {lead}
        </div>
        <PageField page={page} total={total} onGo={onGo} />
        <Act
          className="rd-tools-toggle"
          onClick={() => setMore((m) => !m)}
          aria-expanded={more}
          aria-controls={moreId}
        >
          {t('pp-rd-tools', { defaultValue: 'Tools' })}
        </Act>
        <div className="rd-tools-more" id={moreId} data-open={more ? '' : undefined}>
          <Act onClick={contents.toggle} aria-expanded={contents.open} aria-controls={contents.controls}>
            {t('rr-rd-contents', { defaultValue: 'Contents' })}
          </Act>
          <Act onClick={find.toggle} aria-expanded={find.open} aria-controls={find.controls}>
            {t('rr-rdk-find', { defaultValue: 'Find' })}
          </Act>
          <Act onClick={zoom.less} disabled={!zoom.canLess}>
            {t('pp-rd-smaller', { defaultValue: 'Smaller' })}
          </Act>
          <Act
            className="rd-zoom-level"
            onClick={zoom.reset}
            aria-label={t('pp-rd-zoom-fit', { defaultValue: 'Zoom {{pct}}, fit the page to the width', pct: zoom.pct })}
            aria-current={zoom.fit ? 'true' : undefined}
          >
            {zoom.pct}
          </Act>
          <Act onClick={zoom.more} disabled={!zoom.canMore}>
            {t('pp-rd-larger', { defaultValue: 'Larger' })}
          </Act>
          {download ? (
            <a className="pp-act" href={download.href} download={download.name}>
              {t('rr-rdk-download', { defaultValue: 'Download' })}
            </a>
          ) : null}
          {trail}
        </div>
      </div>
      {children}
    </div>
  );
}
