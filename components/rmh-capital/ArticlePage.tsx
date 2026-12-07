/**
 * RMH Capital, one letter or insight (`/rmh-capital/insights/$slug`). x is pages: the text is a CSS multi-column
 * container as tall as the screen, so it paginates sideways like an e-reader with no script, and the rail prints
 * "Page n of m". The title is the first column, then the sections, the pull quote and the notice; the next article
 * follows as the last panel before the footer.
 *
 * One thing CSS cannot do: a column container's own width does not grow with the columns it overflows, so the
 * panels after it would sit on top of its last pages. A ResizeObserver (no frame loop) counts the columns and
 * writes that count to `--rc-art-n`, which sizes the container. Server HTML carries an estimate, so without script
 * the pages still read and the panels after them clear the text.
 */
import { useEffect, useRef } from 'react';
import type { CSSProperties, RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { INSIGHT_SLUGS, categoryLabel, getInsight } from './content/insights';
import type { InsightSlug } from './content/insights';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';
import { Quote } from './ui/Quote';
import { SatireNotice } from './ui/SatireNotice';

/** A cautious pages-per-character estimate for the server's first paint: too many pages leaves white space at the end, too few would not clear the text. */
const CHARS_PER_PAGE = 650;
const COUNT_VAR = '--rc-art-n';

/** Counts the columns the article really fills and writes the number back, so the container is as wide as its pages. */
function useColumnCount(ref: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const measure = () => {
      const end = el.querySelector<HTMLElement>('.rc-art-end');
      const head = el.firstElementChild as HTMLElement | null;
      if (!end || !head) return;
      const rtl = getComputedStyle(el).direction === 'rtl';
      const box = el.getBoundingClientRect();
      const col = head.getBoundingClientRect().width;
      const gap = parseFloat(getComputedStyle(el).columnGap) || 0;
      if (!col) return;
      const er = end.getBoundingClientRect();
      const offset = rtl ? box.right - er.right : er.left - box.left;
      const n = Math.max(1, Math.floor(Math.max(0, offset) / (col + gap) + 1e-3) + 1);
      if (el.style.getPropertyValue(COUNT_VAR) === String(n)) return;
      el.style.setProperty(COUNT_VAR, String(n));
      // The rail's readout names the page count; ask it to read it again.
      el.closest('[data-rc-scroller]')?.dispatchEvent(new Event('scroll'));
    };
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    measure();
    void document.fonts?.ready.then(measure);
    return () => ro.disconnect();
  }, [ref]);
}

export function ArticlePage({ slug }: { slug: InsightSlug }) {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const a = getInsight(t, slug);
  const sorted = INSIGHT_SLUGS.map((s) => getInsight(t, s)).sort((x, y) => y.iso.localeCompare(x.iso));
  const idx = sorted.findIndex((x) => x.slug === slug);
  const next = sorted[(idx + 1) % sorted.length]!;
  const isLetter = a.category === 'letters';

  const chars =
    a.title.length +
    a.dek.length +
    (a.pull?.length ?? 0) +
    a.sections.reduce((n, s) => n + (s.heading?.length ?? 0) + s.paras.reduce((m, p) => m + p.length, 0), 0);
  const estimate = Math.ceil(chars / CHARS_PER_PAGE) + 2;

  const ref = useRef<HTMLElement>(null);
  useColumnCount(ref);
  const pages = () => Number(ref.current?.style.getPropertyValue(COUNT_VAR)) || estimate;
  const readout = (x: number) => {
    const m = pages();
    return t('ax-article-page-of', {
      defaultValue: 'Page {{n}} of {{m}}',
      n: Math.min(m, Math.max(1, Math.floor(x * m) + 1)),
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
            <h1 className="rc-art-title">{a.title}</h1>
            <p className="rc-art-dek">{a.dek}</p>
            <p className="rc-art-meta rc-t-small">
              <span>{categoryLabel(t, a.category)}</span>
              <time dateTime={a.iso}>{a.date}</time>
              <span>{t('hb-ins-minutes', { defaultValue: '{{n}} min read', n: a.minutes })}</span>
            </p>
            <p className="rc-art-by rc-t-small rc-end">
              <span className="rc-art-author">{a.author.name}</span>
              <span className="rc-art-role">{a.author.title}</span>
            </p>
          </header>

          {a.sections.map((s, k) => (
            <section key={k} className="rc-art-section">
              {s.heading ? <h2 className="rc-art-h2">{s.heading}</h2> : null}
              {s.paras.map((p, j) => (
                <p key={j}>{p}</p>
              ))}
              {k === 0 && a.pull ? <Quote text={a.pull} size="medium" className="rc-art-pull" /> : null}
            </section>
          ))}

          {isLetter ? (
            <p className="rc-art-sign">
              <span className="rc-art-author">{a.author.name}</span>
              <span className="rc-art-role">{a.author.title}</span>
            </p>
          ) : null}
          {a.related?.kind === 'business' ? (
            <p className="rc-art-related">
              <CapLink to={`/rmh-capital/businesses/${a.related.id}`} className="rc-link">
                {t('hb-art-related-business', { defaultValue: 'More on {{name}}', name: a.related.label })}
              </CapLink>
            </p>
          ) : null}
          <p className="rc-art-notice rc-t-small">
            {t('hb-art-notice', {
              defaultValue:
                'The views here are the author’s and describe how RMH Capital works. They are not investment advice, a forecast or an offer of any security.',
            })}
          </p>
          <span className="rc-art-end" aria-hidden="true" />
        </article>
      </Panel>

      <Panel
        as="nav"
        size="read"
        tone="tint"
        x={1}
        className="rc-art-next"
        tick={t('ax-article-tick-next', { defaultValue: 'Next' })}
        label={t('hb-art-next-label', { defaultValue: 'Next article' })}
      >
        <p className="rc-t-small rc-art-next-label">{t('hb-art-next-label', { defaultValue: 'Next article' })}</p>
        <CapLink to={`/rmh-capital/insights/${next.slug}`} className="rc-art-next-link">
          <span className="rc-art-next-title">{next.title}</span>
          <span className="rc-art-next-dek">{next.dek}</span>
        </CapLink>
        <div className="rc-actions">
          <Cta to="/rmh-capital/insights" variant="line">
            {t('all-insights', { defaultValue: 'All insights' })}
          </Cta>
        </div>
        <SatireNotice className="rc-end" />
      </Panel>
    </Tape>
  );
}
