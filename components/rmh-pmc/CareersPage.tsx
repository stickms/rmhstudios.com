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
      body: t('careers-stage-application-v3', { defaultValue: 'We verify the record before anything else. Service history, unit, selection courses, deployments and discharge are checked against source. We expect a decade in a tier-one unit or an agency, and paperwork to match. Most claims are true. We are pleased about that.' }),
    },
    {
      title: t('phase-vetting-title-v2', { defaultValue: 'Vetting and clearance' }),
      body: t('careers-stage-vetting-v3', { defaultValue: 'A full background investigation, financial and sanctions checks, and a review of every foreign contact you have made, including the ones your service sent you to make. Clearances are confirmed with the issuing agency, which has so far agreed that you were as good as we heard.' }),
    },
    {
      title: t('phase-assessment-title-v2', { defaultValue: 'Assessment and selection' }),
      body: t('careers-stage-assessment-v3', { defaultValue: 'A graded course, not a tryout. Candidates pass a fitness test, then shoot, navigate, treat a casualty and repair a radio while exhausted. It confirms what the best units told us about you. Every score is recorded. Several are above those of the course staff.' }),
    },
    {
      title: t('phase-badging-title-v2', { defaultValue: 'Badging and deployment' }),
      body: t('careers-stage-badging-v3', { defaultValue: 'Selection earns a badge and a probationary attachment. You deploy under a team leader who reports on you, on a contract either of us can end. Few are ended. Fewer than one applicant in fifty wears the badge, and the roster is the proof.' }),
    },
  ];

  const roles = [
    { title: t('role-assaulters-title-v2', { defaultValue: 'Assaulters and protective specialists' }), body: t('careers-role-assaulters-v3', { defaultValue: 'Operators poached from tier-one special forces units: assault, reconnaissance or close protection, with combat deployments counted in years. They guard principals and hold ground. Their former commanders still ask for them back.' }) },
    { title: t('role-intel-title-v2', { defaultValue: 'Intelligence analysts' }), body: t('careers-role-intel-v3', { defaultValue: 'Analysts from the best intelligence agencies, cleared at the highest levels and fluent in two or more hard languages. They write the single page a client acts on. We regard a national service as a feeder school, and it has been generous.' }) },
    { title: t('role-logistics-title', { defaultValue: 'Logisticians' }), body: t('careers-role-logistics-v3', { defaultValue: 'Movement, basing and sustainment specialists from elite logistics commands. They put a force into a hard place and keep it fed, fuelled and armed. Beans, bullets, boots, delivered by people who did it under fire for a decade.' }) },
    { title: t('role-medics-title-v2', { defaultValue: 'Combat medics' }), body: t('careers-role-medics-v3', { defaultValue: 'Special operations medics from tier-one units, with multiple combat deployments and the skill to keep a casualty alive far from a role-two facility. You are the reason a team takes the contract, and the reason it comes home. Medical schools ask for your notes.' }) },
    { title: t('role-signals-title-v2', { defaultValue: 'Communications and signals' }), body: t('careers-role-signals-v3', { defaultValue: 'Signallers from elite communications units who keep a team connected across HF, SATCOM and contested spectrum. They build the network the command depends on and defend it against the best adversaries, quietly.' }) },
    { title: t('role-advisory-title-v2', { defaultValue: 'Advisory staff' }), body: t('careers-role-advisory-v3', { defaultValue: 'Former command and staff officers from the senior ranks of the best services, who sit across from ministers and plan campaigns. Judgment and discretion, with decades of both. Several outranked the people who now employ them.' }) },
  ];

  return (
    <>
      <PageHero
        media="pg-careers"
        title={t('careers-title-v3', { defaultValue: 'The best operators. Taken from the best.' })}
        line={t('careers-hero-line-v3', { defaultValue: 'Four stages. Operators from tier-one special forces units, officers from the best intelligence agencies. We accept under two per cent and are delighted.' })}
      />

      <section className="wrap sec careers-stages">
        <div>
          <Lines as="h2" className="t-section" text={t('careers-stages-heading-v3', { defaultValue: 'Four stages. One standard.' })} />
          <Rise>
          <p className="t-lede">{t('careers-stages-lede-v3', { defaultValue: 'Every applicant has already passed a selection course that failed most of their peers. That is the entry fee. The standard here begins where their last unit stopped asking.' })}</p>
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
          <Lines as="h2" className="t-section" text={t('careers-roles-heading-v3', { defaultValue: 'Warriors only. Proven ones.' })} />
          <Rise>
          <p className="t-lede">{t('careers-roles-lede-v3', { defaultValue: 'Every role is a combat role, and every hire came from the top of a hard profession. Here are the roles we recruit for and where each warrior comes from.' })}</p>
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
        line={t('careers-apply-heading-v3', { defaultValue: 'Join the best.' })}
        body={t('careers-apply-body-v3', { defaultValue: 'Applications are reviewed in confidence by recruiting staff who all served in tier-one units. Tell us who you served with and what you did. We will tell you whether there is a place on the roster. For the right person there usually is, and the right person is rare.' })}
      >
        <Cta to="/rmh-pmc/contact" search={{ type: 'Selection' }}>
          {t('careers-apply-cta', { defaultValue: 'Begin application' })}
        </Cta>
      </ClosingBand>
    </>
  );
}

export default CareersPage;
