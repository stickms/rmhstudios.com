/**
 * /elections/calendar: the railway timetable of election night. A Marey chart of every state's last poll closing, the
 * hour-by-hour table under it (its text alternative, with the viewer's own local times), what to watch in each hour,
 * the year's election days as a departures board, and the three acts as a numbered strip.
 */
import { useTranslation } from 'react-i18next';
import { useElectionsLive } from './context';
import { MareyChart, MareyGhost } from './MareyChart';
import { PollClosings } from '../PollClosings';
import { WatchList } from '../WatchList';
import { CalendarPanel } from '../CalendarPanel';
import { EditionHead } from './EditionHead';

export function CalendarPage() {
  const { t } = useTranslation('c-elections');
  const { snapshot, hasData, now, openState, cycle, param, isGeneral, setCycle } = useElectionsLive();
  const acts = [
    {
      n: '1',
      title: t('site.fx.acts.open.title', { defaultValue: 'The polls open' }),
      body: t('site.fx.acts.open.body', {
        defaultValue:
          'Doors open at dawn in the east. The last polls, in Alaska and Hawaii, close more than seventeen hours later.',
      }),
    },
    {
      n: '2',
      title: t('site.fx.acts.count.title', { defaultValue: 'The count' }),
      body: t('site.fx.acts.count.body', {
        defaultValue:
          'Early returns come from the smallest counties, mail ballots come later. Expected vote in tells you how much is left.',
      }),
    },
    {
      n: '3',
      title: t('site.fx.acts.called.title', { defaultValue: 'The call' }),
      body: t('site.fx.acts.called.body', {
        defaultValue:
          'A race is called when the trailing candidate cannot catch up. Calls are projections; the state certifies the result.',
      }),
    },
  ];
  const hasClosings = !!snapshot && Object.keys(snapshot.pollClosings).length > 0;
  return (
    <div className="pg" data-page="calendar">
      <div className="pg__in">
        <EditionHead page={t('site.nav.calendar', { defaultValue: 'Calendar' })} />
        <header className="cl-head">
          <h1>{t('polls.h1', { defaultValue: 'Poll closings' })}</h1>
          <p className="cl-lede">
            {t('polls.lede', {
              defaultValue: 'Last polls in each state, Eastern time. Results follow within minutes.',
            })}
          </p>
        </header>

        <section id="polls" aria-labelledby="cl-h-chart">
          <h2 id="cl-h-chart" className="cl-band">
            {t('site.calendar.closings', { defaultValue: 'The closing bell, state by state' })}
          </h2>
          {snapshot && hasClosings ? (
            <MareyChart snapshot={snapshot} now={now} onSelectState={openState} />
          ) : snapshot ? (
            <MareyGhost />
          ) : null}
          <PollClosings closings={snapshot?.pollClosings ?? {}} now={now} onSelectState={openState} />
          {snapshot && hasData ? (
            <div className="cl-watch">
              <WatchList snapshot={snapshot} now={now} onSelectState={openState} />
            </div>
          ) : null}
        </section>

        <section id="days" aria-labelledby="cl-h-days">
          <h2 id="cl-h-days" className="cl-band">
            {t('days.h2', { defaultValue: 'Every election day' })}
          </h2>
          <p className="cl-lede">
            {t('days.lede', {
              defaultValue:
                'Pick a primary, runoff or special election to see its results where a government feed covers it.',
            })}
          </p>
          {!isGeneral ? (
            <p>
              <button type="button" className="cl-back" onClick={() => setCycle(String(cycle.year - (cycle.year % 2)))}>
                {t('days.back', { defaultValue: '← Back to the general election' })}
              </button>
            </p>
          ) : null}
          <CalendarPanel year={cycle.year} current={param} onOpen={(d) => setCycle(d)} />
        </section>

        <section aria-labelledby="cl-h-acts">
          <h2 id="cl-h-acts" className="cl-band">
            {t('acts.h2', { defaultValue: 'Election night in three acts' })}
          </h2>
          <ol className="cl-acts">
            {acts.map((a) => (
              <li key={a.n}>
                <b aria-hidden>{a.n}</b>
                <h3>{a.title}</h3>
                <p>{a.body}</p>
              </li>
            ))}
          </ol>
        </section>
      </div>
    </div>
  );
}
