/**
 * The head, the corner and the foot of a held sheet (Layout.tsx, room.css). Every Research page but home is a sheet
 * of paper in the room; the room has no bar and no footer, so what those carried is written on the sheet itself.
 *
 *  - The head: the way back to the room, the section the page falls in, and Search, which opens the find sheet
 *    ("/" opens it too, from anywhere that is not a text field). A page in the Search section shows one word, Search.
 *  - The corner: the sheet's folded corner stays with the reader down the page and leads back to the room.
 *  - The foot: a colophon. The six sections, Light, Motion and the account, the sources and the notices their terms
 *    ask for, the pages to read, the notation and the faces, and what this page cost this browser, as measured.
 */
import { useCallback, useEffect, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { SOURCE_IDS, SOURCES } from '@/lib/rmh-research/scholar/sources';
import { Account, FindSheet, Prefs, useSections } from './chrome';
import { kilobytes, usePageCost } from './colophon';
import { CloseIcon } from './icons';
import { formatFigure } from './notation';
import { SECTION_OF, type PageKey } from './page-keys';
import { RequiredCredits } from './SourceCredits';

const NS = 'c-rmh-research';

/** The sheet's head. `page` is the page key; the head names the section it falls in. */
export function SheetHead({ page }: { page: PageKey }) {
  const { t } = useTranslation(NS);
  const sections = useSections();
  const current = sections.find((s) => s.id === SECTION_OF[page]);
  const [find, setFind] = useState(false);
  const closeFind = useCallback(() => setFind(false), []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== '/' || e.metaKey || e.ctrlKey || e.altKey) return;
      const el = e.target as HTMLElement | null;
      if (el && (el.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName))) return;
      e.preventDefault();
      setFind(true);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  return (
    <header className="rr-paper-head" data-rr-noprint="">
      <Link to="/rmh-research" className="rr-paper-close" aria-label={t('rr-sheet-back', { defaultValue: 'Back to the room' })}>
        <CloseIcon />
      </Link>
      {current && current.id !== 'search' ? (
        <Link to={current.to} className="rr-word rr-paper-section">
          {current.label}
        </Link>
      ) : null}
      <button type="button" className="rr-word rr-paper-find" onClick={() => setFind(true)} aria-haspopup="dialog">
        {t('rr-nav-search', { defaultValue: 'Search' })}
      </button>
      {find ? <FindSheet onClose={closeFind} /> : null}
    </header>
  );
}

/** The folded corner: a second way back to the room, which stays in reach down a long page. */
export function SheetCorner() {
  const { t } = useTranslation(NS);
  return (
    <Link to="/rmh-research" className="rr-paper-tab" data-rr-noprint="">
      <span className="rr-vh">{t('rr-sheet-back', { defaultValue: 'Back to the room' })}</span>
    </Link>
  );
}

/** The sheet's foot. `page` is the page key; the foot marks the section it falls in. */
export function SheetFoot({ page }: { page?: PageKey }) {
  const { t, i18n } = useTranslation(NS);
  const sections = useSections();
  const current = page ? SECTION_OF[page] : undefined;
  const cost = usePageCost();
  const n = (v: number) => formatFigure(v, i18n.language);
  return (
    <footer className="rr-paper-foot" data-rr-noprint="">
      <div className="rr-paper-ways">
        <nav className="rr-paper-nav" aria-label={t('rr-sections', { defaultValue: 'Sections' })}>
          {sections.map((s) => (
            <Link key={s.id} to={s.to} className="rr-word" aria-current={current === s.id ? 'page' : undefined}>
              {s.label}
            </Link>
          ))}
        </nav>
        <div className="rr-paper-own">
          <Prefs />
          <Account />
        </div>
      </div>
      <div className="rr-paper-cols">
        <section aria-labelledby="rr-colo-h-sources">
          <h2 id="rr-colo-h-sources">{t('rr-foot-sources', { defaultValue: 'Sources' })}</h2>
          <ul className="rr-paper-sources">
            {SOURCE_IDS.map((id) => (
              <li key={id}>
                <a href={SOURCES[id].home} rel="noopener" target="_blank">
                  {SOURCES[id].name}
                </a>
              </li>
            ))}
            <li>
              <Link to="/rmh-research/sources">{t('rr-foot-about-sources', { defaultValue: 'About the sources' })}</Link>
            </li>
          </ul>
        </section>
        <section aria-labelledby="rr-colo-h-read">
          <h2 id="rr-colo-h-read">{t('rr-foot-read', { defaultValue: 'Read' })}</h2>
          <ul>
            <li>
              <Link to="/rmh-research/psychology">{t('rr-nav-psychology', { defaultValue: 'Psychology' })}</Link>
            </li>
            <li>
              <Link to="/rmh-research/reports/feature-leak">{t('rr-foot-leak', { defaultValue: 'The feature leak' })}</Link>
            </li>
            <li>
              <Link to="/rmh-research/reports/optimization">{t('rr-foot-speed', { defaultValue: 'Speed and optimization' })}</Link>
            </li>
          </ul>
        </section>
        <section aria-labelledby="rr-colo-h-page">
          <h2 id="rr-colo-h-page">{t('rr-colo-page-h', { defaultValue: 'This page' })}</h2>
          {cost ? (
            <dl className="rr-paper-cost">
              <div>
                <dt>{t('rr-colo-requests', { defaultValue: 'requests' })}</dt>
                <dd>{n(cost.requests)}</dd>
              </div>
              <div>
                <dt>{t('rr-colo-network', { defaultValue: 'over the network' })}</dt>
                <dd>{t('rr-colo-kb', { defaultValue: '{{kb}} KB', kb: n(kilobytes(cost.bytes)) })}</dd>
              </div>
              <div>
                <dt>{t('rr-colo-fonts', { defaultValue: 'font files' })}</dt>
                <dd>
                  {t('rr-colo-fonts-v', {
                    defaultValue: '{{n}} ({{kb}} KB)',
                    n: n(cost.fonts),
                    kb: n(kilobytes(cost.fontBytes)),
                  })}
                </dd>
              </div>
              <div>
                <dt>{t('rr-colo-images', { defaultValue: 'images' })}</dt>
                <dd>{n(cost.images)}</dd>
              </div>
            </dl>
          ) : null}
          <p>{t('rr-colo-loop', { defaultValue: 'No frame loop at rest.' })}</p>
        </section>
      </div>
      <div className="rr-paper-lines">
        <p>
          {t('rr-colo-notation', {
            defaultValue:
              'After Gottlob Frege, Begriffsschrift (1879). A bar marks what a source states, a stroke carries the content, a branch hangs a condition and a tick means not.',
          })}
        </p>
        <p>
          {t('rr-colo-faces', {
            defaultValue: 'Literata, the Computer Modern faces from KaTeX and Noto Naskh Arabic, each under the SIL Open Font License.',
          })}
        </p>
        <p>
          <Link to="/rmh-research/credits">{t('rr-foot-credits-link', { defaultValue: 'Credits for the plates, faces and code' })}</Link>
        </p>
      </div>
      <div className="rr-paper-small">
        <div className="rr-paper-credits">
          <p>
            {t('rr-foot-data-2', {
              defaultValue: 'Paper and researcher data from OpenAlex, Crossref, PubMed, Europe PMC, arXiv, DataCite, OpenCitations, ROR and Wikidata.',
            })}
          </p>
          {/* NCBI's notice and arXiv's sentence: the foot is on every held sheet, so both hold on every page. */}
          <RequiredCredits ncbi arxiv />
        </div>
        <span>
          <a href="/">{t('rr-foot-home', { defaultValue: 'RMH Studios home' })}</a>
          <span aria-hidden="true"> · </span>
          <a href="/ventures">{t('rr-foot-ventures', { defaultValue: 'Ventures' })}</a>
        </span>
        <span>© RMH Studios</span>
      </div>
    </footer>
  );
}
