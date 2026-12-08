/**
 * RMH Capital, Careers. Four screens, in the order a candidate needs them: the lead (why work here, with a picture of
 * people at work), the three programmes, the recruiting process, and what we offer with the one apply action.
 *
 * The programmes and the process are stacks (tape/Stack.tsx): on a wide screen they pin while their column scrolls,
 * on a phone they scroll down inside one screen, every item shown. The process is a real sequence, so its steps are
 * numbered, each with what happens and how long it takes.
 */
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Stack, StackItem } from './tape/Stack';
import { Tape } from './tape/Tape';
import { Cta } from './ui/Cta';
import { Plate } from './ui/Plate';

/**
 * Where each programme sits on a career, drawn as three spans over three stages (in the order of the stack's index:
 * campus, experienced, engineering). Pinned, the span of the programme on the reading line draws itself in ink and
 * the others rest as hairlines; everywhere else, and under reduced motion and Still, all three are drawn. Decorative:
 * each programme says who it is for in words.
 */
function CareerSpans({ stages }: { stages: string[] }) {
  // x from 0 to 300 across the three stages (100 each); one row per programme.
  const spans: [number, number, number][] = [
    [30, 130, 1],
    [210, 300, 2],
    [115, 300, 3],
  ];
  return (
    <div className="rc-careers-spans" aria-hidden="true">
      <svg viewBox="0 0 300 4" preserveAspectRatio="none" className="rc-careers-spans-svg">
        <path className="rc-careers-spans-guide" d="M100 0V4M200 0V4" />
        {spans.map(([a, b, row], i) => (
          <g key={row} className={`rc-careers-span rc-careers-span-${i}`}>
            <path className="rc-careers-span-base" d={`M${a} ${row}H${b}`} />
            <path className="rc-careers-span-ink" d={`M${a} ${row}H${b}`} />
          </g>
        ))}
      </svg>
      <ol className="rc-careers-stages">
        {stages.map((s) => (
          <li key={s} className="rc-t-small">
            {s}
          </li>
        ))}
      </ol>
    </div>
  );
}

export default function CareersPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();

  const labels = {
    who: t('ax-careers-label-who', { defaultValue: 'Who it is for' }),
    what: t('ax-careers-label-what', { defaultValue: 'What you do' }),
    when: t('ax-careers-label-when', { defaultValue: 'When to apply' }),
    long: t('ax-careers-label-long', { defaultValue: 'How long' }),
  };

  const programmes = [
    {
      id: 'campus',
      name: t('ax-careers-prog-campus', { defaultValue: 'Campus programme' }),
      who: t('ax-careers-prog-campus-who', {
        defaultValue: 'Students in their last two years of university, and graduates in their first year out.',
      }),
      what: t('ax-careers-prog-campus-what', {
        defaultValue:
          'A ten-week summer internship, then a two-year analyst programme in one business: client work from the first month, with structured training and a senior mentor.',
      }),
      when: t('ax-careers-prog-campus-when', {
        defaultValue: 'Applications open in September. Internships start in June, analysts in September.',
      }),
    },
    {
      id: 'experienced',
      name: t('ax-careers-prog-experienced', { defaultValue: 'Experienced hires' }),
      who: t('ax-careers-prog-experienced-who', {
        defaultValue: 'People with a track record in banking, investing, consulting or a corporate finance team.',
      }),
      what: t('ax-careers-prog-experienced-what', {
        defaultValue:
          'You join a team in one of the six businesses or a corporate function, at the level your experience supports, with the whole firm behind your clients.',
      }),
      when: t('ax-careers-prog-experienced-when', {
        defaultValue: 'All year. Roles are filled as they open.',
      }),
    },
    {
      id: 'engineering',
      name: t('ax-careers-prog-engineering', { defaultValue: 'Engineering' }),
      who: t('ax-careers-prog-engineering-who', {
        defaultValue: 'Software engineers, data scientists and designers, from graduates to principal engineers.',
      }),
      what: t('ax-careers-prog-engineering-what', {
        defaultValue:
          'You build the systems the firm runs on: the shared client record, real-time risk, and the tools every team uses each day.',
      }),
      when: t('ax-careers-prog-engineering-when', {
        defaultValue: 'All year. Graduates join with the September campus intake.',
      }),
    },
  ];

  const steps = [
    {
      id: 'step-application',
      name: t('ax-careers-step-application', { defaultValue: 'Application' }),
      body: t('ax-careers-step-application-body', {
        defaultValue:
          'A short application: what you have done, and one page on a decision you would make differently now. We read every one, and a partner reads the ones we take forward.',
      }),
      long: t('ax-careers-step-application-long', { defaultValue: 'Up to three weeks for our answer' }),
    },
    {
      id: 'step-case',
      name: t('ax-careers-step-case', { defaultValue: 'Case interview' }),
      body: t('ax-careers-step-case-body', {
        defaultValue:
          'One conversation on a real problem from the business you would join, with the numbers in front of you. We watch how you reason and when you ask for help, not whether you reach our answer.',
      }),
      long: t('ax-careers-step-case-long', { defaultValue: 'Ninety minutes, within a week' }),
    },
    {
      id: 'step-final',
      name: t('ax-careers-step-final', { defaultValue: 'Final interviews' }),
      body: t('ax-careers-step-final-body', {
        defaultValue:
          'Four meetings: two in the business, one in another business, and one with Risk or Compliance. Every interviewer writes their view before talking to the others, so nobody is swayed by the room.',
      }),
      long: t('ax-careers-step-final-long', { defaultValue: 'One day, within two weeks' }),
    },
    {
      id: 'step-offer',
      name: t('ax-careers-step-offer', { defaultValue: 'Offer' }),
      body: t('ax-careers-step-offer-body', {
        defaultValue:
          'A partner calls you with the decision. The offer follows in writing: your level, your pay, how your bonus is decided, and the business you start in.',
      }),
      long: t('ax-careers-step-offer-long', { defaultValue: 'Within a week of the final interviews' }),
    },
  ];

  const offer = [
    {
      id: 'pay',
      title: t('ax-careers-offer-pay', { defaultValue: 'Pay' }),
      body: t('ax-careers-offer-pay-body', {
        defaultValue:
          'Salary is set by level and published inside the firm. Bonuses follow three measures: the client, the firm and your own work.',
      }),
    },
    {
      id: 'training',
      title: t('ax-careers-offer-training', { defaultValue: 'Training' }),
      body: t('ax-careers-offer-training-body', {
        defaultValue:
          'Six weeks of training when you join, then a senior mentor who goes through your work with you every month.',
      }),
    },
    {
      id: 'ownership',
      title: t('value-ownership-title', { defaultValue: 'Ownership' }),
      body: t('value-ownership-body', { defaultValue: 'Real responsibility early, and the autonomy to act on it.' }),
    },
    {
      id: 'mobility',
      title: t('value-mobility-title', { defaultValue: 'Mobility' }),
      body: t('ax-careers-offer-mobility-body', {
        defaultValue: 'Move to another business or office after your first year. About one analyst in four does.',
      }),
    },
  ];

  return (
    <Tape axis={{ label: axes.careers }} className="rc-careers">
      {/* 1. The lead: the heading and why work here on the start side, a picture of people at work beside them. */}
      <Panel
        size="screen"
        className="rc-careers-lead"
        labelledBy="rc-careers-title"
        tick={t('ax-careers-tick-lead', { defaultValue: 'Overview' })}
      >
        <div className="rc-careers-lead-text">
          <Ink as="h1" id="rc-careers-title" className="rc-t-display rc-careers-h1">
            {t('ax-careers-title', { defaultValue: 'Careers at RMH Capital' })}
          </Ink>
          <p className="rc-t-body rc-careers-lede">
            {t('ax-careers-lede', {
              defaultValue:
                'RMH Capital is one firm across six businesses, so a career here can start in one and move through the others. We hold a high bar on judgment and integrity, we hire advisors first and specialists second, and we reward the people who bring the whole firm to a client.',
            })}
          </p>
        </div>
        <Plate
          name="gen-management-consulting"
          alt={t('ax-careers-plate-alt', {
            defaultValue:
              'Four consultants standing at a whiteboard of charts, one pointing, with colleagues at laptops behind them.',
          })}
          sizes="(min-width: 820px) 58vw, 92vw"
          loading="eager"
          className="rc-careers-plate"
        />
      </Panel>

      {/* 2. Programmes: who each is for, what you do, when to apply. */}
      <Stack
        id="programmes"
        className="rc-careers-progs"
        labelledBy="rc-careers-progs-title"
        tick={t('ax-careers-tick-programmes', { defaultValue: 'Programmes' })}
        aside={
          <>
            <Ink as="h2" id="rc-careers-progs-title" className="rc-t-display">
              {t('ax-careers-programmes', { defaultValue: 'Programmes' })}
            </Ink>
            <p className="rc-t-body">
              {t('ax-careers-programmes-lede', {
                defaultValue:
                  'Three ways to join, by where you are in your career. Each starts in one of the six businesses or a corporate function.',
              })}
            </p>
            <CareerSpans
              stages={[
                t('ax-careers-stage-university', { defaultValue: 'University' }),
                t('ax-careers-stage-early', { defaultValue: 'Early career' }),
                t('ax-careers-stage-experienced', { defaultValue: 'Experienced' }),
              ]}
            />
          </>
        }
      >
        {programmes.map((p) => (
          <StackItem
            key={p.id}
            id={`prog-${p.id}`}
            tick={p.name}
            labelledBy={`rc-careers-prog-${p.id}`}
            className="rc-careers-prog"
          >
            <h3 id={`rc-careers-prog-${p.id}`} className="rc-t-title">
              {p.name}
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
          </StackItem>
        ))}
      </Stack>

      {/* 3. Our recruiting process: four numbered steps on one line, each with what happens and how long. */}
      <Stack
        id="process"
        className="rc-careers-process"
        labelledBy="rc-careers-process-title"
        tick={t('ax-careers-tick-process', { defaultValue: 'Our recruiting process' })}
        aside={
          <>
            <Ink as="h2" id="rc-careers-process-title" className="rc-t-display">
              {t('ax-careers-process', { defaultValue: 'Our recruiting process' })}
            </Ink>
            <p className="rc-t-body">
              {t('ax-careers-process-lede', {
                defaultValue:
                  'Four steps, about seven weeks from application to offer. It is the same for every programme, and you hear from us at the end of each step.',
              })}
            </p>
          </>
        }
      >
        {steps.map((s, i) => (
          <StackItem key={s.id} id={s.id} tick={s.name} labelledBy={`${s.id}-title`} className="rc-careers-step">
            <span className="rc-careers-n" aria-hidden="true">
              {i + 1}
            </span>
            <div className="rc-careers-step-text">
              <h3 id={`${s.id}-title`} className="rc-t-title">
                <span className="rc-visually-hidden">{`${i + 1}. `}</span>
                {s.name}
              </h3>
              <p className="rc-t-body rc-careers-step-body">{s.body}</p>
              <dl className="rc-careers-facts">
                <div>
                  <dt className="rc-t-body">{labels.long}</dt>
                  <dd className="rc-t-body">{s.long}</dd>
                </div>
              </dl>
            </div>
          </StackItem>
        ))}
      </Stack>

      {/* 4. What we offer, and the one apply action: one screen, seven columns and five, on the same three lines. A
          phone reads it as two screens side by side. */}
      <Panel
        size="screen"
        className="rc-careers-close"
        labelledBy="rc-careers-offer-title"
        tick={t('ax-careers-tick-offer', { defaultValue: 'What we offer' })}
      >
        <section className="rc-careers-offer" aria-labelledby="rc-careers-offer-title">
          <Ink as="h2" id="rc-careers-offer-title" className="rc-t-display">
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
        </section>
        <section className="rc-careers-apply" aria-labelledby="rc-careers-apply-title">
          <Ink as="h2" id="rc-careers-apply-title" className="rc-t-display">
            {t('ax-careers-apply', { defaultValue: 'Apply' })}
          </Ink>
          <p className="rc-t-body rc-careers-apply-body">
            {t('ax-careers-apply-body', {
              defaultValue:
                'We hire across investment banking, markets, technology and corporate functions, in New York, London and Singapore. Write to the recruiting team with the programme and the business you want to join.',
            })}
          </p>
          <div className="rc-actions rc-careers-apply-cta">
            <Cta to="/rmh-capital/contact" search={{ type: 'Careers' }} hero>
              {t('ax-careers-apply-cta', { defaultValue: 'Send an application' })}
            </Cta>
          </div>
        </section>
      </Panel>
    </Tape>
  );
}
