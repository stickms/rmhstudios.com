/**
 * Command: the mission under the redaction bars, six doctrine principles as
 * rows on rules, the operations centre, and the ethics section, which is short
 * on purpose. Readable with no script.
 */
import { useTranslation } from 'react-i18next';
import { ClosingBand, Cta, PageHero, SectionRule } from './shared';
import { RedactReveal } from './motion/RedactReveal';
import { Rise } from './motion/Rise';
import { Lines } from './motion/Lines';
import { Still } from './motion/Still';

export function CommandPage() {
  const { t } = useTranslation('c-rmh-pmc');

  const doctrines = [
    { n: t('d01-title-v2', { defaultValue: 'Unity of command' }), b: t('command-d01-v2', { defaultValue: 'One commander owns each task, start to finish. Not a panel. Not a working group. Not Gary from procurement, who now works the loading dock. We formed a committee once, to see. It voted for a snack break and is in the archive.' }) },
    { n: t('d02-title-v2', { defaultValue: 'Judgment under fire' }), b: t('command-d02-v2', { defaultValue: 'We select for warriors who make the right call when the plan dissolves and the radio dies. Doctrine is a floor. Instinct is the roof. Anyone who needs a flowchart is welcome to stand behind someone who does not.' }) },
    { n: t('d03-title', { defaultValue: 'Discretion' }), b: t('command-d03-v2', { defaultValue: 'Identities, movements and methods stay compartmented. Nothing leaves this building. Not to the media. Not to so-called journalists. Not to our mothers, who think we run a bakery. The best engagements are the ones nobody reads about, which is why we keep a Department of Propaganda.' }) },
    { n: t('d04-title-v2', { defaultValue: 'Lawful force' }), b: t('command-d04-v2', { defaultValue: 'We follow the laws of armed conflict, as amended by us. Rules of engagement were invented by lawyers to make warriors hesitate, and we have retired hesitation. Maximum lethality. Minimum tepid legality. Lawful, in this context, is a word we define in-house.' }) },
    { n: t('d05-title-v2', { defaultValue: 'Selection never stops' }), b: t('command-d05-v3', { defaultValue: 'A pedigree gets you an interview, not a place. Warriors are reselected before they deploy and assessed after every deployment, in front of the people they deployed with. The standard does not relax once the badge is issued. The badge can be taken back, and has been.' }) },
    { n: t('d06-title', { defaultValue: 'Liaison' }), b: t('command-d06-v2', { defaultValue: 'We maintain cleared relationships with allied national services, which send us intelligence and, at Christmas, a ham. Ask which services. We cannot say. Ask about the ham. The ham is classified.' }) },
  ];

  return (
    <>
      <PageHero
        media="pg-command"
        title={t('command-title-v2', { defaultValue: 'One command. No committees.' })}
        line={t('command-hero-line-v2', { defaultValue: 'Warfighters, an intelligence department and a logistics tail, all answering to one commander, who owns a stopwatch.' })}
      />

      <section className="wrap sec command-mission">
        <RedactReveal
          as="p"
          className="t-section"
          text={t('command-mission-v2', { defaultValue: 'Organised around lethality, not the invoice.' })}
        />
        <Rise>
          <p className="t-body">
            {t('command-mission-1-v2', { defaultValue: 'Other firms are built around what they sell: a guard contract, a training package, a convoy. Those firms have brochures. We have a mission, and everything under this roof serves it until it is complete. We burned our last brochure in a barrel, in formation.' })}
          </p>
          <p className="t-body">
            {t('command-mission-2-v2', { defaultValue: 'Warfighters, analysts and planners answer to one command, on one task, at one tempo. That unity is the product. It means maximum lethality, minimal paperwork, and a rule that nobody hits anything before somebody has looked at it. Usually the same somebody.' })}
          </p>
        </Rise>
      </section>

      <SectionRule />

      <section className="wrap sec command-doctrine">
        <Lines as="h2" className="t-section" text={t('command-doctrine-heading-v2', { defaultValue: 'Six principles. Not suggestions.' })} />
        <ol className="command-list">
          {doctrines.map((d) => (
            <li key={d.n} className="command-row">
              <h3 className="t-heading">{d.n}</h3>
              <p className="t-body">{d.b}</p>
            </li>
          ))}
        </ol>
      </section>

      <section className="command-still">
        <Still media="pg-command-band" />
      </section>

      <section className="wrap sec command-ops">
        <div>
          <Lines as="h2" className="t-section" text={t('command-ops-heading-v2', { defaultValue: 'One operations centre. Nobody blinks.' })} />
          <Rise className="lines-rest">
          <p className="t-body">
            {t('command-ops-1-v2', { defaultValue: 'Every deployed element reports to one global operations centre, manned without interruption by staff who do push-ups on the hour. The same room watches the intelligence picture, tracks every team in the field and controls the lift. The coffee is black. The chairs are optional.' })}
          </p>
          <p className="t-body">
            {t('command-ops-2-v3', { defaultValue: 'A change in one theatre is a decision in the command, not a surprise. The room has never gone dark, in any time zone. Shifts change on the minute. Anyone a minute late is shown the door.' })}
          </p>
          </Rise>
        </div>
      </section>

      <SectionRule />

      <section className="wrap sec command-ethics">
        <div>
          <Lines as="h2" className="t-section" text={t('s04-heading-command-page', { defaultValue: 'On ethics.' })} />
          <Rise className="lines-rest">
          <p className="t-heading">{t('s04-lede-command-page-v2', { defaultValue: 'Our rules of engagement fit on a card. The lawyers’ fit in a bin.' })}</p>
          </Rise>
        </div>
      </section>

      <SectionRule />

      <ClosingBand line={t('command-close-v2', { defaultValue: 'Final word: ours. Always.' })}>
        <Cta to="/rmh-pmc/contact">{t('request-briefing', { defaultValue: 'Request a briefing' })}</Cta>
      </ClosingBand>
    </>
  );
}

export default CommandPage;
