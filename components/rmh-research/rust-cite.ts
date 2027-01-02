/**
 * Citations on the Research pages Rust draws (web-rs/crates/pages/company/src/research/cite.rs). The server draws the panel
 * and carries the papers as the API gave them; this formats them with the same modules as React's panels
 * (lib/rmh-research/cite.ts), so nothing of the formatting is written twice. Built as a widget of the island build.
 * Listeners are on the document, so a panel drawn again (a later pass of a search, a page move) needs no new start.
 */
import { CITE_STYLES, citationParts, exportCitations, formatCitation, type CiteFormat, type CiteStyle } from '@/lib/rmh-research/cite';
import { summaryToCiteRecord, toCiteRecord, type CiteRecord } from '@/lib/rmh-research/cite-record';
import { readString, writeString } from '@/lib/core/persist';
import { markAbstract } from '@/lib/rmh-research/passages/abstract';

const STYLE_KEY = 'rr-cite-style';

function records(panel: HTMLElement): CiteRecord[] {
  const data = panel.querySelector('script[type="application/json"]')?.textContent;
  if (!data) return [];
  const works = JSON.parse(data);
  return panel.dataset.rrCite === 'work' ? [toCiteRecord(works[0])] : works.filter((w: { title?: string }) => w.title).map(summaryToCiteRecord);
}

function styleOf(panel: HTMLElement): CiteStyle {
  const on = panel.querySelector<HTMLInputElement>('input[type="radio"]:checked')?.value;
  return (CITE_STYLES as readonly string[]).includes(on ?? '') ? (on as CiteStyle) : 'apa';
}

/** One paper: its citation with what the style sets in italics. Several: a numbered list. */
function draw(panel: HTMLElement): void {
  const out = panel.querySelector('[data-cite-out]');
  if (!out) return;
  const all = records(panel);
  const style = styleOf(panel);
  if (panel.dataset.rrCite === 'work') {
    out.replaceChildren(
      ...citationParts(all[0]!, style).map((part) => {
        const el = document.createElement(part.em ? 'i' : 'span');
        el.textContent = part.text;
        return el;
      }),
    );
    return;
  }
  out.replaceChildren(
    ...all.map((record) => {
      const li = document.createElement('li');
      const text = document.createElement('bdi');
      text.dir = 'auto';
      text.textContent = formatCitation(record, style);
      li.append(text);
      return li;
    }),
  );
}

function say(panel: HTMLElement, words: string): void {
  const status = panel.querySelector('[data-cite-said]');
  if (status) status.textContent = words;
}

function save(panel: HTMLElement, format: CiteFormat): void {
  const all = records(panel);
  const file = exportCitations(all, format);
  const stem =
    panel.dataset.rrCite === 'work' ? (all[0]?.id.replace(/[^A-Za-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'citation') : 'rmh-research-results';
  const name = `${stem}.${file.ext}`;
  const url = URL.createObjectURL(new Blob([file.text], { type: `${file.mime};charset=utf-8` }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  say(panel, (panel.dataset.saved ?? '').replace('{{name}}', name));
}

async function copy(panel: HTMLElement): Promise<void> {
  const style = styleOf(panel);
  const text = records(panel)
    .map((record) => formatCitation(record, style))
    .join('\n\n');
  try {
    await navigator.clipboard.writeText(text);
    say(panel, panel.dataset.copied ?? '');
  } catch (error) {
    console.warn('[rmh-research] the citation was not copied', error);
    say(panel, panel.dataset.failed ?? '');
  }
}

/** Sets the reader's last style and draws what is open. */
function ready(panel: HTMLElement): void {
  const stored = readString(STYLE_KEY);
  const radio = stored ? panel.querySelector<HTMLInputElement>(`input[type="radio"][value="${CSS.escape(stored)}"]`) : null;
  if (radio) radio.checked = true;
  if (!panel.querySelector<HTMLElement>('[data-cite-body]')?.hidden) draw(panel);
}

const panelOf = (target: EventTarget | null) => (target as Element | null)?.closest?.<HTMLElement>('[data-rr-cite]') ?? null;

document.addEventListener('click', (event) => {
  const panel = panelOf(event.target);
  if (!panel) return;
  const target = event.target as Element;
  const open = target.closest('[data-cite-open]');
  if (open) {
    const body = panel.querySelector<HTMLElement>('[data-cite-body]');
    if (!body) return;
    body.hidden = !body.hidden;
    open.setAttribute('aria-expanded', String(!body.hidden));
    if (!body.hidden) draw(panel);
    return;
  }
  const format = target.closest<HTMLElement>('[data-cite-save]')?.dataset.citeSave;
  if (format) return save(panel, format as CiteFormat);
  if (target.closest('[data-cite-copy]')) void copy(panel);
});

document.addEventListener('change', (event) => {
  const panel = panelOf(event.target);
  const input = event.target as HTMLInputElement;
  if (!panel || input.type !== 'radio') return;
  writeString(STYLE_KEY, input.value);
  say(panel, '');
  draw(panel);
});

/** A member's marks on the abstract (AbstractMarks.tsx): a line under a sentence and a word after it, on request. */
document.addEventListener('change', (event) => {
  const box = (event.target as Element | null)?.closest?.<HTMLInputElement>('[data-rr-mark-toggle]');
  const holder = box?.closest<HTMLElement>('[data-rr-marks]');
  const prose = holder?.parentElement?.querySelector<HTMLElement>('[data-rr-abstract]');
  if (!box || !holder || !prose) return;
  let any = false;
  for (const p of prose.querySelectorAll('p')) {
    const text = (p.dataset.text ??= p.textContent ?? '');
    if (!box.checked) {
      p.textContent = text;
      continue;
    }
    p.replaceChildren(
      ...markAbstract(text).map((sentence) => {
        const span = document.createElement('span');
        if (!sentence.cue) {
          span.textContent = sentence.text;
          return span;
        }
        any = true;
        span.className = 'pp-wk-mark';
        span.dataset.cue = sentence.cue;
        const words = document.createElement('span');
        words.className = 'pp-wk-mark-s';
        words.textContent = sentence.text;
        const cue = document.createElement('span');
        cue.className = 'pp-wk-mark-cue';
        cue.dir = 'auto';
        cue.textContent = holder.dataset[sentence.cue] ?? '';
        span.append(words, ' ', cue);
        return span;
      }),
    );
  }
  const note = holder.querySelector<HTMLElement>('[data-rr-mark-note]');
  if (note) {
    note.hidden = !box.checked;
    note.textContent = (any ? holder.dataset.method : holder.dataset.none) ?? '';
  }
});

const start = () => document.querySelectorAll<HTMLElement>('[data-rr-cite]').forEach(ready);
start();
document.addEventListener('rmh:page', start);
