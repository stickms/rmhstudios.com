/**
 * RMH Capital — Letters and insights. The Chair's latest letter in a gilded
 * frame, then every article as a folio in the reading room, filtered by
 * shelf. Filtering is a client nicety: the server renders every article, and
 * each one opens its own page.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Frame } from './ornament';
import { Page } from './motion/Page';
import { CapLink, Cta, PageHero } from './shared';
import { INSIGHT_CATEGORIES, INSIGHT_SLUGS, categoryLabel, getInsight } from './content/insights';
import type { InsightCategory } from './content/insights';

export default function InsightsPage() {
  const { t } = useTranslation('c-rmh-capital');
  const [shelf, setShelf] = useState<InsightCategory | 'all'>('all');
  const all = INSIGHT_SLUGS.map((s) => getInsight(t, s)).sort((a, b) => b.iso.localeCompare(a.iso));
  const letter = all.find((a) => a.category === 'letters')!;
  const shown = all.filter((a) => a.slug !== letter.slug && (shelf === 'all' || a.category === shelf));

  return (
    <Page className="insights">
      <PageHero
        eyebrow={t('nav-insights', { defaultValue: 'Insights' })}
        title={t('hb-ins-title', { defaultValue: 'Letters and insights.' })}
        lede={t('hb-ins-lede', {
          defaultValue:
            'The Chair’s letters to our partners, and notes from the teams doing the work. We do not publish forecasts. We publish how we work, and why.',
        })}
        emblem="book"
      />

      <section className="sala sala--porphyry">
        <div className="wrap">
          <Frame className="feature-letter" tone="marble" draw>
            <p className="eyebrow">
              {categoryLabel(t, letter.category)} <span aria-hidden="true">·</span>{' '}
              <time dateTime={letter.iso}>{letter.date}</time>
            </p>
            <h2 className="t-section">
              <CapLink to={`/rmh-capital/insights/${letter.slug}`}>{letter.title}</CapLink>
            </h2>
            <p className="t-lede">{letter.dek}</p>
            <p className="feature-letter-by">
              <span className="script">{letter.author.name}</span>
              <span>{letter.author.title}</span>
            </p>
          </Frame>
        </div>
      </section>

      <section className="sala sala--marble">
        <div className="wrap">
          <div className="shelves" role="group" aria-label={t('hb-ins-shelves', { defaultValue: 'Filter by subject' })}>
            <button type="button" className="shelf" aria-pressed={shelf === 'all'} onClick={() => setShelf('all')}>
              {t('hb-ins-all', { defaultValue: 'All' })}
            </button>
            {INSIGHT_CATEGORIES.map((c) => (
              <button key={c} type="button" className="shelf" aria-pressed={shelf === c} onClick={() => setShelf(c)}>
                {categoryLabel(t, c)}
              </button>
            ))}
          </div>
          {shown.length === 0 ? (
            <p className="t-lede empty">{t('hb-ins-empty', { defaultValue: 'Nothing on this shelf yet.' })}</p>
          ) : (
            <ol className="folios folios--grid">
              {shown.map((a) => (
                <li key={a.slug}>
                  <CapLink to={`/rmh-capital/insights/${a.slug}`} className="folio">
                    <span className="folio-meta">
                      {categoryLabel(t, a.category)} <span aria-hidden="true">·</span>{' '}
                      <time dateTime={a.iso}>{a.date}</time> <span aria-hidden="true">·</span>{' '}
                      {t('hb-ins-minutes', { defaultValue: '{{n}} min read', n: a.minutes })}
                    </span>
                    <span className="folio-title">{a.title}</span>
                    <span className="folio-dek">{a.dek}</span>
                    <span className="folio-by">{a.author.name}</span>
                  </CapLink>
                </li>
              ))}
            </ol>
          )}
        </div>
      </section>

      <section className="sala sala--close">
        <div className="wrap close">
          <h2 className="t-section">{t('hb-ins-close', { defaultValue: 'Want the letter when it is written?' })}</h2>
          <p className="t-lede">
            {t('hb-ins-close-line', {
              defaultValue:
                'Partners and clients receive the Chair’s letter on the first of December. Ask us to add you.',
            })}
          </p>
          <div className="actions">
            <Cta to="/rmh-capital/contact" search={{ type: 'General Inquiry' }}>
              {t('hb-ins-close-cta', { defaultValue: 'Ask for the letter' })}
            </Cta>
          </div>
        </div>
      </section>
    </Page>
  );
}
