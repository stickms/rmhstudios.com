/**
 * RMH Capital, one letter or insight (`/rmh-capital/insights/$slug`). x is pages: the text is a CSS multi-column
 * container as tall as the screen, so it paginates sideways like an e-reader with no script, and the rail prints
 * "Page n of m", n being the column under the rail's marker. The title, dek and byline open the first column and the text runs on under them; the next article
 * stands at the foot of the last column, then the end panel.
 *
 * Two things CSS cannot do. A column container's own width does not grow with the columns it overflows, so the end
 * panel would sit on top of its last pages: a ResizeObserver (no frame loop) counts the columns and writes the count
 * to `--rc-art-n`, which sizes the container. And a block cannot be sent to the foot of a column: the same measure
 * writes the room left under the next article to `--rc-art-push`, a spacer above it. Server HTML carries an estimate
 * and no push, so without script the pages still read and the end panel clears the text.
 */
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { INSIGHT_SLUGS, categoryLabel, getInsight } from './content/insights';
import type { InsightSlug } from './content/insights';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';
import { Quote } from './ui/Quote';

/** A cautious pages-per-character estimate for the server's first paint: too many pages leaves white space at the end, too few would not clear the text. */
const CHARS_PER_PAGE = 700;
const COUNT_VAR = '--rc-art-n';
const PUSH_VAR = '--rc-art-push';
const FIT_VAR = '--rc-art-k';

/**
 * Counts the columns the article really fills and writes the number back, so the container is as wide as its pages;
 * then sends the next article to the foot of the last column.
 */
function useColumns(ref: RefObject<HTMLElement | null>, onCount: (n: number) => void) {
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const measure = () => {
      const end = el.querySelector<HTMLElement>('.rc-art-end');
      const head = el.firstElementChild as HTMLElement | null;
      const next = el.querySelector<HTMLElement>('.rc-art-next');
      if (!end || !head) return;
      const style = getComputedStyle(el);
      const rtl = style.direction === 'rtl';
      let col = head.getBoundingClientRect().width;
      const gap = parseFloat(style.columnGap) || 0;
      if (!col) return;
      // Measure without the push: it never adds a column, but it would hide where the text really ends.
      el.style.setProperty(PUSH_VAR, '0px');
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
      col = head.getBoundingClientRect().width || col;
      const box = el.getBoundingClientRect();
      onCount(n);
      // The distance between one page's edge and the next: the tape's stops can rest on whole pages with it.
      el.dataset.rcPitch = String(Math.round((col + gap) * 100) / 100);
      if (el.style.getPropertyValue(COUNT_VAR) !== String(n)) {
        el.style.setProperty(COUNT_VAR, String(n));
        // The rail's readout names the page count; ask it to read it again.
        el.closest('[data-rc-scroller]')?.dispatchEvent(new Event('scroll'));
      }
      if (!next) return;
      const before = next.getBoundingClientRect();
      const room = Math.floor(box.bottom - before.bottom);
      if (room <= 1) return;
      // Under about eight lines of text in the last column, the next article follows it: pushed to the foot it would
      // leave a stray line above a hole.
      // When it opens a page of its own (text is 0), it stands at that page's top line.
      const text = before.top - box.top;
      const line = parseFloat(style.lineHeight) || parseFloat(style.fontSize) * 1.6;
      if (text < 8 * line) return;
      el.style.setProperty(PUSH_VAR, `${room}px`);
      // If the push sent the block on to another column, it stays where the text left it.
      if (Math.abs(next.getBoundingClientRect().left - before.left) > 1) el.style.setProperty(PUSH_VAR, '0px');
    };
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    measure();
    void document.fonts?.ready.then(measure);
    return () => ro.disconnect();
  }, [ref, onCount]);
}

/**
 * The page (column) under the rail's marker, counted from 1: the article is one panel, so the tape's own x cannot
 * tell its pages apart. Page 1 on the server and before the article is laid out.
 */
function pageAtMarker(el: HTMLElement | null): number {
  if (!el || typeof window === 'undefined') return 1;
  const mark = el.closest('.rc-tape')?.querySelector<HTMLElement>('[data-rc-mark]');
  const head = el.firstElementChild as HTMLElement | null;
  if (!mark || !head) return 1;
  const style = getComputedStyle(el);
  const step = head.getBoundingClientRect().width + (parseFloat(style.columnGap) || 0);
  if (!step) return 1;
  const box = el.getBoundingClientRect();
  const mr = mark.getBoundingClientRect();
  const along = style.direction === 'rtl' ? box.right - mr.right : mr.left - box.left;
  return Math.floor(Math.max(0, along) / step) + 1;
}

export function ArticlePage({ slug }: { slug: InsightSlug }) {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const a = getInsight(t, slug);
  const sorted = INSIGHT_SLUGS.map((s) => getInsight(t, s)).sort((x, y) => y.iso.localeCompare(x.iso));
  const idx = sorted.findIndex((x) => x.slug === slug);
  const next = sorted[(idx + 1) % sorted.length]!;

  const chars =
    a.title.length +
    a.dek.length +
    (a.pull?.length ?? 0) +
    next.title.length +
    a.sections.reduce((n, s) => n + (s.heading?.length ?? 0) + s.paras.reduce((m, p) => m + p.length, 0), 0);
  const estimate = Math.ceil(chars / CHARS_PER_PAGE) + 1;

  const ref = useRef<HTMLElement>(null);
  // One snap point per page for touch (see article.css); the estimate until the columns are measured.
  const [measured, setMeasured] = useState(0);
  useColumns(ref, setMeasured);
  const snaps = measured || estimate;
  const pages = () => Number(ref.current?.style.getPropertyValue(COUNT_VAR)) || estimate;
  const readout = () => {
    const m = pages();
    return t('ax-article-page-of', {
      defaultValue: 'Page {{n}} of {{m}}',
      n: Math.min(m, Math.max(1, pageAtMarker(ref.current))),
      m,
    });
  };

  return (
    <Tape axis={{ label: axes.article, readout, count: false }}>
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
            <Ink as="h1" className="rc-art-title">
              {a.title}
            </Ink>
            <p className="rc-art-dek">{a.dek}</p>
            <p className="rc-art-by rc-t-small">
              <span className="rc-art-author">{a.author.name}</span>
              <span className="rc-art-role">{a.author.title}</span>
              <span className="rc-art-meta">
                <span>{categoryLabel(t, a.category)}</span>
                <time dateTime={a.iso}>{a.date}</time>
                <span>{t('hb-ins-minutes', { defaultValue: '{{n}} min read', n: a.minutes })}</span>
              </span>
            </p>
          </header>

          {a.sections.map((s, k) => {
            const [first, ...more] = s.paras;
            return (
              <section key={k} className="rc-art-section">
                {s.heading ? (
                  <div className="rc-art-opening">
                    <h2 className="rc-art-h2">{s.heading}</h2>
                    {first ? <p>{first}</p> : null}
                  </div>
                ) : first ? (
                  <p>{first}</p>
                ) : null}
                {more.map((p, j) => (
                  <p key={j}>{p}</p>
                ))}
                {k === 0 && a.pull ? <Quote text={a.pull} size="medium" className="rc-art-pull" /> : null}
              </section>
            );
          })}

          {a.related?.kind === 'business' ? (
            <p className="rc-art-related">
              <CapLink to={`/rmh-capital/businesses/${a.related.id}`} className="rc-link">
                {t('hb-art-related-business', { defaultValue: 'More on {{name}}', name: a.related.label })}
              </CapLink>
            </p>
          ) : null}

          <span className="rc-art-push" aria-hidden="true" />
          <nav className="rc-art-next" aria-label={t('ax-article-next-nav', { defaultValue: 'Next article' })}>
            <CapLink to={`/rmh-capital/insights/${next.slug}`} className="rc-art-next-link">
              <span className="rc-art-next-title">{next.title}</span>
            </CapLink>
            <div className="rc-actions">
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
