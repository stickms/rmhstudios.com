/**
 * Cite this paper: the five styles a reader is most often asked for, one at a time, with a copy button, and the
 * three files reference managers read (BibTeX, RIS, CSL-JSON). Everything is built in the browser from the paper's
 * citation record (`lib/rmh-research/cite.ts`), so it works signed out and costs no request.
 */
import { useEffect, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { readString, writeString } from '@/lib/core/persist';
import type { CiteRecord } from '@/lib/rmh-research/cite-record';
import { CITE_FORMATS, CITE_STYLES, citationParts, exportCitations, formatCitation, type CiteFormat, type CiteStyle } from '@/lib/rmh-research/cite';
import { CopyIcon, DownloadIcon } from './icons';
import { Address, sectionId } from './notation';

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

/**
 * `address` puts the panel at a decimal address on an object page (section 1.3, "Cite it"): its heading is a target
 * the page's Cite action and the phone dock move the reader's focus to.
 */
export function CitePanel({ rec, headingLevel = 2, address }: { rec: CiteRecord; headingLevel?: 2 | 3; address?: string }) {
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

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(formatCitation(rec, style));
      setSaid(t('rr-cite-copied', { defaultValue: 'Copied.' }));
    } catch {
      setSaid(t('rr-cite-copy-failed', { defaultValue: 'The browser would not let it be copied. Select the text instead.' }));
    }
  };

  const download = (format: CiteFormat) => {
    const file = exportCitations([rec], format);
    saveTextFile(file.text, `${fileStem(rec)}.${file.ext}`, file.mime);
    setSaid(t('rr-cite-saved', { defaultValue: 'Saved {{name}}.', name: `${fileStem(rec)}.${file.ext}` }));
  };

  return (
    <section className="rr-cite" id={address ? sectionId(address) : undefined} aria-labelledby={`${name}-h`}>
      {address ? (
        <div className="rr-addressed">
          <Address n={address} title={t('rr-cite-it', { defaultValue: 'Cite it' })} />
          <H id={`${name}-h`} className="wk-h" tabIndex={-1} data-cite-focus="">
            {t('rr-cite-it', { defaultValue: 'Cite it' })}
          </H>
        </div>
      ) : (
        <H id={`${name}-h`} className="rr-label">
          {t('rr-cite-title', { defaultValue: 'Cite' })}
        </H>
      )}
      <fieldset className="rr-cite-styles">
        <legend className="rr-vh">{t('rr-cite-style', { defaultValue: 'Citation style' })}</legend>
        <div className="rr-tabs">
          {CITE_STYLES.map((s) => (
            <label key={s} className="rr-tab rr-tab--radio" data-on={s === style ? 'true' : undefined}>
              <input type="radio" name={name} value={s} checked={s === style} onChange={() => pick(s)} className="rr-vh" />
              {STYLE_NAMES[s]}
            </label>
          ))}
        </div>
      </fieldset>
      <p className="rr-cite-text rr-src" aria-live="polite">
        {citationParts(rec, style).map((p, i) => (p.em ? <i key={i}>{p.text}</i> : <span key={i}>{p.text}</span>))}
      </p>
      <div className="rr-cite-actions">
        <button type="button" className="rr-btn rr-btn--sm rr-btn--ink" onClick={() => void copy()}>
          <CopyIcon />
          {address ? t('rr-cite-copy-citation', { defaultValue: 'Copy citation' }) : t('rr-cite-copy', { defaultValue: 'Copy' })}
        </button>
        <span className="rr-cite-files" role="group" aria-label={t('rr-cite-files', { defaultValue: 'Download for a reference manager' })}>
          {CITE_FORMATS.map((f) => (
            <button key={f} type="button" className="rr-btn rr-btn--sm" onClick={() => download(f)}>
              <DownloadIcon />
              {FORMAT_NAMES[f]}
            </button>
          ))}
        </span>
      </div>
      <p className="rr-status" aria-live="polite">
        {said}
      </p>
    </section>
  );
}
