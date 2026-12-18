/**
 * Cite this paper: the five styles a reader is most often asked for, one at a time, with a Copy act, and the
 * three files reference managers read (BibTeX, RIS, CSL-JSON). Everything is built in the browser from the paper's
 * citation record (`lib/rmh-research/cite.ts`), so it works signed out and costs no request.
 */
import { useEffect, useId, useState, type CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { readString, writeString } from '@/lib/core/persist';
import type { CiteRecord } from '@/lib/rmh-research/cite-record';
import { CITE_FORMATS, CITE_STYLES, citationParts, exportCitations, formatCitation, type CiteFormat, type CiteStyle } from '@/lib/rmh-research/cite';
import { Act, Choice, Copy } from './paper/controls';

const STYLE_KEY = 'rr-cite-style';

const STYLE_NAMES: Record<CiteStyle, string> = {
  apa: 'APA',
  mla: 'MLA',
  chicago: 'Chicago',
  harvard: 'Harvard',
  vancouver: 'Vancouver',
};

const FORMAT_NAMES: Record<CiteFormat, string> = {
  bibtex: 'BibTeX',
  ris: 'RIS',
  'csl-json': 'CSL-JSON',
};

function fileStem(rec: CiteRecord): string {
  return rec.id.replace(/[^A-Za-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'citation';
}

/** Saves text as a file, with no request: a Blob link clicked once, then let go. */
export function saveTextFile(text: string, name: string, mime: string): void {
  const url = URL.createObjectURL(new Blob([text], { type: `${mime};charset=utf-8` }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** The citation itself: the paper's shade behind it, 16px of padding, in the body size. Inline, so any page that mounts the panel has it. */
const CITATION: CSSProperties = {
  padding: 16,
  background: 'var(--pp-shade)',
  color: 'var(--pp-ink)',
  font: 'var(--pp-t-body)',
  overflowWrap: 'anywhere',
  maxInlineSize: 'var(--pp-measure)',
};
const GRID: CSSProperties = { display: 'grid', rowGap: 12, minInlineSize: 0 };
const ROW: CSSProperties = { display: 'flex', flexWrap: 'wrap', alignItems: 'center', columnGap: 28 };

/**
 * `bare` leaves out the panel's own heading and wrapper, for a page that sets it inside a part (the paper page's
 * "Cite" part, which the Cite act moves the reader to). Otherwise the panel names itself with a heading at
 * `headingLevel`. `address` is kept for callers that pass it: it is the panel's id.
 */
export function CitePanel({ rec, headingLevel = 2, address, bare = false }: { rec: CiteRecord; headingLevel?: 2 | 3; address?: string; bare?: boolean }) {
  const { t } = useTranslation('c-rmh-research');
  const name = useId();
  const [style, setStyle] = useState<CiteStyle>('apa');
  const [said, setSaid] = useState('');
  const H = headingLevel === 2 ? 'h2' : 'h3';

  useEffect(() => {
    const stored = readString(STYLE_KEY);
    if (stored && (CITE_STYLES as readonly string[]).includes(stored)) setStyle(stored as CiteStyle);
  }, []);

  const pick = (s: CiteStyle) => {
    setStyle(s);
    writeString(STYLE_KEY, s);
    setSaid('');
  };

  const download = (format: CiteFormat) => {
    const file = exportCitations([rec], format);
    saveTextFile(file.text, `${fileStem(rec)}.${file.ext}`, file.mime);
    setSaid(t('rr-cite-saved', { defaultValue: 'Saved {{name}}.', name: `${fileStem(rec)}.${file.ext}` }));
  };

  const label = t('rr-cite-style', { defaultValue: 'Citation style' });
  const options = CITE_STYLES.map((s) => ({ value: s, label: STYLE_NAMES[s] }));
  const text = formatCitation(rec, style);
  return (
    <div style={GRID} id={address ? `cite-${address.replace(/[^0-9a-z]+/gi, '-')}` : undefined} aria-labelledby={bare ? undefined : `${name}-h`} role={bare ? undefined : 'group'}>
      {bare ? null : (
        <H id={`${name}-h`} style={{ font: 'var(--pp-t-h3)', color: 'var(--pp-ink)' }}>
          {t('rr-cite-title', { defaultValue: 'Cite' })}
        </H>
      )}
      <div data-cite-focus="">
        <Choice label={label} value={style} options={options} onChange={pick} name={`${name}-style`} />
      </div>
      <p style={CITATION} dir="auto" aria-live="polite">
        {citationParts(rec, style).map((p, i) => (p.em ? <i key={i}>{p.text}</i> : <span key={i}>{p.text}</span>))}
      </p>
      <div style={ROW}>
        <Copy text={text} what={t('pp-cite-what', { defaultValue: 'citation' })} />
        <span style={ROW} role="group" aria-label={t('rr-cite-files', { defaultValue: 'Download for a reference manager' })}>
          {CITE_FORMATS.map((f) => (
            <Act key={f} onClick={() => download(f)}>
              {FORMAT_NAMES[f]}
            </Act>
          ))}
        </span>
      </div>
      <p style={{ font: 'var(--pp-t-small)', color: 'var(--pp-ink2)' }} role="status" aria-live="polite">
        {said}
      </p>
    </div>
  );
}
