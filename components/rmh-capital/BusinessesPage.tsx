/**
 * RMH Capital — Businesses, the rotunda. The company arc drawn as a gilt
 * curve with the six stations a client passes (each business at the stage it
 * serves), then the six niches, each with its struck medallion and a door to
 * the business's own page. Each niche keeps the id the old in-page links used
 * (`/rmh-capital/businesses#markets`), so those links still land.
 */
import { useTranslation } from 'react-i18next';
import { Medallion, roman } from './ornament';
import { Cylinder } from '@/components/venture-fx';
import { Page } from './motion/Page';
import { CapLink, Cta, PageHero, SectionHead, cssVars } from './shared';
import { BUSINESS_IDS, getBusiness } from './content/businesses';
import type { BusinessId } from './content/businesses';

/** The order a company meets the businesses in, from first cheque to ownership. */
const ARC: readonly BusinessId[] = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];

export default function BusinessesPage() {
  const { t } = useTranslation('c-rmh-capital');
  const businesses = BUSINESS_IDS.map((id) => getBusiness(t, id));
  const byId = new Map(businesses.map((b) => [b.id, b]));

  return (
    <Page className="businesses">
      <PageHero
        eyebrow={t('nav-businesses', { defaultValue: 'Businesses' })}
        title={t('businesses-headline', { defaultValue: 'Six businesses. One continuous relationship.' })}
        lede={t('businesses-lede-businesses-page', {
          defaultValue:
            'Each business leads in its discipline. Together, they let a client raise, grow, advise, transact, and own — every step ordered along the arc a company travels, from first round to public markets and beyond.',
        })}
        emblem="scales"
      />

      <section className="sala sala--marble">
        <div className="wrap">
          <SectionHead
            eyebrow={t('hb-biz-arc-eyebrow', { defaultValue: 'The arc a company travels' })}
            title={t('hb-biz-arc-title', { defaultValue: 'From the first cheque to the last sale.' })}
            lede={t('hb-biz-arc-lede', {
              defaultValue:
                'A company usually meets our businesses in this order. Nothing obliges it to; each step is a mandate we have to win. The advantage is only that we have been in the room for the others.',
            })}
          />
          <div className="arc">
            <svg
              className="arc-curve"
              viewBox="0 0 1200 260"
              preserveAspectRatio="none"
              aria-hidden="true"
              data-draw=""
            >
              <path d="M20 240C260 40 940 40 1180 240" fill="none" stroke="currentColor" strokeWidth="2" />
              <path d="M20 250C260 50 940 50 1180 250" fill="none" stroke="currentColor" strokeWidth="0.8" />
            </svg>
            <ol className="arc-stations" data-rise-group="">
              {ARC.map((id, i) => {
                const b = byId.get(id)!;
                return (
                  <li key={id} className="arc-station" style={cssVars({ '--i': i })}>
                    <span className="arc-dot" aria-hidden="true" />
                    <span className="arc-stage">{b.motto}</span>
                    <CapLink to={`/rmh-capital/businesses/${id}`} className="arc-name">
                      {b.alias ?? b.name}
                    </CapLink>
                  </li>
                );
              })}
            </ol>
          </div>
        </div>
      </section>

      <section className="sala sala--porphyry cap-ring-sala">
        <div className="wrap">
          {/* Effect 9: the six businesses stand on a ring. Drag or wheel to turn it; arrows step between faces. */}
          <Cylinder
            className="cap-ring"
            label={t('fx-ring-label', { defaultValue: 'The six businesses, on a turning ring' })}
            items={ARC.map((id) => byId.get(id)!)}
            getKey={(b) => b.id}
            faceClassName="cap-ring-face"
            listClassName="cap-ring-list"
            renderItem={(b) => (
              <CapLink to={`/rmh-capital/businesses/${b.id}`} className="cap-ring-card">
                <Medallion emblem={b.emblem} className="cap-ring-medal" legend={`${b.alias ?? b.name} · ${b.motto}`} />
                <span className="niche-num">{roman(b.ordinal)}</span>
                <span className="niche-name">{b.name}</span>
                <span className="niche-motto">{b.motto}</span>
              </CapLink>
            )}
          />
        </div>
        <div className="wrap rotunda" data-rise-group="">
          {businesses.map((b) => (
            <article className="rotunda-niche" id={b.id} key={b.id}>
              <Medallion
                emblem={b.emblem}
                strike
                className="rotunda-medal"
                legend={`${b.alias ?? b.name} · ${b.motto}`}
              />
              <p className="eyebrow">{roman(b.ordinal)} / VI</p>
              <h2 className="t-heading rotunda-name">{b.name}</h2>
              {b.alias ? <p className="rotunda-alias script">{b.alias}</p> : null}
              <p className="rotunda-motto">{b.motto}</p>
              <p className="rotunda-short">{b.short}</p>
              <ul className="rotunda-caps">
                {b.capabilities.map((c) => (
                  <li key={c.name}>{c.name}</li>
                ))}
              </ul>
              <CapLink to={`/rmh-capital/businesses/${b.id}`} className="rotunda-go">
                {t('hb-biz-enter', { defaultValue: 'Enter {{name}}', name: b.alias ?? b.name })}
              </CapLink>
            </article>
          ))}
        </div>
      </section>

      <section className="sala sala--close">
        <div className="wrap close">
          <h2 className="t-section">{t('cta-headline', { defaultValue: 'The advantage is in the connections.' })}</h2>
          <p className="t-lede">
            {t('cta-desc', {
              defaultValue:
                'A founder we back through venture can become a banking client, an advisory client, and a co-investment partner over a decade. Talk to us about where you are on the arc.',
            })}
          </p>
          <div className="actions">
            <Cta to="/rmh-capital/contact">
              {t('cta-link-businesses-page', { defaultValue: 'Start a conversation' })}
            </Cta>
          </div>
        </div>
      </section>
    </Page>
  );
}
