/**
 * Careers: the four selection stages as a real sequence (numbering is allowed
 * here), the roles as rows on rules, and a pretend application. Everything is
 * readable with no script; the still sits between the stages and the roles.
 */
import { useTranslation } from 'react-i18next';
import { ClosingBand, Cta, PageHero, SectionRule } from './shared';
import { Rise } from './motion/Rise';
import { Lines } from './motion/Lines';
import { Still } from './motion/Still';

export function CareersPage() {
  const { t } = useTranslation('c-rmh-pmc');

  const stages = [
    {
      title: t('phase-application-title-v2', { defaultValue: 'Application and records' }),
      body: t('careers-stage-application-v2', { defaultValue: 'We verify the record before anything else. Service history, unit, deployments and discharge are checked against source, not your résumé. Résumés are for consultants. One claim that does not hold ends the process here, politely, and on file.' }),
    },
    {
      title: t('phase-vetting-title-v2', { defaultValue: 'Vetting and clearance' }),
      body: t('careers-stage-vetting-v2', { defaultValue: 'A full background investigation, financial and sanctions checks, and a review of every foreign contact you have ever had, including the neighbour. One undisclosed tie can compromise a team. We find it now or we find it later. Later involves the Department of Internal Intelligence and a very long clipboard.' }),
    },
    {
      title: t('phase-assessment-title-v2', { defaultValue: 'Assessment and selection' }),
      body: t('careers-stage-assessment-v2', { defaultValue: 'A graded course, not a tryout. Run, shoot, navigate, patch a wound, fix a radio, then do pull-ups until the board says stop. The board has not said stop. Judgment under fatigue is the part that fails strong candidates. Every score is recorded. Soft hands are noted.' }),
    },
    {
      title: t('phase-badging-title-v2', { defaultValue: 'Badging and deployment' }),
      body: t('careers-stage-badging-v2', { defaultValue: 'Selection earns a badge and a probationary attachment, not tenure. You deploy under a team leader who reports on you, on a contract either of us can end. The badge is heavy. Wear it on a pressed shirt. Hold the standard and the attachment becomes a place on the roster.' }),
    },
  ];

  const roles = [
    { title: t('role-assaulters-title-v2', { defaultValue: 'Assaulters and protective specialists' }), body: t('careers-role-assaulters-v2', { defaultValue: 'Tier-one assault, recce or close-protection background. Fast, accurate and calm when the plan collapses. The work is principals and ground. Highlight reels are for people who need a camera.' }) },
    { title: t('role-intel-title-v2', { defaultValue: 'Intelligence analysts' }), body: t('careers-role-intel-v2', { defaultValue: 'All-source analysts who write one page a client will act on. Not forty slides. PowerPoint is banned. Cleared experience and languages count heavily. Tradecraft, not opinion. Opinion is the Department of Propaganda’s job.' }) },
    { title: t('role-logistics-title', { defaultValue: 'Logisticians' }), body: t('careers-role-logistics-v2', { defaultValue: 'Movement, basing and sustainment specialists who can put a force into a hard place and keep it fed, fuelled and armed. Beans, bullets, boots. In that order, and nobody gets the order wrong twice.' }) },
    { title: t('role-medics-title-v2', { defaultValue: 'Combat medics' }), body: t('careers-role-medics-v2', { defaultValue: 'SOF medics who can keep a casualty alive far from a role-two facility. Currency matters. You are the reason a team takes the contract, and the reason it comes home to complain. Must carry the casualty and the casualty’s kit. Weak backs need not apply.' }) },
    { title: t('role-signals-title-v2', { defaultValue: 'Communications and signals' }), body: t('careers-role-signals-v2', { defaultValue: 'Signallers who keep a team connected across HF, SATCOM and contested spectrum. You build the network the command depends on, then defend it from anyone with a phone and an opinion.' }) },
    { title: t('role-advisory-title-v2', { defaultValue: 'Advisory staff' }), body: t('careers-role-advisory-v2', { defaultValue: 'Former command and staff officers who can sit across from a minister and plan a campaign, not just brief one. Judgment, discretion, and a waist smaller than your rank. We measure both.' }) },
  ];

  return (
    <>
      <PageHero
        media="pg-careers"
        title={t('careers-title-v2', { defaultValue: 'Standards are back. Nobody has passed.' })}
        line={t('careers-hero-line-v2', { defaultValue: 'Four stages. Clean-shaven. Fit. On time. We take a small number of proven people a year, and so far that number is zero. Complaints from finishers: none.' })}
      />

      <section className="wrap sec careers-stages">
        <div>
          <Lines as="h2" className="t-section" text={t('careers-stages-heading-v2', { defaultValue: 'Four stages. No excuses.' })} />
          <Rise>
          <p className="t-lede">{t('careers-stages-lede-v2', { defaultValue: 'Your last unit does not impress us. Your last unit had meetings. If you have already proven it, you prove it again, here, at 05:00, with a clean shave.' })}</p>
          </Rise>
        </div>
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
        <Still media="pg-careers-band" />
      </section>

      <section className="wrap sec careers-roles">
        <div>
          <Lines as="h2" className="t-section" text={t('careers-roles-heading-v2', { defaultValue: 'Everyone here is a warrior.' })} />
          <Rise>
          <p className="t-lede">{t('careers-roles-lede-v2', { defaultValue: 'Every role is a combat role, even the one with the spreadsheets. Here are the roles we recruit for, and the standard each meets.' })}</p>
          </Rise>
        </div>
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

      <ClosingBand
        as="h2"
        line={t('careers-apply-heading-v2', { defaultValue: 'Prove it. Again.' })}
        body={t('careers-apply-body-v2', { defaultValue: 'Applications are reviewed in confidence by recruiting staff who run five miles before breakfast. Tell us who you served with and what you did. We will tell you whether there is a place to compete for. If there is not, we will say so by 06:00.' })}
      >
        <Cta to="/rmh-pmc/contact" search={{ type: 'Selection' }}>
          {t('careers-apply-cta', { defaultValue: 'Begin application' })}
        </Cta>
      </ClosingBand>
    </>
  );
}

export default CareersPage;
