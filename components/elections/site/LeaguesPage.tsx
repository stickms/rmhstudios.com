/**
 * /elections/leagues: a match programme. The friends' league is printed as the programme's league table (position,
 * played, won, lost, points, form) and each entry as a pools coupon of 1 / X / 2 boxes. `?league=` opens a league.
 */
import { useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useElectionsLive } from './context';
import { GeneralGate } from './GeneralGate';
import { LeaguePanel } from '../LeaguePanel';
import { MarqueeCoupon } from '../MarqueeCoupon';

export function LeaguesPage() {
  const { t } = useTranslation('c-elections');
  const { cycle, snapshot, offices } = useElectionsLive();
  const search = useSearch({ from: '/elections' });
  const how = [
    {
      t: t('site.fx.how.s1.t', { defaultValue: 'Found it' }),
      b: t('site.fx.how.s1.b', { defaultValue: 'One person starts a league and gets a short code to send round.' }),
    },
    {
      t: t('site.fx.how.s2.t', { defaultValue: 'Paint it' }),
      b: t('site.fx.how.s2.b', { defaultValue: 'Each member paints their own map. Maps lock when the first polls close.' }),
    },
    {
      t: t('site.fx.how.s3.t', { defaultValue: 'Be graded' }),
      b: t('site.fx.how.s3.b', { defaultValue: 'As each race is called, right calls score. Blanks and toss-ups never cost you.' }),
    },
  ];
  return (
    <div className="pg" data-page="leagues">
      <div className="pg__in">
        <header className="lg-cover">
          <p className="lg-run">
            <span>{t('league.programme', { defaultValue: 'Match programme' })}</span>
            <span>{cycle.title}</span>
          </p>
          <h1>{t('league.h1', { defaultValue: 'Who called it best' })}</h1>
          <p className="lg-lede">
            {t('site.leagues.lede', {
              defaultValue:
                'A league is a code, each member’s painted map and one table. A call scores when the race is called: right or wrong. Toss-ups and blanks never count against you.',
            })}
          </p>
        </header>

        <GeneralGate>
          <div className="lg-layout">
            <div id="league" className="lg-main">
              <LeaguePanel year={cycle.year} initialCode={search.league} races={snapshot?.races} />
            </div>
            <div className="lg-side">
              <MarqueeCoupon year={cycle.year} races={snapshot?.races} offices={offices} cycleTitle={cycle.title} />
              <aside className="lg-rules" aria-labelledby="lg-how-h">
                <h2 id="lg-how-h">{t('site.fx.how.title', { defaultValue: 'How a league runs' })}</h2>
                <ol>
                  {how.map((h, i) => (
                    <li key={i}>
                      <span aria-hidden>{i + 1}</span>
                      <div>
                        <h3>{h.t}</h3>
                        <p>{h.b}</p>
                      </div>
                    </li>
                  ))}
                </ol>
              </aside>
            </div>
          </div>
        </GeneralGate>
      </div>
    </div>
  );
}
