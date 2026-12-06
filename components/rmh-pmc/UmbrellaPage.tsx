/**
 * One capability umbrella: footage hero with the catchphrase under the
 * redaction bars, an intro, a pinned scene that steps through each capability
 * with its own media, the company line, and a way out.
 */
import { useTranslation } from 'react-i18next';
import { Cta, PmcLink, PageHero, SectionRule } from './shared';
import { useUmbrellas } from './capabilities';
import type { UmbrellaId } from './capabilities';
import { UnitCard } from './UnitCard';
import { PinnedSteps } from './motion/PinnedSteps';
import { Rise } from './motion/Rise';

export function UmbrellaPage({ id }: { id: UmbrellaId }) {
  const { t } = useTranslation('c-rmh-pmc');
  const umbrellas = useUmbrellas();
  const umbrella = umbrellas.find((u) => u.id === id) ?? umbrellas[0]!;
  const others = umbrellas.filter((u) => u.id !== umbrella.id);

  return (
    <>
      <PageHero media={umbrella.media} title={umbrella.catchphrase} line={umbrella.name} redact />
      <section className="wrap sec umb-intro">
        <Rise>
          <p className="t-small">{umbrella.owner ?? t('capabilities-no-owner', { defaultValue: 'One command' })}</p>
          <p className="t-heading umb-summary">{umbrella.summary}</p>
        </Rise>
      </section>
      <PinnedSteps
        className="umb-steps"
        steps={umbrella.capabilities.map((c) => ({
          id: c.id,
          media: c.media,
          content: (
            <>
              <h2 className="t-heading umb-name">{c.name}</h2>
              <p className="t-section umb-line">{c.line}</p>
              <p className="t-body umb-body">{c.body}</p>
            </>
          ),
        }))}
      />
      <section className="wrap sec umb-units" aria-labelledby="umb-units-h">
        <h2 id="umb-units-h" className="t-small">
          {t('umbrella-units-heading', { defaultValue: 'Units' })}
        </h2>
        <ul className="unit-grid">
          {umbrella.capabilities.map((c) => (
            <UnitCard key={c.id} unit={c} />
          ))}
        </ul>
      </section>
      <section className="wrap sec umb-close">
        <p className="t-section">{t('company-line', { defaultValue: 'Peace through lethality. Order through strength. RMH PMC.' })}</p>
        <div>
          <Cta to="/rmh-pmc/contact">{t('request-briefing', { defaultValue: 'Request a briefing' })}</Cta>
        </div>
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
    </>
  );
}

export default UmbrellaPage;
