/**
 * Command: the mission under the redaction bars, six doctrine principles as
 * rows on rules, the operations centre, and the ethics section, which is short
 * on purpose. Readable with no script.
 */
import { useTranslation } from 'react-i18next';
import { Cta, PageHero, SectionRule } from './shared';
import { RedactReveal } from './motion/RedactReveal';
import { Rise } from './motion/Rise';
import { Still } from './motion/Still';

export function CommandPage() {
  const { t } = useTranslation('c-rmh-pmc');

  const doctrines = [
    { n: t('d01-title', { defaultValue: 'Unity of Command' }), b: t('command-d01', { defaultValue: 'One commander owns each task end to end. Operators, intelligence and logistics move under a single intent, so nobody on the ground waits on a committee while the situation changes. We tried a committee once. It is in the archive.' }) },
    { n: t('d02-title', { defaultValue: 'Judgment Under Fire' }), b: t('command-d02', { defaultValue: 'We select for people who make the right call when the plan dissolves and the radio fails. Doctrine sets the floor. Trained judgment carries the moment the floor gives way.' }) },
    { n: t('d03-title', { defaultValue: 'Discretion' }), b: t('command-d03', { defaultValue: 'Clients hire us to make a problem quieter, not louder. Identities, movements and methods stay compartmented. The most successful engagements are the ones nobody reads about, which is why we have a Department of Propaganda.' }) },
    { n: t('d04-title', { defaultValue: 'Lawful Force' }), b: t('command-d04', { defaultValue: 'We operate within the laws of armed conflict and the rules of engagement set for each task. Force is a last resort, applied proportionately. Lawful, in this context, is a word we define in-house.' }) },
    { n: t('d05-title', { defaultValue: 'Selection Never Stops' }), b: t('command-d05', { defaultValue: 'A pedigree gets you an interview, not a place. Warriors are reselected before they deploy and assessed continuously after. The standard does not relax once the badge is issued. Nobody has passed it twice either.' }) },
    { n: t('d06-title', { defaultValue: 'Liaison' }), b: t('command-d06', { defaultValue: 'We keep cleared relationships with allied national services, so our work is deconflicted and informed by collection no private firm could generate alone. Ask us who. We will say we cannot say.' }) },
  ];

  return (
    <>
      <PageHero
        media="command"
        title={t('command-title', { defaultValue: 'One command. One standard.' })}
        line={t('command-hero-line', { defaultValue: 'Operators, an intelligence department and a logistics tail under unified control. Our posture is excellent.' })}
        redact
      />

      <section className="wrap sec command-mission">
        <RedactReveal
          as="p"
          className="t-section"
          text={t('command-mission', { defaultValue: 'Organised around the mission, not the invoice.' })}
        />
        <Rise>
          <p className="t-body">
            {t('command-mission-1', { defaultValue: 'Most private security firms are built around what they sell: a guard contract, a training package, a convoy. We built RMH PMC the other way round. Every element exists to serve the mission in front of it and stays under one command until that mission is complete.' })}
          </p>
          <p className="t-body">
            {t('command-mission-2', { defaultValue: 'Operators, analysts and planners answer to the same command, on the same task, at the same tempo. That unity is the product. It lets us apply decisive force with discretion, and know before we act exactly what we are acting on.' })}
          </p>
        </Rise>
      </section>

      <SectionRule />

      <section className="wrap sec command-doctrine">
        <Rise>
          <h2 className="t-section">{t('command-doctrine-heading', { defaultValue: 'Six principles. All binding.' })}</h2>
        </Rise>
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
        <Still media="still-command" ratio="21 / 9" />
      </section>

      <section className="wrap sec command-ops">
        <Rise>
          <p className="t-small command-watch">
            <span className="live-dot" aria-hidden="true" /> {t('goc-watch-v2', { defaultValue: 'Watch, 24/7' })}
          </p>
          <h2 className="t-section">{t('command-ops-heading', { defaultValue: 'One operations centre. Eyes on, around the clock.' })}</h2>
          <p className="t-body">
            {t('command-ops-1', { defaultValue: 'Every deployed element reports to a single global operations centre, manned without interruption. The same room watches the intelligence picture, tracks every team in the field and controls the lift that sustains them.' })}
          </p>
          <p className="t-body">
            {t('command-ops-2', { defaultValue: 'A change in one theatre is a decision in the command, not a surprise on the ground. In Los Sueños the room never went dark. Neither did the curfew.' })}
          </p>
        </Rise>
      </section>

      <SectionRule />

      <section className="wrap sec command-ethics">
        <Rise>
          <h2 className="t-section">{t('s04-heading-command-page', { defaultValue: 'On ethics.' })}</h2>
          <p className="t-heading">{t('s04-lede-command-page', { defaultValue: 'We follow the rules of engagement. All of them.' })}</p>
        </Rise>
      </section>

      <SectionRule />

      <section className="wrap sec command-close">
        <p className="t-section">{t('command-close', { defaultValue: 'We get the last word.' })}</p>
        <div>
          <Cta to="/rmh-pmc/contact">{t('cta-btn', { defaultValue: 'Request a briefing' })}</Cta>
        </div>
      </section>
    </>
  );
}

export default CommandPage;
