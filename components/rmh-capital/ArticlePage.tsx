/**
 * RMH Capital — one letter or insight (`/rmh-capital/insights/$slug`), set
 * like a page of a bound volume: a gilt reading thread across the top that
 * fills as you read, the title and byline in a cartouche, the text on marble
 * with an illuminated initial, a pull quote, a signature for the Chair's
 * letters, and the next folio.
 */
import { useTranslation } from 'react-i18next';
import { AcanthusRule, Frame } from './ornament';
import { Page } from './motion/Page';
import { useGsapScope } from './motion/useGsapScope';
import { CapLink, Cta, Quote } from './shared';
import { INSIGHT_SLUGS, categoryLabel, getInsight } from './content/insights';
import type { InsightSlug } from './content/insights';

function ReadingThread() {
  const ref = useGsapScope<HTMLDivElement>(({ gsap, reduced }) => {
    const el = ref.current;
    const body = document.querySelector('.article-body');
    if (!el || !body || reduced) return;
    const rtl = getComputedStyle(el).direction === 'rtl';
    gsap.fromTo(
      el,
      { scaleX: 0 },
      {
        scaleX: 1,
        ease: 'none',
        transformOrigin: rtl ? 'right center' : 'left center',
        scrollTrigger: { trigger: body, start: 'top 70%', end: 'bottom 70%', scrub: true },
      },
    );
  });
  return <div ref={ref} className="reading-thread" aria-hidden="true" />;
}

export function ArticlePage({ slug }: { slug: InsightSlug }) {
  const { t } = useTranslation('c-rmh-capital');
  const a = getInsight(t, slug);
  const sorted = INSIGHT_SLUGS.map((s) => getInsight(t, s)).sort((x, y) => y.iso.localeCompare(x.iso));
  const idx = sorted.findIndex((x) => x.slug === slug);
  const next = sorted[(idx + 1) % sorted.length]!;
  const isLetter = a.category === 'letters';

  return (
    <Page className="article">
      <ReadingThread />
      <header className="ahero">
        <div className="wrap ahero-inner">
          <Frame className="ahero-frame" draw>
            <p className="eyebrow">
              <CapLink to="/rmh-capital/insights">{t('nav-insights', { defaultValue: 'Insights' })}</CapLink>
              <span aria-hidden="true"> · </span>
              {categoryLabel(t, a.category)}
            </p>
            <h1 className="t-display ahero-title">{a.title}</h1>
            <p className="t-lede">{a.dek}</p>
            <p className="ahero-by">
              <span>{a.author.name}</span>
              <span>{a.author.title}</span>
              <time dateTime={a.iso}>{a.date}</time>
            </p>
          </Frame>
        </div>
      </header>

      <article className="sala sala--marble article-body">
        <div className="wrap reading">
          {a.sections.map((s, k) => (
            <section key={k} className={`prose ${k === 0 ? 'prose--initial' : ''}`.trim()}>
              {s.heading ? <h2 className="t-heading">{s.heading}</h2> : null}
              {s.paras.map((p, j) => (
                <p key={j}>{p}</p>
              ))}
              {k === 0 && a.pull ? <Quote text={a.pull} /> : null}
            </section>
          ))}
          {isLetter ? (
            <p className="signature">
              <span className="script">{a.author.name}</span>
              <span>{a.author.title}</span>
            </p>
          ) : null}
          {a.related?.kind === 'business' ? (
            <p className="related">
              <CapLink to={`/rmh-capital/businesses/${a.related.id}`}>
                {t('hb-art-related-business', { defaultValue: 'More on {{name}}', name: a.related.label })}
              </CapLink>
            </p>
          ) : null}
          <p className="notice">
            {t('hb-art-notice', {
              defaultValue:
                'The views here are the author’s and describe how RMH Capital works. They are not investment advice, a forecast or an offer of any security.',
            })}
          </p>
        </div>
      </article>

      <nav className="sala sala--porphyry" aria-label={t('hb-art-next-label', { defaultValue: 'Next article' })}>
        <div className="wrap close">
          <AcanthusRule />
          <p className="eyebrow">{t('hb-art-next', { defaultValue: 'Next in the reading room' })}</p>
          <CapLink to={`/rmh-capital/insights/${next.slug}`} className="next-folio">
            <span className="t-section">{next.title}</span>
            <span className="t-lede">{next.dek}</span>
          </CapLink>
          <div className="actions">
            <Cta to="/rmh-capital/insights" variant="line">
              {t('all-insights', { defaultValue: 'All insights' })}
            </Cta>
          </div>
        </div>
      </nav>
    </Page>
  );
}
