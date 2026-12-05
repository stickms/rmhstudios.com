/**
 * RMH PMC capabilities overview: five large panels, one per umbrella, each a
 * link to its own page. Footage plays on hover in the home rail; here the
 * stills carry the panels so the grid stays quiet.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { COMPANY_LINE, Cta, PageHero, SectionRule } from './shared';
import { useUmbrellas } from './capabilities';
import { Rise } from './motion/Rise';
import { Still } from './motion/Still';

export function CapabilitiesPage() {
  const { t } = useTranslation('c-rmh-pmc');
  const umbrellas = useUmbrellas();
  return (
    <>
      <PageHero
        media="still-capabilities"
        title={t('capabilities-title', { defaultValue: 'Five umbrellas. One command.' })}
        line={t('capabilities-line', {
          defaultValue:
            'Everything we do sits under one of five names. Choose the one that describes your problem. We will bring the others.',
        })}
      />
      <section className="wrap sec">
        <ul className="cap-grid">
          {umbrellas.map((u, i) => (
            <li key={u.id} className={`cap-panel${i === 0 ? ' cap-panel-lead' : ''}`}>
              <Rise>
                <Link to={`/rmh-pmc/capabilities/${u.id}` as '/rmh-pmc'} className="cap-link">
                  <span className="cap-media">
                    <Still media={u.media} fill />
                    <span className="cap-dim" aria-hidden="true" />
                  </span>
                  <span className="cap-copy">
                    <span className="t-small">{u.owner ?? t('capabilities-no-owner', { defaultValue: 'One command' })}</span>
                    <span className="t-heading cap-name link-draw">{u.name}</span>
                    <span className="t-lede cap-catch">{u.catchphrase}</span>
                    <span className="t-body cap-summary">{u.summary}</span>
                  </span>
                </Link>
              </Rise>
            </li>
          ))}
        </ul>
      </section>
      <SectionRule />
      <section className="wrap sec cap-close">
        <p className="t-section">{t('company-line', { defaultValue: COMPANY_LINE })}</p>
        <div>
          <Cta to="/rmh-pmc/contact">{t('request-briefing', { defaultValue: 'Request a briefing' })}</Cta>
        </div>
      </section>
    </>
  );
}

export default CapabilitiesPage;
