/**
 * RMH Capital, one letter or insight (`/rmh-capital/insights/$slug`). x is pages: the text is a CSS multi-column
 * container as tall as the screen, so it paginates sideways like an e-reader with no script. The rail names the
 * section under its marker (the article's own headings; the subject before the first). The title, dek and byline
 * open the first column and the text runs on under them; the next article follows the last paragraph in the same
 * column, as a teaser (its subject and date, its title as a link, its standfirst), with "All insights" under it,
 * then the end panel. The teaser is held with the last paragraph (CSS `break-before: avoid`), so it never has a
 * page of its own.
 *
 * One thing CSS cannot do. A column container's own width does not grow with the columns it overflows, so the end
 * panel would sit on top of its last pages: a ResizeObserver (no frame loop) counts the columns and writes the count
 * to `--rc-art-n`, which sizes the container. Server HTML carries an estimate, so without script the pages still read
 * and the end panel clears the text.
 */
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { INSIGHT_SLUGS, categoryLabel, getInsight } from './content/insights';
import type { InsightSlug } from './content/insights';
import { Ink } from './ink/Ink';
import { PAGE_SHARE } from './tape/tape-math';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';
import { Quote } from './ui/Quote';

/** A cautious pages-per-character estimate for the server's first paint: too many pages leaves white space at the end, too few would not clear the text. */
const CHARS_PER_PAGE = 700;
const COUNT_VAR = '--rc-art-n';
const FIT_VAR = '--rc-art-k';
/** The narrowest a page may get when pages are added to a screen so that an article ends on a whole screen, px. */
const MIN_PAGE = 330;

/** Under this width a screen shows one page, and a page ends at the end of a sentence (see `cutAtSentences`). */
const PHONE = '(max-width: 819px)';
const CUT = 'data-rc-cut';

/** A paragraph as its sentences, each in a span, so a phone's page can end between two of them. */
function Sentences({ text, lang }: { text: string; lang: string }) {
  let parts: string[];
  try {
    const seg = new Intl.Segmenter(lang, { granularity: 'sentence' });
    parts = Array.from(seg.segment(text), (x) => x.segment);
  } catch {
    parts = [text];
  }
  if (parts.length < 2) return <>{text}</>;
  return (
    <>
      {parts.map((x, i) => (
        <span key={i} className="rc-art-s">
          {x}
        </span>
      ))}
    </>
  );
}

/**
 * Phones only: a page ends at the end of a paragraph. A paragraph a page would split starts the next page whole (a forced
 * column break before it, with its heading when it opens a section), unless it is longer than a page, and then the
 * sentence the page would cut starts the next page. A page under half full takes the last whole paragraph of the page before it. Layout is read from the columns themselves; the marks are cleared
 * and made again at every measure.
 */
function cutAtSentences(el: HTMLElement) {
  for (const m of el.querySelectorAll(`[${CUT}]`)) m.removeAttribute(CUT);
  if (typeof window.matchMedia !== 'function' || !window.matchMedia(PHONE).matches) return;
  const head = el.firstElementChild as HTMLElement | null;
  if (!head) return;
  const style = getComputedStyle(el);
  const rtl = style.direction === 'rtl';
  const pitch = head.getBoundingClientRect().width + (parseFloat(style.columnGap) || 0);
  if (!(pitch > 0)) return;
  const spans = Array.from(el.querySelectorAll<HTMLElement>('.rc-art-section p .rc-art-s'));
  const paras = Array.from(el.querySelectorAll<HTMLElement>('.rc-art-section p'));
  const pageOf = (r: DOMRect) => {
    const box = el.getBoundingClientRect();
    return Math.floor(((rtl ? box.right - r.right : r.left - box.left) + 2) / pitch);
  };
  const pagesOf = (n: Element) => {
    const rects = Array.from(n.getClientRects()).filter((r) => r.width > 1 && r.height > 1);
    return new Set(rects.map(pageOf));
  };
  const straddles = (n: Element) => pagesOf(n).size > 1;
  /** Marks the first sentence a page would cut (or the paragraph, if the first sentence is the one); false when none. */
  const cutOne = (): boolean | null => {
    for (const p of paras) {
      const mine = spans.filter((x) => p.contains(x));
      if (!straddles(p)) continue;
      // A paragraph that fits a page whole starts the next page whole; only one longer than a page breaks inside.
      const tall = Array.from(p.getClientRects()).reduce((h, r) => h + r.height, 0);
      if (tall <= room * 0.9 && markCut(p)) return true;
      const hit = mine.length ? mine.find(straddles) : p;
      if (!hit) continue;
      if (hit !== mine[0]) return markCut(hit);
      // The first sentence is the one cut. If the second starts the next page, the first may fit whole where it is.
      const second = mine[1];
      if (second && !second.hasAttribute(CUT)) {
        second.setAttribute(CUT, '');
        if (!straddles(hit)) return true;
        second.removeAttribute(CUT);
      }
      // Else the paragraph starts the next page, with its heading when it opens a section.
      return markCut(p);
    }
    return null;
  };
  /** A mark on a sentence that opens a paragraph under a heading goes on the whole opening, so the heading goes too. */
  function markCut(n: HTMLElement): boolean {
    const p = n.tagName === 'P' ? n : n.closest('p');
    const target =
      p && p.parentElement?.classList.contains('rc-art-opening') && p.previousElementSibling?.classList.contains('rc-art-h2') && (n === p || n === p.querySelector('.rc-art-s'))
        ? p.parentElement
        : n;
    if (target.hasAttribute(CUT)) return false;
    target.setAttribute(CUT, '');
    return true;
  }
  const room = el.getBoundingClientRect().height;
  const resolve = () => {
    for (let guard = 0; guard < 60; guard += 1) if (cutOne() !== true) break;
  };
  resolve();

  // Balance: a page under half full takes the last whole paragraph of the page before it, as long as that makes the
  // thinnest page fuller. Nothing is ever cut inside a paragraph for it.
  const fills = () => {
    const box = el.getBoundingClientRect();
    const out: number[] = [];
    const items = el.querySelectorAll('.rc-art-head, .rc-art-h2, .rc-art-section p, .rc-art-sign, .rc-art-next, .rc-art-pull');
    for (const n of items) {
      for (const r of n.getClientRects()) {
        if (r.width < 2 || r.height < 2) continue;
        const pg = pageOf(r);
        out[pg] = Math.max(out[pg] ?? 0, (r.bottom - box.top) / room);
      }
    }
    return Array.from(out, (v) => v ?? 0);
  };
  for (let k = 0; k < 8; k += 1) {
    const f = fills();
    const low = Math.min(...f);
    const at = f.findIndex((v) => v < 0.5);
    if (at < 1) break;
    let cand: HTMLElement | undefined;
    for (const x of paras) {
      const pgs = pagesOf(x);
      if (pgs.size === 1 && pgs.has(at - 1)) cand = x;
    }
    if (!cand) break;
    const before = Array.from(el.querySelectorAll(`[${CUT}]`));
    if (!markCut(cand)) break;
    resolve();
    const g = fills();
    if (g.length > f.length || Math.min(...g) <= low + 0.005) {
      for (const m of el.querySelectorAll(`[${CUT}]`)) m.removeAttribute(CUT);
      for (const m of before) m.setAttribute(CUT, '');
      break;
    }
  }
}

/**
 * Counts the columns the article really fills and writes the number back, so the container is as wide as its pages.
 */
function useColumns(ref: RefObject<HTMLElement | null>, onCount: (n: number) => void) {
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const measure = () => {
      cutAtSentences(el);
      const end = el.querySelector<HTMLElement>('.rc-art-end');
      const head = el.firstElementChild as HTMLElement | null;
      if (!end || !head) return;
      const style = getComputedStyle(el);
      const rtl = style.direction === 'rtl';
      let col = head.getBoundingClientRect().width;
      const gap = parseFloat(style.columnGap) || 0;
      if (!col) return;
      // How many columns the text fills at a given page count per screen.
      const count = () => {
        const box = el.getBoundingClientRect();
        const er = end.getBoundingClientRect();
        const w = head.getBoundingClientRect().width || col;
        const offset = rtl ? box.right - er.right : er.left - box.left;
        return Math.max(1, Math.floor(Math.max(0, offset) / (w + gap) + 1e-3) + 1);
      };
      // A short article fills its screen: with fewer pages than the screen shows, the pages widen to meet it (never
      // under two on a wide screen). Each step can only lower the count, so this settles.
      el.style.removeProperty(FIT_VAR);
      let n = count();
      const fit = Math.round(Number(style.getPropertyValue(FIT_VAR)) || 1);
      for (let k = fit; k > 2 && n < k; ) {
        k = Math.max(2, n);
        el.style.setProperty(FIT_VAR, String(k));
        el.style.setProperty(COUNT_VAR, String(n));
        n = count();
      }
      // An article one page over a screen would end on a stop that slides a page and shows the last page again: with
      // one more page on the screen (never narrower than MIN_PAGE) it ends on one whole screen instead.
      const per = Math.round(Number(getComputedStyle(el).getPropertyValue(FIT_VAR)) || 1);
      if (per >= 2 && n === per + 1) {
        const now = head.getBoundingClientRect().width || col;
        const wider = (now * per + gap * (per - 1) - gap * per) / (per + 1);
        if (wider >= MIN_PAGE) {
          el.style.setProperty(FIT_VAR, String(per + 1));
          el.style.setProperty(COUNT_VAR, String(n));
          const m = count();
          if (m > per + 1) {
            el.style.setProperty(FIT_VAR, String(per));
            el.style.setProperty(COUNT_VAR, String(n));
          } else n = m;
        }
      }
      col = head.getBoundingClientRect().width || col;
      onCount(n);
      // The stops Forward really makes: a screen shows k pages, so an article of k pages or fewer is one stop. The
      // rail's readout counts these, never the columns (see `stopsOf`).
      const k = Math.max(1, Math.round(Number(getComputedStyle(el).getPropertyValue(FIT_VAR)) || 1));
      const viewport = el.closest<HTMLElement>('[data-rc-scroller]')?.clientWidth ?? window.innerWidth;
      const coarse = window.matchMedia?.('(pointer: coarse)').matches ?? false;
      const pitch = col + gap;
      const step = coarse ? 1 : Math.max(1, Math.floor((PAGE_SHARE * viewport) / pitch));
      const stops = stopsOf(n, k, step);
      if (el.dataset.rcStops !== String(stops) || el.dataset.rcStep !== String(step)) {
        el.dataset.rcStops = String(stops);
        el.dataset.rcStep = String(step);
        el.closest('[data-rc-scroller]')?.dispatchEvent(new Event('scroll'));
      }
      // The distance between one page's edge and the next: the tape's stops can rest on whole pages with it.
      el.dataset.rcPitch = String(Math.round((col + gap) * 100) / 100);
      if (el.style.getPropertyValue(COUNT_VAR) !== String(n)) {
        el.style.setProperty(COUNT_VAR, String(n));
        // The rail's readout names the section under its marker; ask it to read it again.
        el.closest('[data-rc-scroller]')?.dispatchEvent(new Event('scroll'));
      }
    };
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    measure();
    void document.fonts?.ready.then(measure);
    return () => ro.disconnect();
  }, [ref, onCount]);
}

/**
 * How many stops Forward makes through an article of `n` pages when a screen shows `k` of them and one move hops
 * `step` pages (the tape's `pageHop`: the first stop shows pages 1 to k, the last shows the final k, and the next
 * article stands in the last of them). An article that fits one screen is one stop.
 */
export function stopsOf(n: number, k: number, step: number): number {
  return 1 + Math.ceil(Math.max(0, n - k) / Math.max(1, step));
}

/**
 * Where the article's pages are: the pitch from one page's edge to the next, and how far along (from the article's
 * inline start) a screen position is. Null on the server and before the article is laid out.
 */
function pagesOf(el: HTMLElement | null) {
  if (!el || typeof window === 'undefined') return null;
  const head = el.firstElementChild as HTMLElement | null;
  if (!head) return null;
  const style = getComputedStyle(el);
  const step = head.getBoundingClientRect().width + (parseFloat(style.columnGap) || 0);
  if (!step) return null;
  const box = el.getBoundingClientRect();
  const rtl = style.direction === 'rtl';
  const along = (left: number, right: number) => Math.max(0, rtl ? box.right - right : left - box.left);
  return { step, along };
}

/**
 * The name of the page under the rail's marker: the first page is the article's title; a later page is named by the
 * heading that starts on it (the first, if two do), else "Page n". No two pages read the same. `title` and `pageName`
 * on the server and before the article is laid out.
 */
function nameAtMarker(el: HTMLElement | null, title: string, pageName: (n: number) => string): string {
  const pages = pagesOf(el);
  const mark = el?.closest('.rc-tape')?.querySelector<HTMLElement>('[data-rc-mark]');
  if (!el || !pages || !mark) return title;
  const mr = mark.getBoundingClientRect();
  const page = Math.floor(pages.along(mr.left, mr.right) / pages.step);
  if (page <= 0) return title;
  for (const h of el.querySelectorAll<HTMLElement>('.rc-art-h2')) {
    const r = h.getBoundingClientRect();
    if (Math.floor((pages.along(r.left, r.right) + 1) / pages.step) === page) return h.textContent ?? title;
  }
  return pageName(page + 1);
}

export function ArticlePage({ slug }: { slug: InsightSlug }) {
  const { t, i18n } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const lang = i18n?.language || 'en';
  const a = getInsight(t, slug);
  const sorted = INSIGHT_SLUGS.map((s) => getInsight(t, s)).sort((x, y) => y.iso.localeCompare(x.iso));
  const idx = sorted.findIndex((x) => x.slug === slug);
  const next = sorted[(idx + 1) % sorted.length]!;

  const chars =
    a.title.length +
    a.dek.length +
    (a.pull?.length ?? 0) +
    (a.signature?.length ?? 0) +
    next.title.length +
    next.dek.length +
    a.sections.reduce((n, s) => n + (s.heading?.length ?? 0) + s.paras.reduce((m, p) => m + p.length, 0), 0);
  const estimate = Math.ceil(chars / CHARS_PER_PAGE) + 1;

  const ref = useRef<HTMLElement>(null);
  // One snap point per page for touch (see article.css); the estimate until the columns are measured.
  const [measured, setMeasured] = useState(0);
  useColumns(ref, setMeasured);
  const snaps = measured || estimate;
  // The rail names the page under its marker: the title, then the heading that starts a page, else its number.
  const readout = () =>
    nameAtMarker(ref.current, a.short, (n) => t('ax-article-page-r5', { n, defaultValue: 'Page {{n}}' }));

  return (
    <Tape axis={{ label: axes.article, readout }}>
      <Panel
        as="div"
        size="auto"
        x={0}
        stop
        className="rc-art-panel"
        tick={t('ax-article-tick-first', { defaultValue: 'First page' })}
        label={a.title}
      >
        <article ref={ref} className="rc-art" style={{ [COUNT_VAR]: estimate } as CSSProperties}>
          <header className="rc-art-head">
            <Ink as="h1" className="rc-t-display rc-art-title">
              {a.title}
            </Ink>
            <p className="rc-art-dek">{a.dek}</p>
            <p className="rc-art-by rc-t-small">
              <span className="rc-art-author">{a.author.name}</span>
              <span className="rc-art-role">{a.author.title}</span>
              <span className="rc-art-meta">
                <span>{categoryLabel(t, a.category)}</span>
                <time dateTime={a.iso}>{a.date}</time>
              </span>
            </p>
          </header>

          {a.sections.map((s, k) => {
            const [first, ...more] = s.paras;
            return (
              <section key={k} className="rc-art-section">
                {s.heading ? (
                  <div className="rc-art-opening">
                    <h2 className="rc-t-head rc-art-h2">{s.heading}</h2>
                    {first ? (
                      <p>
                        <Sentences text={first} lang={lang} />
                      </p>
                    ) : null}
                  </div>
                ) : first ? (
                  <p>
                    <Sentences text={first} lang={lang} />
                  </p>
                ) : null}
                {more.map((p, j) => (
                  <p key={j}>
                    <Sentences text={p} lang={lang} />
                  </p>
                ))}
                {k === 0 && a.pull ? <Quote text={a.pull} size="medium" className="rc-art-pull" /> : null}
              </section>
            );
          })}

          {a.signature ? <p className="rc-art-sign">{a.signature}</p> : null}

          {a.related?.kind === 'business' ? (
            <p className="rc-art-related">
              <CapLink to={`/rmh-capital/businesses/${a.related.id}`} className="rc-link">
                {t('hb-art-related-business', { defaultValue: 'More on {{name}}', name: a.related.label })}
              </CapLink>
            </p>
          ) : null}

          <nav className="rc-art-next" aria-label={t('ax-article-next-nav', { defaultValue: 'Next article' })}>
            <p className="rc-t-title rc-art-next-title">
              <CapLink to={`/rmh-capital/insights/${next.slug}`} className="rc-link">
                {next.title}
              </CapLink>
            </p>
            <p className="rc-art-next-meta rc-t-small">
              <span className="rc-art-next-cat">{categoryLabel(t, next.category)}</span>
              <time dateTime={next.iso}>{next.date}</time>
            </p>
            <p className="rc-art-next-dek">{next.dek}</p>
            <div className="rc-actions rc-art-all">
              <Cta to="/rmh-capital/insights" variant="line">
                {t('all-insights', { defaultValue: 'All insights' })}
              </Cta>
            </div>
          </nav>
          <span className="rc-art-end" aria-hidden="true" />
          {Array.from({ length: snaps }, (_, i) => (
            <span key={i} className="rc-art-snap" aria-hidden="true" style={{ '--rc-i': i } as CSSProperties} />
          ))}
        </article>
      </Panel>
    </Tape>
  );
}
