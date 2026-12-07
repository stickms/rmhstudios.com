/**
 * RMH Capital, Careers. x is the page's own sequence: why here, the four ways in, how hiring goes, what we offer,
 * where to apply. The hiring steps are a real sequence, so they are numbered and sit on one line that runs through
 * the four panels, a node at each step. Server HTML is the whole page; the only motion is the kit's scroll-driven CSS.
 */
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { Cta } from './ui/Cta';
import { Prose } from './ui/Prose';

export default function CareersPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();

  const ways = [
    {
      id: 'analyst',
      title: t('analyst-programs-title', { defaultValue: 'Analyst Programs' }),
      body: t('analyst-programs-body', {
        defaultValue:
          'Our flagship entry point. Analysts join a business, take on real responsibility early, and learn the platform from the inside through structured training and senior mentorship.',
      }),
    },
    {
      id: 'campus',
      title: t('campus-recruiting-title', { defaultValue: 'Campus Recruiting' }),
      body: t('campus-recruiting-body', {
        defaultValue:
          'Internships and graduate roles for students ready to test themselves against the best. We recruit for curiosity and judgment as much as for résumés.',
      }),
    },
    {
      id: 'experienced',
      title: t('experienced-professionals-title', { defaultValue: 'Experienced Professionals' }),
      body: t('experienced-professionals-body', {
        defaultValue:
          'For people who have built a track record and want a platform that lets them bring more to every client. We hire across all six businesses and corporate functions.',
      }),
    },
    {
      id: 'engineering',
      title: t('engineering-technology-title', { defaultValue: 'Engineering & Technology' }),
      body: t('engineering-technology-body', {
        defaultValue:
          'The platform runs on the systems our engineers build — shared client data, real-time risk, and the tools our teams use every day. Technology is a first-class discipline here.',
      }),
    },
  ];
  const offer = [
    {
      title: t('value-ownership-title', { defaultValue: 'Ownership' }),
      body: t('value-ownership-body', { defaultValue: 'Real responsibility early, and the autonomy to act on it.' }),
    },
    {
      title: t('value-mentorship-title', { defaultValue: 'Mentorship' }),
      body: t('value-mentorship-body', {
        defaultValue: 'Senior people who invest in how you think, not just what you produce.',
      }),
    },
    {
      title: t('value-mobility-title', { defaultValue: 'Mobility' }),
      body: t('value-mobility-body', { defaultValue: 'Move across businesses and markets as your interests grow.' }),
    },
    {
      title: t('value-long-term-title', { defaultValue: 'The long term' }),
      body: t('value-long-term-body-careers-page', {
        defaultValue: 'Careers built to last, on a platform built the same way.',
      }),
    },
  ];
  const hiring = [
    {
      id: 'hire-write',
      title: t('hb-car-h1-title', { defaultValue: 'Write to us' }),
      body: t('hb-car-h1-body', {
        defaultValue:
          'A short application: what you have done, and one page on a decision you would make differently now. We read every one; a partner reads the ones we take forward. You hear back within three weeks either way.',
      }),
    },
    {
      id: 'hire-case',
      title: t('hb-car-h2-title', { defaultValue: 'A case, not a quiz' }),
      body: t('hb-car-h2-body', {
        defaultValue:
          'One conversation of ninety minutes on a real problem from the business you would join, with the numbers in front of you. We are watching how you reason and when you ask for help, not whether you reach our answer.',
      }),
    },
    {
      id: 'hire-day',
      title: t('ax-careers-h3-title', { defaultValue: 'A day with us' }),
      body: t('hb-car-h3-body', {
        defaultValue:
          'Four meetings in one day: two in the business, one in another business, and one with Risk or Compliance. Every interviewer writes their view before they talk to the others, so nobody is swayed by the room.',
      }),
    },
    {
      id: 'hire-offer',
      title: t('hb-car-h4-title', { defaultValue: 'An offer in writing, in a week' }),
      body: t('hb-car-h4-body', {
        defaultValue:
          'The offer sets out pay, how bonuses are decided across the three measures, and the business you start in. You may ask to move after your first year; about one analyst in four does.',
      }),
    },
  ];

  return (
    <Tape axis={{ label: axes.careers }}>
      {/* 1. The lead */}
      <Panel
        size="lead"
        className="rc-careers-lead"
        labelledBy="rc-careers-title"
        tick={t('ax-careers-tick-lead', { defaultValue: 'Overview' })}
      >
        <h1 id="rc-careers-title" className="rc-t-display rc-shift rc-careers-h1">
          {t('careers-headline', { defaultValue: 'Build a career across the whole company arc.' })}
        </h1>
        <div className="rc-careers-lead-foot rc-careers-end">
          <p className="rc-t-body rc-careers-lede">
            {t('careers-lede', {
              defaultValue:
                'RMH Capital is a place to do the most interesting work in finance — advising founders one year and global institutions the next — and to grow with a platform built for the long term.',
            })}
          </p>
          <div className="rc-actions">
            <Cta to="/rmh-capital/contact" search={{ type: 'Careers' }}>
              {t('apply-or-inquire', { defaultValue: 'Apply or inquire' })}
            </Cta>
          </div>
        </div>
      </Panel>

      {/* 2. Why here */}
      <Panel
        size="read"
        className="rc-careers-why"
        labelledBy="rc-careers-why-title"
        tick={t('ax-careers-tick-why', { defaultValue: 'Why here' })}
      >
        <h2 id="rc-careers-why-title" className="rc-t-title rc-careers-why-title">
          {t('culture-headline', { defaultValue: 'Elite standards, without the airlessness.' })}
        </h2>
        <Prose className="rc-careers-end rc-careers-why-prose">
          <p>
            {t('culture-body-1', {
              defaultValue:
                'We hold ourselves to a high bar — on judgment, on rigor, on integrity — because our clients trust us with decisions that matter. That standard is the point, not the pressure for its own sake.',
            })}
          </p>
          <p>
            {t('culture-body-2', {
              defaultValue:
                'What makes it work is the people. We hire advisors first, specialists second, and we reward the colleagues who bring the whole firm to a problem. Ambition here is collaborative, and the work is genuinely interesting.',
            })}
          </p>
        </Prose>
      </Panel>

      {/* 3. The four ways in: the heading shares its screen with the first way */}
      {ways.map((w, i) =>
        i === 0 ? (
          <Panel
            key={w.id}
            size="auto"
            className="rc-careers-ways-intro"
            labelledBy="rc-careers-ways-title"
            tick={t('ax-careers-tick-ways', { defaultValue: 'Ways in' })}
          >
            <h2 id="rc-careers-ways-title" className="rc-t-display rc-careers-ways-title">
              {t('ways-in-headline', { defaultValue: 'Find the path that fits where you are.' })}
            </h2>
            <div className="rc-careers-way rc-careers-way--first rc-careers-end">
              <h3 className="rc-t-title">{w.title}</h3>
              <p className="rc-t-body rc-careers-way-body">{w.body}</p>
            </div>
          </Panel>
        ) : (
          <Panel
            key={w.id}
            size="col"
            className="rc-careers-way"
            labelledBy={`rc-careers-way-${w.id}`}
            tick={w.title}
          >
            <h3 id={`rc-careers-way-${w.id}`} className="rc-t-title">
              {w.title}
            </h3>
            <p className="rc-t-body rc-careers-way-body rc-careers-end">{w.body}</p>
          </Panel>
        ),
      )}

      {/* 4. How we hire: a real sequence, one line through four panels; the heading shares its screen with step one */}
      {hiring.map((h, i) => (
        <Panel
          key={h.id}
          id={h.id}
          size={i === 0 ? 'auto' : 'read'}
          className={i === 0 ? 'rc-careers-step rc-careers-hire-intro' : 'rc-careers-step'}
          labelledBy={i === 0 ? 'rc-careers-hire-title' : `${h.id}-title`}
          tick={i === 0 ? t('hb-car-hire-eyebrow', { defaultValue: 'How we hire' }) : h.title}
        >
          {i === 0 ? (
            <h2 id="rc-careers-hire-title" className="rc-t-display rc-shift rc-careers-hire-title">
              {t('hb-car-hire-title', { defaultValue: 'Four steps, each one written down.' })}
            </h2>
          ) : null}
          <div className={i === 0 ? 'rc-careers-step-inner rc-careers-end' : 'rc-careers-step-inner'}>
            <h3 id={`${h.id}-title`} className="rc-t-title rc-careers-step-title">
              {h.title}
            </h3>
            <p className="rc-t-body rc-careers-step-body">{h.body}</p>
            <div className="rc-careers-mark rc-end" aria-hidden="true">
              <span className="rc-t-figure rc-careers-n">{i + 1}</span>
            </div>
          </div>
        </Panel>
      ))}

      {/* 5. What we offer */}
      <Panel
        size="read"
        className="rc-careers-offer"
        labelledBy="rc-careers-offer-title"
        tick={t('ax-careers-tick-offer', { defaultValue: 'What we offer' })}
      >
        <h2 id="rc-careers-offer-title" className="rc-t-title">
          {t('hb-car-offer-title', { defaultValue: 'What we offer.' })}
        </h2>
        <dl className="rc-careers-offer-list rc-careers-end">
          {offer.map((v, i) => (
            <div key={i} className="rc-careers-offer-item">
              <dt className="rc-t-head">{v.title}</dt>
              <dd className="rc-t-body">{v.body}</dd>
            </div>
          ))}
        </dl>
      </Panel>

      {/* 6. Where to apply */}
      <Panel
        size="read"
        className="rc-careers-apply"
        labelledBy="rc-careers-apply-title"
        tick={t('ax-careers-tick-apply', { defaultValue: 'Apply' })}
      >
        <h2 id="rc-careers-apply-title" className="rc-t-display rc-shift">
          {t('open-roles-headline', { defaultValue: 'Ready when you are.' })}
        </h2>
        <div className="rc-careers-end rc-careers-apply-foot">
          <p className="rc-t-body">
            {t('open-roles-body', {
              defaultValue:
                "We're hiring across investment banking, markets, technology, and corporate functions in our offices worldwide. Tell us where you'd make the biggest difference.",
            })}
          </p>
          <div className="rc-actions">
            <Cta to="/rmh-capital/contact" search={{ type: 'Careers' }}>
              {t('apply-or-inquire', { defaultValue: 'Apply or inquire' })}
            </Cta>
          </div>
        </div>
      </Panel>
    </Tape>
  );
}
