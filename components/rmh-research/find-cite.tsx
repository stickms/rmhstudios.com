/**
 * "Cite these N": the papers on the page as citations in the chosen style, opened in place, with Copy; and the same
 * papers as a file for a reference manager. Made in the browser from the rows on screen, with no request.
 */
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { summaryToCiteRecord } from '@/lib/rmh-research/cite-record';
import { CITE_FORMATS, CITE_STYLES, exportCitations, formatCitation, type CiteFormat, type CiteStyle } from '@/lib/rmh-research/cite';
import type { WorkSummary } from '@/lib/rmh-research/scholar/types';
import { useFig } from './fig';
import { Act, Choice, Copy } from './paper/controls';

const NS = 'c-rmh-research';
const STYLE_NAMES: Record<CiteStyle, string> = { apa: 'APA', mla: 'MLA', chicago: 'Chicago', harvard: 'Harvard', vancouver: 'Vancouver' };
const FORMAT_NAMES: Record<CiteFormat, string> = { bibtex: 'BibTeX', ris: 'RIS', 'csl-json': 'CSL-JSON' };

/** Hands a text to the browser as a file. */
function saveText(text: string, name: string, mime: string): void {
  const url = URL.createObjectURL(new Blob([text], { type: `${mime};charset=utf-8` }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function CiteThese({ works }: { works: readonly WorkSummary[] }) {
  const { t } = useTranslation(NS);
  const fig = useFig();
  const id = useId();
  const [open, setOpen] = useState(false);
  const [style, setStyle] = useState<CiteStyle>('apa');
  const [said, setSaid] = useState('');
  const citable = works.filter((w) => w.title);
  if (!citable.length) return null;
  const records = citable.map(summaryToCiteRecord);
  const lines = open ? records.map((r) => formatCitation(r, style)) : [];
  const download = (format: CiteFormat) => {
    const file = exportCitations(records, format);
    const name = `rmh-research-results.${file.ext}`;
    saveText(file.text, name, file.mime);
    setSaid(t('rr-cite-saved', { defaultValue: 'Saved {{name}}.', name }));
  };
  return (
    <div className="pp-sr-cite">
      <Act onClick={() => setOpen((o) => !o)} aria-expanded={open} aria-controls={id}>
        {t('rr-ct-title', { defaultValue: 'Cite these {{n}}', n: fig(citable.length) })}
      </Act>
      <div id={id} hidden={!open} className="pp-sr-cite-body">
        {open ? (
          <>
            <Choice
              label={t('pp-sr-cite-style', { defaultValue: 'Style' })}
              value={style}
              onChange={(v) => setStyle(v)}
              options={CITE_STYLES.map((s) => ({ value: s, label: STYLE_NAMES[s] }))}
            />
            <ol className="pp-sr-cite-list">
              {lines.map((line, i) => (
                <li key={citable[i]?.id || i}>
                  <bdi dir="auto">{line}</bdi>
                </li>
              ))}
            </ol>
            <div className="pp-sr-cite-acts">
              <Copy text={lines.join('\n\n')} what={t('pp-sr-cite-what', { defaultValue: 'the citations' })} />
              {CITE_FORMATS.map((f) => (
                <Act key={f} onClick={() => download(f)}>
                  {FORMAT_NAMES[f]}
                </Act>
              ))}
            </div>
            <p className="pp-sr-note" role="status" aria-live="polite">
              {said}
            </p>
          </>
        ) : null}
      </div>
    </div>
  );
}
