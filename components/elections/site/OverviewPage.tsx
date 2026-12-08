/**
 * /elections: the returns board on a newsroom wall. A board header (the year and the office in scoreboard capitals,
 * the countdown or the count), the tally wall that is the counter, then two columns on hard rules: the chambers, the
 * races to watch, the desk's bulletin and the index of pages on the left, a sticky rail of what is still uncalled on
 * the right.
 *
 * Old one-page anchors (`#races`, `#race-<key>`, `#wire`…) only exist in the browser, so they are mapped here
 * (lib/elections/site.ts `legacyTarget`).
 */
import { useEffect, useRef, useState } from 'react';
import { Link, useNavigate, useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { RefreshCw } from 'lucide-react';
import { countdownTo } from '@/lib/elections/calendar';
import { legacyTarget, type ElectionSection } from '@/lib/elections/site';
import { OFFICE_NAME } from '@/lib/elections/types';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useElectionsLive } from './context';
import { Skel } from './Skel';
import { Chambers } from './Chamber';
import { TallyWall } from './TallyWall';
import { ElLink, useMenuStatus, useSectionLabels } from './Layout';
import { MyStates } from '../MyStates';
import { NailBiters } from '../NailBiters';
import { PathPanel } from '../PathPanel';
import { HOST_NAME } from '../BriefingPortrait';
import { timeAgo } from '../hooks';

function useLegacyHash() {
  const navigate = useNavigate();
  const search = useSearch({ from: '/elections' });
  useEffect(() => {
    const target = legacyTarget(search, window.location.hash);
    if (!target?.section) return;
    void navigate({
      to: '/elections/$section',
      params: { section: target.section },
      search: target.search,
      hash: target.hash,
      replace: true,
    });
    // Once, on arrival: later hash changes are in-page anchors of the overview itself.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
}

/** One line per page, for the index. */
function useRoomCopy(): Record<ElectionSection, string> {
  const { t } = useTranslation('c-elections');
  return {
    map: t('site.rooms.map', { defaultValue: 'Fifty equal tiles. Tap one for every race on that state’s ballot.' }),
    races: t('site.rooms.races', { defaultValue: 'Every contest, filtered and sorted by the closest margin.' }),
    ballot: t('site.rooms.ballot', {
      defaultValue: 'Statewide measures, city and county questions, down-ballot seats.',
    }),
    forecast: t('site.rooms.forecast', { defaultValue: 'Paint your map, share the link, get graded as calls land.' }),
    leagues: t('site.rooms.leagues', { defaultValue: 'A code, your friends’ maps, one leaderboard. No coins.' }),
    calendar: t('site.rooms.calendar', {
      defaultValue: 'When the last polls close, state by state, and every election day.',
    }),
    newswire: t('site.rooms.newswire', {
      defaultValue: 'Calls and flips in order, the wires, the desk in plain English.',
    }),
    watch: t('site.rooms.watch', { defaultValue: 'Streams, the chat, and the four-pane Briefing Room.' }),
    methodology: t('site.rooms.methodology', { defaultValue: 'Where every number comes from and what a call means.' }),
  };
}

const SECTION_ORDER: ElectionSection[] = [
  'map',
  'races',
  'ballot',
  'forecast',
  'leagues',
  'calendar',
  'newswire',
  'watch',
  'methodology',
];

/** The clock for the countdown: once a second, and only while the tab is on screen. */
function useVisibleNow(serverTime?: string): Date | null {
  const [now, setNow] = useState<Date | null>(null);
  const skew = useRef(0);
  useEffect(() => {
    if (serverTime) skew.current = new Date(serverTime).getTime() - Date.now();
  }, [serverTime]);
  useEffect(() => {
    const tick = () => setNow(new Date(Date.now() + skew.current));
    tick();
    let id = 0;
    const start = () => {
      window.clearInterval(id);
      if (!document.hidden) id = window.setInterval(tick, 1000);
    };
    const onVis = () => {
      if (!document.hidden) tick();
      start();
    };
    start();
    document.addEventListener('visibilitychange', onVis);
    return () => {
      window.clearInterval(id);
      document.removeEventListener('visibilitychange', onVis);
    };
  }, []);
  return now;
}

const pad = (n: number) => String(n).padStart(2, '0');

export function OverviewPage() {
  useLegacyHash();
  const { t, i18n } = useTranslation('c-elections');
  const { date: fmtDate } = useLocaleFormat();
  const live = useElectionsLive();
  const {
    cycle,
    snapshot,
    facts,
    hasData,
    isError,
    isFetching,
    refetch,
    dataUpdatedAt,
    now,
    bullets,
    openState,
    phase,
  } = live;
  const labels = useSectionLabels();
  const rooms = useRoomCopy();
  const status = useMenuStatus();
  const riskHidden = useRiskSurfacesHidden();
  const clock = useVisibleNow(live.data?.serverTime);
  const cd = clock ? countdownTo(cycle.date, clock) : null;

  const kindWord =
    cycle.kind === 'midterm'
      ? t('hero.midterms', { defaultValue: 'Midterms' })
      : cycle.kind === 'presidential'
        ? t('hero.president', { defaultValue: 'President' })
        : t('site.hero.day', { defaultValue: 'Election Day' });
  // Counting down to the first polls CLOSING (6 p.m. Eastern), not to midnight: that is when results begin.
  const waiting = !!cd && cd.totalMs > 0 && (phase === 'upcoming' || phase === 'election-day');
  const counting = !waiting && (phase === 'election-day' || phase === 'counting');

  const uncalled = snapshot
    ? (['president', 'senate', 'governor', 'house'] as const)
        .map((o) => ({ o, n: snapshot.races.filter((r) => r.office === o && r.status !== 'called').length }))
        .filter((x) => snapshot.races.some((r) => r.office === x.o))
    : [];

  return (
    <div className="pg" data-page="overview">
      <div className="pg__in">
        <header className="ov-board">
          <p className="ov-kick">
            <span>
              <bdi>{cycle.title}</bdi>
            </span>
            <bdi className="ov-num">
              {fmtDate(`${cycle.date}T12:00:00Z`, { timeZone: 'UTC', year: 'numeric', month: 'short', day: 'numeric' })}
            </bdi>
          </p>
          <h1 className="ov-title" id="el-title">
            <span>{cycle.year}</span>
            <span>{kindWord}</span>
          </h1>
          <div className="ov-meter">
            {waiting ? (
              <>
                <p className="ov-lab">{t('hero.closeLabel', { defaultValue: 'First polls close in' })}</p>
                <div
                  className="ov-count"
                  role="timer"
                  aria-label={t('hero.countdownClose', { defaultValue: 'Time until the first polls close' })}
                >
                  {(
                    [
                      [cd?.days, t('hero.days', { defaultValue: 'days' })],
                      [cd?.hours, t('hero.hours', { defaultValue: 'hrs' })],
                      [cd?.minutes, t('hero.minutes', { defaultValue: 'min' })],
                      [cd?.seconds, t('hero.seconds', { defaultValue: 'sec' })],
                    ] as const
                  ).map(([n, l]) => (
                    <div key={l}>
                      <b className="ov-num" suppressHydrationWarning>
                        {n == null ? '--' : pad(Number(n))}
                      </b>
                      <span>{l}</span>
                    </div>
                  ))}
                </div>
              </>
            ) : (
              <>
                <p className="ov-lab">
                  {counting
                    ? t('hero.nowLabel', { defaultValue: 'Right now' })
                    : t('hero.finalLabel', { defaultValue: 'Final' })}
                </p>
                <div className="ov-count">
                  <div>
                    <b className="ov-num">{facts?.racesTotal ? facts.racesCalled : '—'}</b>
                    <span>{t('hero.statCalled', { defaultValue: 'races called' })}</span>
                  </div>
                  <div>
                    <b className="ov-num">{facts?.racesTotal ? facts.racesCounting : '—'}</b>
                    <span>{t('ov.counting', { defaultValue: 'counting' })}</span>
                  </div>
                  <div>
                    <b className="ov-num">{facts?.racesTotal ? facts.flips.length : '—'}</b>
                    <span>{t('site.races.flips', { defaultValue: 'flipped' })}</span>
                  </div>
                </div>
              </>
            )}
          </div>
          <p className="ov-sub">
            {waiting
              ? t('hero.subUpcoming', {
                  defaultValue: 'Live results, calls and your own map — the moment the first polls close.',
                })
              : phase === 'archive'
                ? t('hero.subArchive', { defaultValue: 'The final board. Every race, every margin.' })
                : t('hero.subLive2', {
                    defaultValue: 'Updating every 20 seconds. Calls are projections, not certifications.',
                  })}
          </p>
          <p className="ov-ctas">
            <a href="#results">
              {counting
                ? t('hero.ctaLive', { defaultValue: 'Live results' })
                : t('hero.ctaResults', { defaultValue: 'The board' })}{' '}
              ↓
            </a>
            <ElLink section="forecast">{t('hero.ctaPredict', { defaultValue: 'Paint your map' })} →</ElLink>
            <button type="button" onClick={() => void live.share()}>
              {t('hero.share', { defaultValue: 'Share' })} ↗
            </button>
            {riskHidden ? null : <Link to="/predictions">{t('hero.markets', { defaultValue: 'Bet coins' })} →</Link>}
          </p>
        </header>

        {isError && !snapshot ? (
          <div className="ov-alert" role="alert">
            <p>{t('error.title', { defaultValue: 'Can’t reach the results feed.' })}</p>
            <button type="button" onClick={() => refetch()}>
              <RefreshCw size={14} aria-hidden />
              {t('error.retry', { defaultValue: 'Try again' })}
            </button>
          </div>
        ) : null}

        <section id="results" className="ov-sec" aria-labelledby="ov-wall-h">
          <header className="ov-sec__h">
            <h2 id="ov-wall-h">{t('ov.wall', { defaultValue: 'Every race, one square each' })}</h2>
            <p>
              {hasData
                ? bullets[0]
                : t('results.empty', { defaultValue: 'The board fills in as each state’s polls report.' })}
            </p>
          </header>
          {snapshot ? <TallyWall races={snapshot.races} offices={live.offices} onPick={openState} /> : <Skel />}
          <p className="ov-updated" aria-live="off">
            {snapshot
              ? t('results.updated', {
                  defaultValue: 'Updated {{ago}}',
                  ago: timeAgo(new Date(dataUpdatedAt).toISOString(), now, i18n.language),
                })
              : ''}
            {isFetching && snapshot ? <RefreshCw size={12} aria-hidden /> : null}
          </p>
        </section>

        <div className="ov-cols">
          <div className="ov-main">
            <section id="chambers" className="ov-sec" aria-labelledby="ov-ch-h">
              <header className="ov-sec__h">
                <h2 id="ov-ch-h">{t('site.results.chambers', { defaultValue: 'The chambers' })}</h2>
                <p>{t('results.eyebrow', { defaultValue: 'Balance of power' })}</p>
              </header>
              {snapshot ? <Chambers chambers={snapshot.chambers} live={live.live} races={snapshot.races} /> : <Skel />}
            </section>

            {snapshot && hasData ? (
              <section id="watch" className="ov-sec" aria-labelledby="ov-w-h">
                <header className="ov-sec__h">
                  <h2 id="ov-w-h">{t('site.watch.h2', { defaultValue: 'Races to watch' })}</h2>
                  <p>
                    {t('site.watch.lede', {
                      defaultValue:
                        'The states you follow, the margins under two points, and what each party still needs.',
                    })}
                  </p>
                </header>
                <MyStates races={snapshot.races} onSelectState={openState} />
                <PathPanel chambers={snapshot.chambers} races={snapshot.races} />
              </section>
            ) : null}

            {hasData && bullets.length ? (
              <section className="ov-sec ov-bulletin" aria-labelledby="el-bulletin-h">
                <header className="ov-sec__h">
                  <h2 id="el-bulletin-h">{t('site.bulletin.title', { defaultValue: 'The bulletin' })}</h2>
                  <p>{t('briefing.leadEyebrow', { defaultValue: 'From the Briefing Room' })}</p>
                </header>
                <div className="ov-bulletin__in">
                  <figure className="ov-host">
                    <img
                      src="/elections/briefer-4.webp"
                      alt=""
                      width={96}
                      height={96}
                      loading="lazy"
                      decoding="async"
                    />
                    <figcaption>
                      {HOST_NAME}
                      <br />
                      {t('portrait.role', { defaultValue: 'Briefing Room host' })}
                    </figcaption>
                  </figure>
                  <ol>
                    {bullets.map((b, i) => (
                      <li key={i}>{b}</li>
                    ))}
                  </ol>
                </div>
                <p>
                  <ElLink section="newswire" className="ov-more">
                    {t('site.bulletin.more', { defaultValue: 'The desk, the wire and the night so far' })} →
                  </ElLink>
                </p>
              </section>
            ) : null}

            <section className="ov-sec" aria-labelledby="el-rooms-h">
              <header className="ov-sec__h">
                <h2 id="el-rooms-h">{t('site.rooms.index', { defaultValue: 'The nine pages' })}</h2>
                <p>{t('site.rooms.eyebrow', { defaultValue: 'Nine rooms, one count' })}</p>
              </header>
              <ol className="ov-index">
                {SECTION_ORDER.map((s, i) => (
                  <li key={s}>
                    <ElLink section={s}>
                      <b className="ov-num" aria-hidden>
                        {pad(i + 1)}
                      </b>
                      <span className="ov-index__name">{labels[s]}</span>
                      <span className="ov-index__line">{rooms[s]}</span>
                      <span className="ov-index__stat ov-num">{status[s]}</span>
                    </ElLink>
                  </li>
                ))}
              </ol>
            </section>
          </div>

          <aside className="ov-rail" aria-label={t('ov.uncalled', { defaultValue: 'Still uncalled' })}>
            <h2>{t('ov.uncalled', { defaultValue: 'Still uncalled' })}</h2>
            {uncalled.length ? (
              <table className="ov-tab">
                <tbody>
                  {uncalled.map((x) => (
                    <tr key={x.o}>
                      <th scope="row">{OFFICE_NAME[x.o]}</th>
                      <td className="ov-num">{x.n}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            ) : (
              <p className="ov-rail__none">{t('ov.noneYet', { defaultValue: 'No races on the board yet.' })}</p>
            )}
            {snapshot && hasData ? <NailBiters races={snapshot.races} onSelectState={openState} /> : null}
            {facts?.tossups.length ? (
              <section aria-label={t('ov.tossups', { defaultValue: 'Rated toss-ups' })}>
                <h3>{t('ov.tossups', { defaultValue: 'Rated toss-ups' })}</h3>
                <ul className="ov-toss">
                  {snapshot?.races
                    .filter((r) => r.rating === 'tossup' && r.status !== 'called')
                    .slice(0, 8)
                    .map((r) => (
                      <li key={r.id}>
                        <button type="button" className="el-linkbtn" onClick={() => openState(r.state)}>
                          {r.label}
                        </button>
                        <span className="ov-num">
                          {r.pctReporting != null && r.pctReporting > 0
                            ? t('ov.tossIn', { defaultValue: '{{pct}}% in', pct: Math.round(r.pctReporting) })
                            : t('ov.tossNone', { defaultValue: 'not counting' })}
                        </span>
                      </li>
                    ))}
                </ul>
              </section>
            ) : null}
          </aside>
        </div>
      </div>
    </div>
  );
}
