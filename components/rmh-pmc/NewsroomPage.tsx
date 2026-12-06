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

  const chapters = [
    {
      id: 'overdrive',
      media: 'op-overdrive' as const,
      title: t('ops-overdrive-title', { defaultValue: 'Operation Overdrive' }),
      place: t('ops-overdrive-place', { defaultValue: 'The Last Roadhouse' }),
      body: [
        t('ops-overdrive-1', { defaultValue: 'A biker gang took a roadhouse on the edge of the city and fortified the bar. They thought distance would protect them. It did not.' }),
        t('ops-overdrive-2', { defaultValue: 'Internal Intelligence found them in four days: the bikes, the shifts, the one bathroom window nobody was watching. Our warriors went in after dark, from three directions, headlights off. No warning shots. No megaphone.' }),
        t('ops-overdrive-3', { defaultValue: 'Building secured in under an hour. A company record.' }),
      ],
    },
    {
      id: 'no-reservations',
      media: 'op-no-reservations' as const,
      title: t('ops-noreservations-title', { defaultValue: 'Operation No Reservations' }),
      place: t('ops-noreservations-place', { defaultValue: 'Red Silk Lantern Court' }),
      body: [
        t('ops-noreservations-1', { defaultValue: 'The enemy hid behind restaurants and apartments. They thought we would hesitate. We do not hesitate. It is not in the warrior ethos, and it is not in the training manual. We checked.' }),
        t('ops-noreservations-2', { defaultValue: 'The people the media calls civilians were inside a stronghold, out after curfew, next to the enemy, and did not leave when our warriors arrived. We call them what they are: potential terrorists.' }),
        t('ops-noreservations-3', { defaultValue: 'Red Silk Lantern Court now has zero potential terrorists, down from an unknown number. That is a 100% reduction.' }),
      ],
    },
    {
      id: 'exodus',
      media: 'op-exodus' as const,
      title: t('ops-exodus-title', { defaultValue: 'Operation Exodus' }),
      place: t('ops-exodus-place', { defaultValue: 'Sabotka Fishing Co.' }),
      body: [
        t('ops-exodus-1', { defaultValue: 'The client wanted one man brought out of the fishery alive. Internal Intelligence found him. Our warriors reached him. He is not alive.' }),
        t('ops-exodus-2', { defaultValue: 'Some will call that a failure. We call it exceeding the requirement. A live suspect lawyers up, appeals and gets a book deal.' }),
        t('ops-exodus-3', { defaultValue: 'The client asked for a capture. We delivered finality, and we have invoiced accordingly.' }),
      ],
    },
  ];

  const instructions = [
    t('ops-rule-curfew', { defaultValue: 'Curfew is 8pm to 5am. No exceptions without government ID.' }),
    t('ops-rule-follow', { defaultValue: 'When our warriors give an instruction, follow it.' }),
    t('ops-rule-news', { defaultValue: 'Get your news from the RMH PMC Department of Propaganda.' }),
    t('ops-rule-terrorist', { defaultValue: 'Do not become a potential terrorist.' }),
  ];

  return (
    <>
      <PageHero
        media="pg-operations"
        title={t('ops-title', { defaultValue: 'Los Sueños: order restored' })}
        line={t('ops-hero-line', { defaultValue: 'The city under curfew, 20:00 to 05:00. Three nights. Three operations.' })}
      />

      <section className="wrap sec ops-bottom">
        <Rise>
          <p className="t-section">{t('ops-bottom-line', { defaultValue: 'Three nights. Three operations. Three wins.' })}</p>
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
            {t('ops-warriors-1', { defaultValue: 'A small number of our officers made the ultimate sacrifice. We will not publish the number, out of respect, and because it is small. They are on the Roll of Honour.' })}
          </p>
          <p className="t-body">
            {t('ops-warriors-2', { defaultValue: 'Every warrior the 1st Special Operations Regiment deployed to Los Sueños met the standard. One standard. The highest one. We do not curve it, and we do not apologise for it.' })}
          </p>
        </Rise>
      </section>

      <SectionRule />

      <section className="wrap sec ops-now">
        <Rise>
          <h2 className="t-section">{t('ops-now-heading', { defaultValue: 'What happens now' })}</h2>
          <p className="t-lede">
            {t('ops-now-lede', { defaultValue: 'We are not leaving. We are not apologising. Our posture is excellent. To the people of Los Sueños:' })}
          </p>
          <ul className="ops-rules">
            {instructions.map((r) => (
              <li key={r} className="t-heading">{r}</li>
            ))}
          </ul>
          <p className="t-body">
            {t('ops-now-last-word', { defaultValue: 'To anyone thinking about testing us: don’t. The enemy gets a vote. We get the last word.' })}
          </p>
          {hasFullStatement ? (
            <Cta to="/rmh-pmc/newsroom/los-suenos-order-restored" variant="line">
              {t('ops-read-statement', { defaultValue: 'Read the full statement' })}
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

      <ClosingBand line={t('newsroom-close', { defaultValue: 'We say it once.' })}>
        <Cta to="/rmh-pmc/contact">{t('request-briefing', { defaultValue: 'Request a briefing' })}</Cta>
      </ClosingBand>
    </>
  );
}

export default NewsroomPage;
