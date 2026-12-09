/**
 * RMH Capital, Careers. A tape of five screens: the lead (the claim, a picture and two doors to the apply action),
 * six places to start, the three programs side by side, what to expect (four numbered steps, one row each), and what
 * we offer beside the apply action. Every way in leads to an application page (`ApplyPage.tsx`): the two doors, the
 * program names and the two buttons on the last screen. The twist is the firm itself: one platform, so an analyst can move between
 * businesses; the lede is the only place that says so. No screen scrolls or pins.
 *
 * design.md: section 1 (every screen full, nothing under the bar), section 3 (page title rc-t-display, section
 * openers rc-t-section in Ink, item names rc-t-title), section 6 (one claim once; no invented duration), section 8
 * (the existing photo, re-cropped).
 */
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { businessName } from './content/businesses';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';
import { Plate } from './ui/Plate';

/** The six businesses in the order the arc draws them. */
const START_IDS = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
] as const;

export default function CareersPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();

  const doors = [
    {
      id: 'students',
      name: t('ax-careers-door-students', { defaultValue: 'Students and graduates' }),
      line: t('ax-careers-door-students-line', { defaultValue: 'Internships and analyst roles' }),
    },
    {
      id: 'experienced',
      name: t('ax-careers-door-experienced', { defaultValue: 'Experienced hires' }),
      line: t('ax-careers-door-experienced-line', { defaultValue: 'Roles in every business' }),
    },
  ];

  const starts = {
    'venture-capital': t('ax-careers-start-vc', { defaultValue: 'Early-stage capital and an accelerator.' }),
    'corporate-banking': t('ax-careers-start-cb', { defaultValue: 'Credit, structured lending and treasury.' }),
    'investment-banking': t('ax-careers-start-ib', { defaultValue: 'Mergers, acquisitions, listings and financings.' }),
    markets: t('ax-careers-start-markets', { defaultValue: 'Sales, trading and research.' }),
    'management-consulting': t('ax-careers-start-mc', { defaultValue: 'Strategy, operations and transformation advice.' }),
    'private-equity': t('ax-careers-start-pe-r4', { defaultValue: 'Growth equity and affordable housing.' }),
  };

  const labels = {
    who: t('ax-careers-term-for', { defaultValue: 'For' }),
    what: t('ax-careers-term-work', { defaultValue: 'Work' }),
    when: t('ax-careers-term-when', { defaultValue: 'When' }),
  };

  const programs = [
    {
      id: 'campus',
      to: '/rmh-capital/careers/apply/students' as const,
      program: 'campus',
      name: t('ax-careers-prog-campus-r4', { defaultValue: 'Students and graduates' }),
      who: t('ax-careers-prog-campus-who-r3', { defaultValue: 'University students in their last two years' }),
      what: t('ax-careers-prog-campus-what-r3', { defaultValue: 'Summer internship, then a two-year analyst program' }),
      when: t('ax-careers-prog-campus-when-r3', { defaultValue: 'From September. Internships start in June.' }),
    },
    {
      id: 'experienced',
      to: '/rmh-capital/careers/apply/experienced' as const,
      program: undefined,
      name: t('ax-careers-prog-experienced', { defaultValue: 'Experienced hires' }),
      who: t('ax-careers-prog-experienced-who-r3', { defaultValue: 'Bankers, investors and consultants' }),
      what: t('ax-careers-prog-experienced-what-r3', { defaultValue: 'A team in one business' }),
      when: t('ax-careers-prog-experienced-when-r3', { defaultValue: 'All year' }),
    },
    {
      id: 'engineering',
      to: '/rmh-capital/careers/apply/students' as const,
      program: 'engineering',
      name: t('ax-careers-prog-engineering', { defaultValue: 'Engineering' }),
      who: t('ax-careers-prog-engineering-who-r3', { defaultValue: 'Engineers, data scientists and designers' }),
      what: t('ax-careers-prog-engineering-what-r4', {
        defaultValue: 'The firm’s client record and trading systems',
      }),
      when: t('ax-careers-prog-engineering-when-r3', { defaultValue: 'All year. Graduates join in September.' }),
    },
  ];

  const steps = [
    {
      id: 'application',
      name: t('ax-careers-step-application', { defaultValue: 'Application' }),
      body: t('ax-careers-step-application-body-r3', { defaultValue: 'Your record and one page on a decision.' }),
      long: t('ax-careers-step-application-long-r3', { defaultValue: 'Up to three weeks' }),
    },
    {
      id: 'case',
      name: t('ax-careers-step-case', { defaultValue: 'Case interview' }),
      body: t('ax-careers-step-case-body-r3', { defaultValue: 'A live problem from your business.' }),
      long: t('ax-careers-step-case-long-r3', { defaultValue: 'Ninety minutes' }),
    },
    {
      id: 'final',
      name: t('ax-careers-step-final', { defaultValue: 'Final interviews' }),
      body: t('ax-careers-step-final-body-r3', { defaultValue: 'Meetings in your business and in another.' }),
      long: t('ax-careers-step-final-long-r3', { defaultValue: 'One day' }),
    },
    {
      id: 'offer',
      name: t('ax-careers-step-offer', { defaultValue: 'Offer' }),
      body: t('ax-careers-step-offer-body-r3', { defaultValue: 'A call, then a written offer.' }),
      long: t('ax-careers-step-offer-long-r3', { defaultValue: 'Within a week' }),
    },
  ];

  const offer = [
    {
      id: 'pay',
      title: t('ax-careers-offer-pay', { defaultValue: 'Pay' }),
      body: t('ax-careers-offer-pay-body-r5', { defaultValue: 'Published salary bands for every role.' }),
    },
    {
      id: 'training',
      title: t('ax-careers-offer-training', { defaultValue: 'Training' }),
      body: t('ax-careers-offer-training-body-r5', { defaultValue: 'Training in your first weeks, then a mentor.' }),
    },
    {
      id: 'responsibility',
      title: t('ax-careers-offer-responsibility-r5', { defaultValue: 'Responsibility' }),
      body: t('ax-careers-offer-responsibility-body-r5', { defaultValue: 'Real work with clients from the start.' }),
    },
  ];

  return (
    <Tape axis={{ label: axes.careers }} className="rc-careers">
      {/* 1. The lead: the claim, two doors to the apply action, and a picture of people at work. */}
      <Panel
        size="screen"
        className="rc-careers-lead"
        labelledBy="rc-careers-title"
        tick={t('ax-careers-tick-lead', { defaultValue: 'Overview' })}
      >
        <div className="rc-careers-lead-text">
          <div className="rc-careers-claim">
            <Ink as="h1" id="rc-careers-title" className="rc-t-display rc-careers-h1">
              {t('ax-careers-title-b', { defaultValue: 'Careers' })}
            </Ink>
            <p className="rc-t-body rc-careers-lede">
              {t('ax-careers-lede-r3', {
                defaultValue: 'Start in one of six businesses. Move to another when you are ready.',
              })}
            </p>
          </div>
          <ul className="rc-careers-doors">
            {doors.map((d) => (
              <li key={d.id}>
                <CapLink to={`/rmh-capital/careers/apply/${d.id}`} className="rc-careers-door">
                  <span className="rc-t-title rc-careers-door-name">{d.name}</span>
                  <span className="rc-t-body rc-careers-door-line">{d.line}</span>
                </CapLink>
              </li>
            ))}
          </ul>
        </div>
        <div className="rc-careers-pic">
          <Plate
            name="photo-careers"
            alt={t('ax-careers-photo-alt-r5', {
              defaultValue: 'Two people standing by the glass entrance doors of a large, bright lobby.',
            })}
            sizes="(min-width: 820px) 46vw, 92vw"
            loading="eager"
            className="rc-careers-plate"
          />
        </div>
      </Panel>

      {/* 2. Six places to start, in the order of the arc. */}
      <Panel
        size="screen"
        className="rc-careers-starts"
        labelledBy="rc-careers-starts-title"
        tick={t('ax-careers-tick-starts-r4', { defaultValue: 'Six places to start' })}
      >
        <Ink as="h2" id="rc-careers-starts-title" className="rc-t-section">
          {t('ax-careers-starts-heading', { defaultValue: 'Six places to start' })}
        </Ink>
        <ul className="rc-careers-start-list">
          {START_IDS.map((id) => (
            <li key={id} className="rc-careers-start">
              <CapLink to={`/rmh-capital/businesses/${id}`} className="rc-t-title rc-careers-start-name">
                {businessName(t, id)}
              </CapLink>
              <p className="rc-t-body">{starts[id]}</p>
            </li>
          ))}
        </ul>
      </Panel>

      {/* 3. Programs: three columns, who it is for, the work, when to apply. */}
      <Panel
        size="screen"
        className="rc-careers-progs"
        labelledBy="rc-careers-progs-title"
        tick={t('ax-careers-tick-programs', { defaultValue: 'Programs' })}
      >
        <Ink as="h2" id="rc-careers-progs-title" className="rc-t-section">
          {t('ax-careers-programs', { defaultValue: 'Programs' })}
        </Ink>
        <div className="rc-careers-prog-row">
          {programs.map((p) => (
            <section key={p.id} className="rc-careers-prog" aria-labelledby={`rc-careers-prog-${p.id}`}>
              <h3 id={`rc-careers-prog-${p.id}`} className="rc-t-title">
                <CapLink to={p.to} search={{ program: p.program }} className="rc-careers-prog-link">
                  {p.name}
                </CapLink>
              </h3>
              <dl className="rc-careers-facts">
                <div>
                  <dt className="rc-t-body">{labels.who}</dt>
                  <dd className="rc-t-body">{p.who}</dd>
                </div>
                <div>
                  <dt className="rc-t-body">{labels.what}</dt>
                  <dd className="rc-t-body">{p.what}</dd>
                </div>
                <div>
                  <dt className="rc-t-body">{labels.when}</dt>
                  <dd className="rc-t-body">{p.when}</dd>
                </div>
              </dl>
            </section>
          ))}
        </div>
      </Panel>

      {/* 4. What to expect: four numbered steps in one row. */}
      <Panel
        size="screen"
        className="rc-careers-process"
        labelledBy="rc-careers-process-title"
        tick={t('ax-careers-tick-expect', { defaultValue: 'What to expect' })}
      >
        <Ink as="h2" id="rc-careers-process-title" className="rc-t-section">
          {t('ax-careers-expect', { defaultValue: 'What to expect' })}
        </Ink>
        <ol className="rc-careers-steps">
          {steps.map((s, i) => (
            <li key={s.id} className="rc-careers-step">
              <span className="rc-careers-n" aria-hidden="true">
                {i + 1}
              </span>
              <h3 className="rc-t-title">
                <span className="rc-visually-hidden">{`${i + 1}. `}</span>
                {s.name}
              </h3>
              <p className="rc-t-body">{s.body}</p>
              <p className="rc-t-body rc-careers-long">{s.long}</p>
            </li>
          ))}
        </ol>
      </Panel>

      {/* 5. What we offer and the apply action, two halves of one screen. */}
      <Panel
        size="screen"
        className="rc-careers-close"
        labelledBy="rc-careers-offer-title"
        tick={t('ax-careers-tick-offer-r4', { defaultValue: 'What we offer' })}
      >
        <div className="rc-careers-offer">
          <Ink as="h2" id="rc-careers-offer-title" className="rc-t-section">
            {t('ax-careers-offer', { defaultValue: 'What we offer' })}
          </Ink>
          <dl className="rc-careers-offer-list">
            {offer.map((o) => (
              <div key={o.id} className="rc-careers-offer-item">
                <dt className="rc-t-title">{o.title}</dt>
                <dd className="rc-t-body">{o.body}</dd>
              </div>
            ))}
          </dl>
        </div>
        <section className="rc-careers-apply" aria-labelledby="rc-careers-apply-title">
          <Ink as="h2" id="rc-careers-apply-title" className="rc-t-section">
            {t('ax-careers-apply', { defaultValue: 'Apply' })}
          </Ink>
          <p className="rc-t-title rc-careers-apply-body">
            {t('ax-careers-apply-body-r7', { defaultValue: 'We reply within three weeks.' })}
          </p>
          <div className="rc-actions rc-careers-apply-cta">
            <Cta to="/rmh-capital/careers/apply/students" hero>
              {t('ax-careers-apply-students', { defaultValue: 'Students' })}
            </Cta>
            <Cta to="/rmh-capital/careers/apply/experienced" variant="line">
              {t('ax-careers-apply-experienced', { defaultValue: 'Experienced hires' })}
            </Cta>
          </div>
        </section>
      </Panel>
    </Tape>
  );
}
