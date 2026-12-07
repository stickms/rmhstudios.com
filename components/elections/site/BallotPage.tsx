/**
 * /elections/ballot: an optical-scan ballot. A letter-style sheet on a pale ground, timing marks down both margins,
 * the contests as ruled boxes with an oval per answer that fills in proportion to the vote, and the explainer ("reading
 * a measure") as three marginal notes with hairline leaders pointing at a worked sample contest.
 */
import { useTranslation } from 'react-i18next';
import { useElectionsLive } from './context';
import { BallotMeasures } from '../BallotMeasures';
import { OtherOffices } from '../OtherOffices';
import { Oval } from '../BallotOval';
import { EditionHead } from './EditionHead';

export function BallotPage() {
  const { t } = useTranslation('c-elections');
  const { param, live, cycle } = useElectionsLive();
  const notes = [
    {
      id: 'yes',
      head: t('site.fx.read.yes.label', { defaultValue: 'Yes: what it means' }),
      body: t('site.fx.read.yes.back', {
        defaultValue: 'The measure passes if it clears its threshold: a simple majority unless the card says otherwise.',
      }),
    },
    {
      id: 'no',
      head: t('site.fx.read.no.label', { defaultValue: 'No: what it means' }),
      body: t('site.fx.read.no.back', {
        defaultValue: 'The status quo stays. A measure that falls short of its threshold is dead for this election.',
      }),
    },
    {
      id: 'bar',
      head: t('site.fx.read.bar.label', { defaultValue: 'The threshold: what it means' }),
      body: t('site.fx.read.bar.back', {
        defaultValue:
          'Most pass at 50% plus one. Bonds, tax rises and constitutional changes in some states need three fifths or two thirds.',
      }),
    },
  ];
  return (
    <div className="pg" data-page="ballot">
      <div className="pg__in">
        <EditionHead page={t('site.nav.ballot', { defaultValue: 'Ballot' })} />
        <div className="bo-sheet">
          <header className="bo-head">
            <p className="bo-kicker">
              {t('ballot.official', { defaultValue: 'Official ballot' })} · {cycle.title}
            </p>
            <h1>{t('ballot.h1', { defaultValue: 'Ballot measures' })}</h1>
            <p className="bo-instr">
              {t('site.ballot.lede', {
                defaultValue:
                  'The questions voters answer directly, and the county, city and judicial seats below the federal races. Each measure shows the yes and no count and the threshold it needs.',
              })}
            </p>
          </header>

          <section id="reading" className="bo-read" aria-labelledby="bo-read-h">
            <h2 id="bo-read-h">{t('site.fx.read.title', { defaultValue: 'Reading a measure' })}</h2>
            <div className="bo-read__grid">
              <ul className="bo-sample" aria-hidden>
                <li>
                  <Oval pct={62} threshold={50} />
                  <b>{t('site.fx.read.yes.front', { defaultValue: 'Yes' })}</b>
                  <span className="bo-num">62%</span>
                </li>
                <li>
                  <Oval pct={38} threshold={50} />
                  <b>{t('measures.no', { defaultValue: 'No' })}</b>
                  <span className="bo-num">38%</span>
                </li>
                <li className="bo-sample__bar">
                  <Oval pct={0} threshold={50} />
                  <b>{t('site.fx.read.bar.front', { defaultValue: 'The threshold' })}</b>
                </li>
              </ul>
              <ol className="bo-notes">
                {notes.map((n, i) => (
                  <li key={n.id}>
                    <span className="bo-notes__no" aria-hidden>
                      {i + 1}
                    </span>
                    <div>
                      <h3>{n.head}</h3>
                      <p>{n.body}</p>
                    </div>
                  </li>
                ))}
              </ol>
            </div>
          </section>

          <div className="bo-cols">
            <section id="measures" aria-labelledby="bo-m-h">
              <h2 id="bo-m-h" className="bo-part">
                <span>A</span>
                {t('ballot.allMeasures', { defaultValue: 'All ballot measures' })}
              </h2>
              <BallotMeasures cycle={param} live={live} variant="ballot" />
            </section>
            <section id="offices" aria-labelledby="bo-o-h">
              <h2 id="bo-o-h" className="bo-part">
                <span>B</span>
                {t('ballot.allLocal', { defaultValue: 'All local and down-ballot races' })}
              </h2>
              <OtherOffices cycle={param} live={live} variant="ballot" />
            </section>
          </div>
        </div>
      </div>
    </div>
  );
}
