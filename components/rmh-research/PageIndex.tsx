/**
 * The index of this page, and the citations of it. Both read the twenty rows on screen, nothing more.
 *
 * Index: the authors, venues and fields that occur two or more times among the visible results, each with its
 * locators, the result numbers as links ("Doudna, J. A. 3, 7, 12"). It is worked out by RMH from these rows, so it is
 * in the stroke-alone hand with the therefore sign. Cite these: BibTeX, RIS or CSL-JSON of the visible page, built in
 * the browser by `cite.ts` with no request.
 */
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { summaryToCiteRecord } from '@/lib/rmh-research/cite-record';
import { CITE_FORMATS, exportCitations, initials, splitName, type CiteFormat } from '@/lib/rmh-research/cite';
import type { FieldRef, WorkSummary } from '@/lib/rmh-research/scholar/types';
import { saveTextFile } from './CitePanel';
import { DownloadIcon } from './icons';
import { useFieldNames } from './labels';
import { formatFigure, Therefore } from './notation';

interface Entry {
  key: string;
  label: string;
  at: number[];
}

/** "Doudna, J. A." from a byline name, or the name as it came when it does not split. */
function indexName(name: string): string {
  const parts = splitName(name);
  if (parts.literal !== undefined || !parts.family) return name.trim();
  const given = parts.given ? initials(parts.given) : '';
  return given ? `${parts.family}, ${given}` : parts.family;
}

/** What occurs at least twice, most often first, then alphabetically; at most `cap`. */
function repeated(map: Map<string, Entry>, cap: number, locale: string): Entry[] {
  return [...map.values()]
    .filter((e) => e.at.length >= 2)
    .sort((x, y) => y.at.length - x.at.length || x.label.localeCompare(y.label, locale))
    .slice(0, cap);
}

/** The groups of the index for rows numbered from `start`. Exported for the tests. */
export function indexOf(works: readonly WorkSummary[], start: number, fieldName: (f: FieldRef) => string, locale = 'en') {
  const authors = new Map<string, Entry>();
  const venues = new Map<string, Entry>();
  const fields = new Map<string, Entry>();
  const note = (map: Map<string, Entry>, key: string, label: string, at: number) => {
    const e = map.get(key) ?? { key, label, at: [] };
    if (!e.at.includes(at)) e.at.push(at);
    map.set(key, e);
  };
  works.forEach((w, i) => {
    const n = start + i;
    for (const a of w.authors) {
      const key = a.id ?? a.name.toLowerCase();
      if (key) note(authors, key, indexName(a.name), n);
    }
    if (w.venue) note(venues, w.venue.trim().toLowerCase(), w.venue.trim(), n);
    if (w.field) note(fields, String(w.field.id), fieldName(w.field) || w.field.name, n);
  });
  return { authors: repeated(authors, 8, locale), venues: repeated(venues, 6, locale), fields: repeated(fields, 6, locale) };
}

export function PageIndex({ works, start }: { works: readonly WorkSummary[]; start: number }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  const id = useId();
  const fig = (n: number) => formatFigure(n, i18n.language);
  const groups = indexOf(works, start, (f) => names.field(f), i18n.language);
  const sections = [
    { key: 'authors', title: t('rr-pi-authors', { defaultValue: 'Authors' }), entries: groups.authors },
    { key: 'venues', title: t('rr-pi-venues', { defaultValue: 'Venues' }), entries: groups.venues },
    { key: 'fields', title: t('rr-pi-fields', { defaultValue: 'Fields' }), entries: groups.fields },
  ].filter((s) => s.entries.length > 0);
  if (!sections.length) return null;
  return (
    <section className="sr-pi" aria-labelledby={`${id}-h`}>
      <h2 id={`${id}-h`} className="sr-pi-h">
        {t('rr-pi-title', { defaultValue: 'Index of this page' })}
      </h2>
      <p className="sr-pi-by rr-hand-worked">
        <Therefore silent />
        {t('rr-pi-by', { defaultValue: 'Worked out by RMH from these results.' })}
      </p>
      {sections.map((s) => (
        <div key={s.key} className="sr-pi-group">
          <h3>{s.title}</h3>
          <ul>
            {s.entries.map((e) => (
              <li key={e.key}>
                <bdi dir="auto" className="sr-pi-name">
                  {e.label}
                </bdi>{' '}
                <span className="sr-pi-at">
                  {e.at.map((n) => (
                    <a key={n} href={`#rr-r-${n}`} className="rr-num" aria-label={t('rr-pi-locator', { defaultValue: 'Result {{n}}', n: fig(n) })}>
                      {fig(n)}
                    </a>
                  ))}
                </span>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </section>
  );
}

const FORMAT_NAMES: Record<CiteFormat, string> = { bibtex: 'BibTeX', ris: 'RIS', 'csl-json': 'CSL-JSON' };

/** BibTeX, RIS or CSL-JSON of the rows on this page, made in the browser. */
export function CiteThese({ works }: { works: readonly WorkSummary[] }) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const id = useId();
  const [said, setSaid] = useState('');
  const citable = works.filter((w) => w.title);
  if (!citable.length) return null;
  const download = (format: CiteFormat) => {
    const file = exportCitations(citable.map(summaryToCiteRecord), format);
    const name = `rmh-research-results.${file.ext}`;
    saveTextFile(file.text, name, file.mime);
    setSaid(t('rr-cite-saved', { defaultValue: 'Saved {{name}}.', name }));
  };
  return (
    <section className="sr-ct" aria-labelledby={`${id}-h`}>
      <h2 id={`${id}-h`} className="sr-ct-h">
        {t('rr-ct-title', { defaultValue: 'Cite these {{n}}', n: formatFigure(citable.length, i18n.language) })}
      </h2>
      <div className="sr-ct-acts" role="group" aria-label={t('rr-cite-files', { defaultValue: 'Download for a reference manager' })}>
        {CITE_FORMATS.map((f) => (
          <button key={f} type="button" className="rr-btn rr-btn--sm" onClick={() => download(f)}>
            <DownloadIcon />
            {FORMAT_NAMES[f]}
          </button>
        ))}
      </div>
      <p className="rr-status" aria-live="polite">
        {said}
      </p>
    </section>
  );
}
