/**
 * RMH PMC capabilities overview: five large panels, one per umbrella, each a
 * link to its own page. Stacked as a list by default; with motion allowed the
 * five stand on a draggable 3D cylinder (`Cylinder`). Footage plays on hover in
 * the home rail; here the stills carry the panels so it stays quiet.
 */
import { useTranslation } from 'react-i18next';
import { Cta, PmcLink, PageHero, SectionRule } from './shared';
import { useUmbrellas } from './capabilities';
import { Cylinder } from './motion/Cylinder';
import { Still } from './motion/Still';

export function CapabilitiesPage() {
  const { t } = useTranslation('c-rmh-pmc');
  const umbrellas = useUmbrellas();
  return (
    <>
      <PageHero
        media="pg-capabilities"
        title={t('capabilities-title', { defaultValue: 'Five umbrellas. One command.' })}
        line={t('capabilities-line', {
          defaultValue:
            'Everything we do sits under one of five names. Choose the one that describes your problem. We will bring the others.',
        })}
      />
      <section className="wrap sec">
        <Cylinder
          listClassName="cap-grid"
          items={umbrellas.map((u, i) => ({
            id: u.id,
            className: `cap-panel${i === 0 ? ' cap-panel-lead' : ''}`,
            node: (
              <PmcLink to={`/rmh-pmc/capabilities/${u.id}`} className="cap-link">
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
              </PmcLink>
            ),
          }))}
        />
      </section>
      <SectionRule />
      <section className="wrap sec cap-close">
        <p className="t-section">{t('company-line', { defaultValue: 'Peace through lethality. Order through strength. RMH PMC.' })}</p>
        <div>
          <Cta to="/rmh-pmc/contact">{t('request-briefing', { defaultValue: 'Request a briefing' })}</Cta>
        </div>
      </section>
    </>
  );
}

export default CapabilitiesPage;
