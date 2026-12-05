/**
 * One capability umbrella: footage hero with the catchphrase under the
 * redaction bars, an intro, a pinned scene that steps through each capability
 * with its own media, a still strip (Special Operations: the dark SWAT
 * stills), the company line, and a way out.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { COMPANY_LINE, Cta, PageHero, SectionRule } from './shared';
import { UMBRELLA_IDS, useUmbrellas } from './capabilities';
import type { UmbrellaId } from './capabilities';
import type { PmcMediaId } from './media';
import { PinnedSteps } from './motion/PinnedSteps';
import { Rise } from './motion/Rise';
import { Still } from './motion/Still';

/** Stills for the strip under the pinned scene; Special Operations uses the SWAT set. */
const STRIP: Record<UmbrellaId, PmcMediaId[]> = {
  'special-operations': ['swat-3', 'swat-5', 'swat-6', 'swat-2'],
  intelligence: ['still-newsroom'],
  influence: ['still-contact'],
  'protective-services': ['swat-6'],
  'sovereign-solutions': ['still-capabilities'],
};

export function UmbrellaPage({ id }: { id: UmbrellaId }) {
  const { t } = useTranslation('c-rmh-pmc');
  const umbrellas = useUmbrellas();
  const umbrella = umbrellas.find((u) => u.id === id) ?? umbrellas[0]!;
  const strip = STRIP[umbrella.id];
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
      <section className={`umb-strip umb-strip-${strip.length > 1 ? 'many' : 'one'}`}>
        {strip.map((m) => (
          <Still key={m} media={m} ratio={strip.length > 1 ? '3 / 4' : '21 / 9'} />
        ))}
      </section>
      <section className="wrap sec umb-close">
        <p className="t-section">{t('company-line', { defaultValue: COMPANY_LINE })}</p>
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
              <Link to={`/rmh-pmc/capabilities/${u.id}` as '/rmh-pmc'} className="t-heading link-draw">
                {u.name}
              </Link>
            </li>
          ))}
        </ul>
      </nav>
    </>
  );
}

export { UMBRELLA_IDS };
export default UmbrellaPage;
