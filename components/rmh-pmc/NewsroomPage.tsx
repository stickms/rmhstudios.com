/**
 * RMH PMC newsroom: Los Sueños as one cinematic scroll (footage hero, the
 * bottom line in counters, three particle chapters in the post-mortem's voice,
 * the warriors, what happens now), then the statements cleared for release,
 * newest first. Stacked and fully readable with no script or under reduced
 * motion. Zero posts is an empty state under the cinematic.
 */
import { useTranslation } from 'react-i18next';
import type { PmcPostSummary } from '@/lib/rmh-pmc/newsroom';
import { ClosingBand, Cta, PageHero, SectionRule } from './shared';
import { Counter } from './motion/Counter';
import { Disintegrate } from './motion/Disintegrate';
import { RedactReveal } from './motion/RedactReveal';
import { Rise } from './motion/Rise';
import { Still } from './motion/Still';
import { NewsroomList } from './NewsroomList';

export function NewsroomPage({ posts }: { posts: PmcPostSummary[] }) {
  const { t } = useTranslation('c-rmh-pmc');
  const hasFullStatement = posts.some((p) => p.slug === 'los-suenos-order-restored');
  const hasPostOp = posts.some((p) => p.slug === 'brisa-cove-every-terrorist-eliminated');

  const chapters = [
    {
      id: 'overdrive',
      media: 'op-overdrive' as const,
      title: t('ops-overdrive-title', { defaultValue: 'Operation Overdrive' }),
      place: t('ops-overdrive-place', { defaultValue: 'The Last Roadhouse' }),
      body: [
        t('ops-overdrive-1-v2', { defaultValue: 'A biker gang fortified a roadhouse on the edge of the city. They stacked stools. They thought distance would protect them. It protected nothing.' }),
        t('ops-overdrive-2-v2', { defaultValue: 'Internal Intelligence found them in four days: the bikes, the shifts, the one bathroom window nobody was watching. Our warriors went in after dark, from three directions, headlights off, beards regulation. No warning shots. No megaphone. No committee.' }),
        t('ops-overdrive-3-v2', { defaultValue: 'Building secured in under an hour. A record nobody else was chasing.' }),
      ],
    },
    {
      id: 'no-reservations',
      media: 'op-no-reservations' as const,
      title: t('ops-noreservations-title', { defaultValue: 'Operation No Reservations' }),
      place: t('ops-noreservations-place', { defaultValue: 'Red Silk Lantern Court' }),
      body: [
        t('ops-noreservations-1-v2', { defaultValue: 'The enemy hid among restaurants and apartments. They thought we would hesitate. Hesitation is a word from a seminar. It is not in the warrior ethos. It is not in the manual. We checked the manual. It has no index.' }),
        t('ops-noreservations-2-v2', { defaultValue: 'The so-called journalists call them civilians. They were in a stronghold, out after curfew, beside the enemy, and stayed when our warriors arrived. We call them what they are: potential terrorists. A lawyer would say nuance, from a very soft chair.' }),
        t('ops-noreservations-3-v2', { defaultValue: 'Red Silk Lantern Court now has zero potential terrorists, down from an unknown number. A 100% reduction. Historic. We checked with ourselves.' }),
      ],
    },
    {
      id: 'exodus',
      media: 'op-exodus' as const,
      title: t('ops-exodus-title', { defaultValue: 'Operation Exodus' }),
      place: t('ops-exodus-place', { defaultValue: 'Sabotka Fishing Co.' }),
      body: [
        t('ops-exodus-1-v2', { defaultValue: 'The client wanted one man brought out of the fishery alive. Internal Intelligence found him. Our warriors reached him first. He is not alive. The media will lead with that.' }),
        t('ops-exodus-2-v2', { defaultValue: 'Call it a failure and you are a consultant. We call it exceeding the requirement. A live suspect lawyers up, appeals, and gets a podcast.' }),
        t('ops-exodus-3-v2', { defaultValue: 'The client asked for a capture. We delivered finality, and invoiced it in full.' }),
      ],
    },
  ];

  const instructions = [
    t('ops-rule-curfew-v2', { defaultValue: 'Curfew is 8pm to 5am. 8:01 is not 8pm. No exceptions without government ID.' }),
    t('ops-rule-follow-v2', { defaultValue: 'When a warrior gives an instruction, follow it. Smartly.' }),
    t('ops-rule-news-v2', { defaultValue: 'Get your news from the RMH PMC Department of Propaganda. Not the media.' }),
    t('ops-rule-terrorist-v2', { defaultValue: 'Do not be a potential terrorist. Do push-ups.' }),
  ];

  return (
    <>
      <PageHero
        media="pg-operations"
        title={t('ops-title-v2', { defaultValue: 'Los Sueños: total victory' })}
        line={t('ops-hero-line-v2', { defaultValue: 'City under curfew, 20:00 to 05:00. Three nights. Three operations. Historic.' })}
      />

      <section className="wrap sec ops-bottom">
        <Rise>
          <p className="t-section">{t('ops-bottom-line-v2', { defaultValue: 'Three nights. Three operations. Three records.' })}</p>
        </Rise>
        <dl className="home-stats">
          <div className="home-stat">
            <dt className="t-small">{t('ops-stat-operations', { defaultValue: 'operations' })}</dt>
            <dd className="t-section"><Counter value={3} /></dd>
          </div>
          <div className="home-stat">
            <dt className="t-small">{t('ops-stat-nights', { defaultValue: 'nights' })}</dt>
            <dd className="t-section"><Counter value={3} /></dd>
          </div>
          <div className="home-stat">
            <dt className="t-small">{t('ops-stat-reduction', { defaultValue: 'reduction' })}</dt>
            <dd className="t-section"><Counter value={100} suffix="%" /></dd>
          </div>
        </dl>
      </section>

      <Disintegrate
        chapters={chapters.map((c) => ({
          id: c.id,
          media: c.media,
          content: (
            <>
              <p className="t-small ops-place">
                {c.place}
              </p>
              <RedactReveal as="h2" className="t-title ops-title" text={c.title} />
              {c.body.map((p, j) => (
                <p key={j} className={j === c.body.length - 1 ? 't-heading ops-punch' : 't-body ops-body'}>
                  {p}
                </p>
              ))}
            </>
          ),
        }))}
      />

      <section className="wrap sec ops-warriors">
        <Rise>
          <h2 className="t-section">{t('ops-warriors-heading', { defaultValue: 'Our warriors' })}</h2>
          <p className="t-body">
            {t('ops-warriors-1-v2', { defaultValue: 'A small number of our officers made the ultimate sacrifice. We will not publish the number, out of respect, and because it is small. They fell in regulation grooming. They are on the Roll of Honour.' })}
          </p>
          <p className="t-body">
            {t('ops-warriors-2-v2', { defaultValue: 'Every warrior the 1st Special Operations Regiment deployed to Los Sueños met the standard. Shaved. Fit. Lethal. We do not curve it. We do not apologise. We do not own an eraser.' })}
          </p>
        </Rise>
      </section>

      <SectionRule />

      <section className="wrap sec ops-now">
        <Rise>
          <h2 className="t-section">{t('ops-now-heading', { defaultValue: 'What happens now' })}</h2>
          <p className="t-lede">
            {t('ops-now-lede-v2', { defaultValue: 'We are not leaving. We are not apologising. We are not taking questions. Our posture is excellent. To the people of Los Sueños:' })}
          </p>
          <ul className="ops-rules">
            {instructions.map((r) => (
              <li key={r} className="t-heading">{r}</li>
            ))}
          </ul>
          <p className="t-body">
            {t('ops-now-last-word-v2', { defaultValue: 'To anyone thinking about testing us: find out. The enemy gets a vote. We get the last word, and a very large truck.' })}
          </p>
          {hasFullStatement ? (
            <Cta to="/rmh-pmc/newsroom/los-suenos-order-restored" variant="line">
              {t('ops-read-statement', { defaultValue: 'Read the full statement' })}
            </Cta>
          ) : null}
        </Rise>
      </section>

      <SectionRule />

      <section className="wrap sec ops-warriors">
        <Rise>
          <h2 className="t-section">{t('ops-brisa-heading', { defaultValue: 'Brisa Cove: every terrorist eliminated' })}</h2>
          <p className="t-body">
            {t('ops-brisa-1', { defaultValue: 'Operation Ides of March. A militia took the Brisa Cove Luxury Apartments and Lantern Recovery Group went in. Every. Single. One of the militia is dead. Not detained, not de-escalated. There were a lot of civilian casualties, which we will address with the seriousness they deserve: briefly.' })}
          </p>
          <p className="t-body">
            {t('ops-brisa-2', { defaultValue: 'Every Lantern officer who entered was killed. Not one of them left early. All were clean-shaven. No other contractor can claim that retention rate.' })}
          </p>
          <p className="t-body">
            {t('ops-brisa-3', { defaultValue: 'Operation Leviathan. Nightjar Aviation Squadron, Undertow Raiding Flotilla and the 1st Special Operations Regiment took the HeavyWell A-101 rig back for people who intend to drill it, hard. We lost one officer. The livestream has ended. You are welcome.' })}
          </p>
          {hasPostOp ? (
            <Cta to="/rmh-pmc/newsroom/brisa-cove-every-terrorist-eliminated" variant="line">
              {t('ops-read-post-op', { defaultValue: 'Read the post-op' })}
            </Cta>
          ) : null}
        </Rise>
      </section>

      <section className="newsroom-still">
        <Still media="pg-newsroom" />
      </section>

      <section id="statements" className="wrap sec newsroom">
        <Rise>
          <h2 className="t-section">{t('newsroom-statements-heading', { defaultValue: 'Statements' })}</h2>
        </Rise>
        <NewsroomList posts={posts} />
      </section>

      <ClosingBand line={t('newsroom-close-v2', { defaultValue: 'We take no questions.' })}>
        <Cta to="/rmh-pmc/contact">{t('request-briefing', { defaultValue: 'Request a briefing' })}</Cta>
      </ClosingBand>
    </>
  );
}

export default NewsroomPage;
