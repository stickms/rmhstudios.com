/**
 * RMH Capital — one business (`/rmh-capital/businesses/$id`). Its medallion
 * turns on its pin as the page scrolls; the account of how the business works
 * on marble with an illuminated initial; its figures; its capabilities as a
 * page of the ledger; where it hands a client on to the rest of the firm; its
 * leader's line; and the next and previous stations on the arc.
 */
import { useTranslation } from 'react-i18next';
import { Coffers, Emblem, Medallion, roman } from './ornament';
import { Flip3D } from '@/components/venture-fx';
import { Page } from './motion/Page';
import { AcanthusRule } from './ornament';
import { CapLink, Cta, Figures, Ledger, Quote, SectionHead } from './shared';
import { BUSINESS_IDS, getBusiness } from './content/businesses';
import type { BusinessId } from './content/businesses';

const INQUIRY: Record<BusinessId, string> = {
  'investment-banking': 'Investment Banking',
  markets: 'Markets',
  'corporate-banking': 'Corporate Banking',
  'venture-capital': 'Venture Capital',
  'management-consulting': 'General Inquiry',
  'private-equity': 'General Inquiry',
};

export function BusinessPage({ id }: { id: BusinessId }) {
  const { t } = useTranslation('c-rmh-capital');
  const b = getBusiness(t, id);
  const i = BUSINESS_IDS.indexOf(id);
  const prev = getBusiness(t, BUSINESS_IDS[(i + BUSINESS_IDS.length - 1) % BUSINESS_IDS.length]!);
  const next = getBusiness(t, BUSINESS_IDS[(i + 1) % BUSINESS_IDS.length]!);

  return (
    <Page className="business">
      <header className="bhero">
        <div className="phero-vault" aria-hidden="true">
          <div className="phero-ceiling" data-parallax="0.3">
            <Coffers />
          </div>
        </div>
        <div className="wrap bhero-inner">
          <div className="bhero-copy">
            <p className="eyebrow" data-rise="">
              <CapLink to="/rmh-capital/businesses">{t('nav-businesses', { defaultValue: 'Businesses' })}</CapLink>
              <span aria-hidden="true"> · </span>
              {roman(b.ordinal)} / VI
            </p>
            <h1 className="t-display" data-rise="">
              {b.name}
            </h1>
            {b.alias ? (
              <p className="bhero-alias script" data-rise="">
                {b.alias}
              </p>
            ) : null}
            <p className="bhero-motto" data-rise="">
              {b.motto}
            </p>
            <p className="t-lede" data-rise="">
              {b.lede}
            </p>
          </div>
          <div className="bhero-medal-wrap">
            {/* Effect 6: the struck medal turns over to its reverse, weighty, on hover, focus or tap. */}
            <Flip3D
              className="cap-flip"
              label={t('fx-flip-label', { defaultValue: 'Turn the medal over' })}
              front={
                <span className="cap-flip-face">
                  <Medallion
                    emblem={b.emblem}
                    strike
                    className="bhero-medal"
                    legend={`${b.alias ?? b.name} · ${b.motto} ·`}
                  />
                  <span className="bhero-medal-spin" data-spin="" aria-hidden="true">
                    <Emblem kind={b.emblem} />
                  </span>
                </span>
              }
              back={
                <span className="cap-flip-face cap-flip-back">
                  <span className="cap-reverse">
                    <span className="cap-reverse-num">{roman(b.ordinal)}</span>
                    <span className="cap-reverse-motto">{b.motto}</span>
                    <span className="cap-reverse-name script">{b.alias ?? b.name}</span>
                  </span>
                </span>
              }
            />
          </div>
        </div>
        <AcanthusRule className="phero-rule" />
      </header>

      <section className="sala sala--marble">
        <div className="wrap split">
          <SectionHead
            eyebrow={t('hb-bp-how-eyebrow', { defaultValue: 'How it works' })}
            title={t('hb-bp-how-title', { defaultValue: 'The rules we run it by.' })}
          />
          <div className="prose prose--initial" data-rise="">
            {b.body.map((p, k) => (
              <p key={k}>{p}</p>
            ))}
          </div>
        </div>
        <div className="wrap">
          <Figures figures={b.figures} className="figures--marble" />
        </div>
      </section>

      <section className="sala sala--porphyry">
        <div className="wrap split">
          <SectionHead
            eyebrow={t('hb-bp-caps-eyebrow', { defaultValue: 'Capabilities' })}
            title={t('hb-bp-caps-title', { defaultValue: 'What we do, line by line.' })}
          />
          <Ledger
            caption={t('hb-bp-caps-caption', { defaultValue: '{{name}}: capabilities', name: b.alias ?? b.name })}
            rows={b.capabilities.map((c) => ({ k: c.name, v: c.line }))}
          />
        </div>
      </section>

      <section className="sala sala--marble">
        <div className="wrap split">
          <SectionHead
            eyebrow={t('hb-bp-hand-eyebrow', { defaultValue: 'One firm' })}
            title={t('hb-bp-hand-title', { defaultValue: 'Where it hands a client on.' })}
          />
          <ol className="handoffs" data-rise-group="">
            {b.handoffs.map((h, k) => (
              <li key={k}>
                <span className="handoff-num" aria-hidden="true">
                  {roman(k + 1)}
                </span>
                {h}
              </li>
            ))}
          </ol>
        </div>
      </section>

      <section className="sala sala--porphyry">
        <div className="wrap">
          <Quote text={b.leader.quote} by={`${b.leader.name}, ${b.leader.title}`} />
        </div>
      </section>

      <nav
        className="sala sala--marble neighbours"
        aria-label={t('hb-bp-neighbours', { defaultValue: 'Other businesses' })}
      >
        <div className="wrap neighbours-inner">
          <CapLink to={`/rmh-capital/businesses/${prev.id}`} className="neighbour neighbour--prev" rel="prev">
            <span className="eyebrow">{t('hb-bp-prev', { defaultValue: 'Previous' })}</span>
            <span className="neighbour-name">{prev.alias ?? prev.name}</span>
            <span className="neighbour-motto">{prev.motto}</span>
          </CapLink>
          <CapLink to={`/rmh-capital/businesses/${next.id}`} className="neighbour neighbour--next" rel="next">
            <span className="eyebrow">{t('hb-bp-next', { defaultValue: 'Next' })}</span>
            <span className="neighbour-name">{next.alias ?? next.name}</span>
            <span className="neighbour-motto">{next.motto}</span>
          </CapLink>
        </div>
      </nav>

      <section className="sala sala--close">
        <div className="wrap close">
          <h2 className="t-section">{t('hb-bp-close', { defaultValue: 'Talk to the people who run it.' })}</h2>
          <div className="actions">
            <Cta to="/rmh-capital/contact" search={{ type: INQUIRY[id] }}>
              {t('cta-link-businesses-page', { defaultValue: 'Start a conversation' })}
            </Cta>
            <Cta to="/rmh-capital/businesses" variant="line">
              {t('hb-bp-all', { defaultValue: 'All six businesses' })}
            </Cta>
          </div>
        </div>
      </section>
    </Page>
  );
}
