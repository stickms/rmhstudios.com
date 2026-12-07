/**
 * RMH PMC capabilities: the whole roster. The home page shows the five umbrellas
 * on a ring; this page lists every unit under them, one section per umbrella
 * (its name, catchphrase and owner beside the list of its units). Each unit row
 * links to its card on the umbrella's page.
 */
import { useTranslation } from 'react-i18next';
import { ClosingBand, Cta, PmcLink, PageHero } from './shared';
import { useUmbrellas } from './capabilities';
import { Rise } from './motion/Rise';
import { HoverPreview } from './motion/HoverPreview';
import { MEDIA } from './media';

export function CapabilitiesPage() {
  const { t } = useTranslation('c-rmh-pmc');
  const umbrellas = useUmbrellas();
  return (
    <>
      <PageHero
        media="pg-capabilities"
        title={t('capabilities-title-v2', { defaultValue: 'Five umbrellas. Zero apologies.' })}
        line={t('capabilities-line-v2', {
          defaultValue:
            'Everything we do sits under one of five names. Pick the one that matches your problem. Lethality comes with all of them.',
        })}
      />
      {umbrellas.map((u) => (
        <section key={u.id} className="wrap sec roster" aria-labelledby={`roster-${u.id}`}>
          <Rise className="roster-head">
            <h2 id={`roster-${u.id}`} className="t-section">
              <PmcLink to={`/rmh-pmc/capabilities/${u.id}`} className="link-draw">
                {u.name}
              </PmcLink>
            </h2>
            <p className="t-lede roster-catch">{u.catchphrase}</p>
            {u.owner ? <p className="t-small roster-owner">{u.owner}</p> : null}
          </Rise>
          <ul className="roster-list">
            {u.capabilities.map((c) => (
              <li key={c.id}>
                <PmcLink to={`/rmh-pmc/capabilities/${u.id}`} hash={c.id} className="roster-row"
                  data-preview={MEDIA[c.media].poster}
                >
                  <span className="t-heading roster-name">{c.name}</span>
                  <span className="t-body roster-line">{c.line}</span>
                </PmcLink>
              </li>
            ))}
          </ul>
        </section>
      ))}
      <ClosingBand line={t('capabilities-close-v2', { defaultValue: 'Name the problem. We bring the warriors.' })}>
        <Cta to="/rmh-pmc/contact">{t('request-briefing', { defaultValue: 'Request a briefing' })}</Cta>
      </ClosingBand>
      <HoverPreview />
    </>
  );
}

export default CapabilitiesPage;
