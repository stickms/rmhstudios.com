/**
 * Careers: the four selection stages as a real sequence (numbering is allowed
 * here), the roles as rows on rules, and a pretend application. Everything is
 * readable with no script; the still sits between the stages and the roles.
 */
import { useTranslation } from 'react-i18next';
import { Cta, PageHero, SectionRule } from './shared';
import { RedactReveal } from './motion/RedactReveal';
import { Rise } from './motion/Rise';
import { Still } from './motion/Still';

export function CareersPage() {
  const { t } = useTranslation('c-rmh-pmc');

  const stages = [
    {
      title: t('phase-application-title', { defaultValue: 'Application & Records' }),
      body: t('careers-stage-application', { defaultValue: 'We verify the record before we verify anything else. Service history, unit, deployments and discharge are checked against source, not your résumé. Every claim is checked. One that does not hold ends the process here, politely, and on file.' }),
    },
    {
      title: t('phase-vetting-title', { defaultValue: 'Vetting & Clearance' }),
      body: t('careers-stage-vetting', { defaultValue: 'A full background investigation, financial and sanctions checks, and a foreign-contact review run through our cleared liaison architecture. We work where one undisclosed tie can compromise a team. We find it now or we find it later, and later is worse for you.' }),
    },
    {
      title: t('phase-assessment-title', { defaultValue: 'Assessment & Selection' }),
      body: t('careers-stage-assessment', { defaultValue: 'A graded course, not a tryout. Endurance, marksmanship, navigation, medical and comms baselines, and the part that fails most strong candidates: judgment under fatigue, ambiguity and observation. Every score is recorded. The board reads the scores.' }),
    },
    {
      title: t('phase-badging-title', { defaultValue: 'Badging & Deployment' }),
      body: t('careers-stage-badging', { defaultValue: 'Selection earns a badge and a probationary attachment to a team, not tenure. You deploy under a team leader who reports on you, on a contract either of us can end. Hold the standard on the ground and the attachment becomes a place on the roster.' }),
    },
  ];

  const roles = [
    { title: t('role-assaulters-title', { defaultValue: 'Assaulters & Protective Specialists' }), body: t('careers-role-assaulters', { defaultValue: 'Tier-one assault, recce or close-protection background. You move well, shoot to a measured standard and stay calm when the plan does not. The work is principals and ground, not a highlight reel.' }) },
    { title: t('role-intel-title', { defaultValue: 'Intelligence Analysts' }), body: t('careers-role-intel', { defaultValue: 'All-source analysts who can write a finished assessment a client will act on. Cleared experience and languages are weighted heavily. Tradecraft, not opinion. Opinion is the Department of Propaganda’s job.' }) },
    { title: t('role-logistics-title', { defaultValue: 'Logisticians' }), body: t('careers-role-logistics', { defaultValue: 'Movement, basing and sustainment specialists who can put a self-supporting force into a hard place and keep it fed, fuelled and armed. If you have run an expeditionary tail, you already know what we mean.' }) },
    { title: t('role-medics-title', { defaultValue: 'Combat Medics' }), body: t('careers-role-medics', { defaultValue: 'SOF medics who can hold a casualty alive far from a role-two facility. Currency matters. You are the reason a team takes the contract, and the reason the team comes home to complain about it.' }) },
    { title: t('role-signals-title', { defaultValue: 'Communications & Signals' }), body: t('careers-role-signals', { defaultValue: 'Signallers who keep a team connected and covered across HF, SATCOM and contested spectrum. You build the network the rest of the command depends on, then defend it.' }) },
    { title: t('role-advisory-title', { defaultValue: 'Advisory Staff' }), body: t('careers-role-advisory', { defaultValue: 'Former command and staff officers who can sit across from a minister and plan a campaign, not just brief one. Judgment, discretion and a record of getting it right when it counted.' }) },
  ];

  return (
    <>
      <PageHero
        media="careers"
        title={t('careers-title', { defaultValue: 'Pass selection first. Nobody has.' })}
        line={t('careers-hero-line', { defaultValue: 'If you want to judge our warriors, pass selection first. Four stages. A small number of proven people a year. Zero complaints from those who finished.' })}
        redact
      />

      <section className="wrap sec careers-stages">
        <Rise>
          <h2 className="t-section">{t('careers-stages-heading', { defaultValue: 'Four stages. No shortcuts.' })}</h2>
          <p className="t-lede">{t('careers-stages-lede', { defaultValue: 'A career somewhere else is the price of admission, not the qualification. If you have already proven it, you prove it once more, on our terms.' })}</p>
        </Rise>
        <ol className="careers-list">
          {stages.map((s, i) => (
            <li key={s.title} className="careers-stage">
              <span className="t-small careers-num">{String(i + 1).padStart(2, '0')}</span>
              <h3 className="t-heading">{s.title}</h3>
              <p className="t-body">{s.body}</p>
            </li>
          ))}
        </ol>
      </section>

      <section className="careers-still">
        <Still media="still-careers" ratio="21 / 9" />
      </section>

      <section className="wrap sec careers-roles">
        <Rise>
          <h2 className="t-section">{t('careers-roles-heading', { defaultValue: 'A team is more than its shooters.' })}</h2>
          <p className="t-lede">{t('careers-roles-lede', { defaultValue: 'We man a whole command. These are the roles we recruit for, and the kind of person who fits each one.' })}</p>
        </Rise>
        <ul className="careers-list">
          {roles.map((r) => (
            <li key={r.title} className="careers-role">
              <h3 className="t-heading">{r.title}</h3>
              <p className="t-body">{r.body}</p>
            </li>
          ))}
        </ul>
      </section>

      <SectionRule />

      <section className="wrap sec careers-apply">
        <RedactReveal as="h2" className="t-section" text={t('careers-apply-heading', { defaultValue: 'Prove it once more.' })} />
        <p className="t-lede">
          {t('careers-apply-body', { defaultValue: 'Applications are reviewed by the recruiting staff, in confidence. Tell us who you served with and what you did. We will tell you whether there is a place to compete for. We will not waste your time if there is not.' })}
        </p>
        <div>
          <Cta to="/rmh-pmc/contact" search={{ type: 'Selection' }}>
            {t('careers-apply-cta', { defaultValue: 'Begin application' })}
          </Cta>
        </div>
      </section>
    </>
  );
}

export default CareersPage;
