/**
 * One capability umbrella: footage hero with the catchphrase under the
 * redaction bars, an intro, one flip card per unit (picture and name on the
 * front, its line and description on the back), the company line, and a way out.
 */
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ClosingBand, Cta, PmcLink, PageHero, SectionRule } from './shared';
import { useUmbrellas } from './capabilities';
import type { UmbrellaId } from './capabilities';
import { UnitCard } from './UnitCard';
import { Rise } from './motion/Rise';
import { ScrollTrigger } from './motion/gsap';
import { prefersReducedMotion } from './motion/prefers';

export function UmbrellaPage({ id }: { id: UmbrellaId }) {
  const { t } = useTranslation('c-rmh-pmc');
  const umbrellas = useUmbrellas();
  const umbrella = umbrellas.find((u) => u.id === id) ?? umbrellas[0]!;
  const [armed, setArmed] = useState(false);
  useEffect(() => {
    setArmed(!prefersReducedMotion());
  }, []);
  // The stacked cards became one cell each: every trigger below was measured against the taller list.
  // The refresh cancels the router's scroll to a unit's hash, and the unit has moved anyway, so land it again.
  useEffect(() => {
    if (!armed) return;
    ScrollTrigger.refresh();
    const id = decodeURIComponent(window.location.hash.slice(1));
    if (id) document.getElementById(id)?.scrollIntoView();
  }, [armed]);
  const others = umbrellas.filter((u) => u.id !== umbrella.id);

  return (
    <>
      <PageHero media={umbrella.media} title={umbrella.catchphrase} line={umbrella.name} redact />
      <section className="wrap sec umb-intro">
        <Rise>
          {umbrella.owner ? <p className="t-small">{umbrella.owner}</p> : null}
          <p className="t-heading umb-summary">{umbrella.summary}</p>
        </Rise>
      </section>
      <section className="wrap sec umb-units" aria-label={t('umbrella-units-heading', { defaultValue: 'Units' })}>
        <ul className="unit-grid">
          {umbrella.capabilities.map((c) => (
            <UnitCard key={c.id} unit={c} armed={armed} />
          ))}
        </ul>
      </section>
      <SectionRule />
      <nav className="wrap sec umb-others" aria-label={t('umbrella-others-label', { defaultValue: 'Other capabilities' })}>
        <h2 className="t-small">{t('umbrella-others-heading', { defaultValue: 'Other capabilities' })}</h2>
        <ul className="umb-others-list">
          {others.map((u) => (
            <li key={u.id}>
              <PmcLink to={`/rmh-pmc/capabilities/${u.id}`} className="t-heading link-draw">
                {u.name}
              </PmcLink>
            </li>
          ))}
        </ul>
      </nav>
      <ClosingBand line={t('capabilities-close-v2', { defaultValue: 'Name the problem. We bring the warriors.' })}>
        <Cta to="/rmh-pmc/contact">{t('request-briefing', { defaultValue: 'Request a briefing' })}</Cta>
      </ClosingBand>
    </>
  );
}

export default UmbrellaPage;
