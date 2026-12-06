/**
 * RMH Capital — Careers. The culture on marble, the four ways in as arched
 * doors, how we hire as a pinned sequence of chapters, what we offer in
 * cartouches, and the way to apply (the contact form, preset to Careers).
 */
import { useTranslation } from 'react-i18next';
import { Emblem, Rosette, roman } from './ornament';
import type { EmblemKind } from './ornament';
import { Page } from './motion/Page';
import { Chapters } from './motion/Chapters';
import { Cta, PageHero, SectionHead } from './shared';

export default function CareersPage() {
  const { t } = useTranslation('c-rmh-capital');
  const ways: { emblem: EmblemKind; title: string; body: string }[] = [
    {
      emblem: 'book',
      title: t('analyst-programs-title', { defaultValue: 'Analyst Programs' }),
      body: t('analyst-programs-body', {
        defaultValue:
          'Our flagship entry point. Analysts join a business, take on real responsibility early, and learn the platform from the inside through structured training and senior mentorship.',
      }),
    },
    {
      emblem: 'sprout',
      title: t('campus-recruiting-title', { defaultValue: 'Campus Recruiting' }),
      body: t('campus-recruiting-body', {
        defaultValue:
          'Internships and graduate roles for students ready to test themselves against the best. We recruit for curiosity and judgment as much as for résumés.',
      }),
    },
    {
      emblem: 'tower',
      title: t('experienced-professionals-title', { defaultValue: 'Experienced Professionals' }),
      body: t('experienced-professionals-body', {
        defaultValue:
          'For people who have built a track record and want a platform that lets them bring more to every client. We hire across all six businesses and corporate functions.',
      }),
    },
    {
      emblem: 'hexagon',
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
      title: t('hb-car-h3-title', { defaultValue: 'A day in the Palazzo' }),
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
    <Page className="careers">
      <PageHero
        eyebrow={t('nav-careers', { defaultValue: 'Careers' })}
        title={t('careers-headline', { defaultValue: 'Build a career across the whole company arc.' })}
        lede={t('careers-lede', {
          defaultValue:
            'RMH Capital is a place to do the most interesting work in finance — advising founders one year and global institutions the next — and to grow with a platform built for the long term.',
        })}
        emblem="sprout"
      />

      <section className="sala sala--marble">
        <div className="wrap split">
          <SectionHead title={t('culture-headline', { defaultValue: 'Elite standards, without the airlessness.' })} />
          <div className="prose prose--initial" data-rise="">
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
          </div>
        </div>
      </section>

      <section className="sala sala--porphyry">
        <div className="wrap">
          <SectionHead title={t('ways-in-headline', { defaultValue: 'Find the path that fits where you are.' })} />
          <div className="doors doors--four" data-rise-group="">
            {ways.map((w) => (
              <div className="door" key={w.title}>
                <span className="door-arch" aria-hidden="true">
                  <Emblem kind={w.emblem} className="door-emblem" />
                </span>
                <h3 className="door-title">{w.title}</h3>
                <p className="door-line">{w.body}</p>
              </div>
            ))}
          </div>
        </div>
      </section>

      <section className="sala sala--marble chapters-sala">
        <div className="wrap">
          <SectionHead
            eyebrow={t('hb-car-hire-eyebrow', { defaultValue: 'How we hire' })}
            title={t('hb-car-hire-title', { defaultValue: 'Four steps, each one written down.' })}
          />
        </div>
        <Chapters
          label={t('hb-car-hire-eyebrow', { defaultValue: 'How we hire' })}
          chapters={hiring.map((h, i) => ({
            id: h.id,
            mark: roman(i + 1),
            content: (
              <>
                <h3 className="t-heading">{h.title}</h3>
                <p>{h.body}</p>
              </>
            ),
          }))}
        />
      </section>

      <section className="sala sala--porphyry">
        <div className="wrap">
          <SectionHead title={t('hb-car-offer-title', { defaultValue: 'What we offer.' })} />
          <ol className="cartouches cartouches--four" data-rise-group="">
            {offer.map((v, i) => (
              <li key={i} className="cartouche">
                <Rosette className="cartouche-rosette" />
                <h3 className="t-heading">{v.title}</h3>
                <p>{v.body}</p>
              </li>
            ))}
          </ol>
        </div>
      </section>

      <section className="sala sala--close">
        <div className="wrap close">
          <h2 className="t-section">{t('open-roles-headline', { defaultValue: 'Ready when you are.' })}</h2>
          <p className="t-lede">
            {t('open-roles-body', {
              defaultValue:
                "We're hiring across investment banking, markets, technology, and corporate functions in our offices worldwide. Tell us where you'd make the biggest difference.",
            })}
          </p>
          <div className="actions">
            <Cta to="/rmh-capital/contact" search={{ type: 'Careers' }}>
              {t('apply-or-inquire', { defaultValue: 'Apply or inquire' })}
            </Cta>
          </div>
        </div>
      </section>
    </Page>
  );
}
