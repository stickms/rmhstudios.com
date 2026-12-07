/**
 * /elections/<section> — the microsite's sub-pages. Each reads the one live
 * store from the layout (`useElectionsLive`), so none of them polls on its own
 * for the snapshot; the panels that fetch their own data (measures, local races,
 * the wire, markets, leagues, chat) are the same components the one-page hub used.
 *
 * URL state stays shareable: `?state=` is the map's open state, `?race=` the
 * explorer's pinned race (an id, or the short key prediction markets link),
 * `?p=` a painted map, `?league=` a league invite.
 */
import { useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { SITE_URL } from '@/lib/seo';
import type { ElectionSection } from '@/lib/elections/site';
import { useArrival } from '@/components/ui/arrive';
import { useElectionsLive } from './context';
import { Host, PageHead, Panel, Skel } from './PageHead';
import { ElLink } from './Layout';
import { MethodologyPage } from './MethodologyPage';
import { MapPage } from './MapPage';
import { RacesPage } from './RacesPage';
import { CalendarPage } from './CalendarPage';
import { useStage } from '../motion/useStage';
import { BallotMeasures } from '../BallotMeasures';
import { OtherOffices } from '../OtherOffices';
import { PredictionPainter } from '../PredictionPainter';
import { MarketsPanel } from '../MarketsPanel';
import { ShareBar } from '../ShareBar';
import { LeaguePanel } from '../LeaguePanel';
import { AiDesk } from '../AiDesk';
import { NewsWire } from '../NewsWire';
import { AlertsPanel } from '../AlertsPanel';
import { NightTimeline } from '../NightTimeline';
import { WatchParty } from '../WatchParty';
import { ElectionChat } from '../ElectionChat';
import { RoomLobby } from '../room/RoomLobby';
import { AgenticBuild, Flip3D, MomentumField } from '@/components/venture-fx';

function useSectionSearch() {
  return useSearch({ from: '/elections' });
}

function GeneralOnly({ children }: { children: React.ReactNode }) {
  const { t } = useTranslation('c-elections');
  const { isGeneral, cycle, setCycle } = useElectionsLive();
  if (isGeneral) return <>{children}</>;
  return (
    <div className="el-wrap el-note">
      <p>
        {t('site.generalOnly', {
          defaultValue: 'Predictions, leagues and markets open for general elections. This page is showing {{title}}.',
          title: cycle.title,
        })}
      </p>
      <button type="button" className="el-btn" onClick={() => setCycle(String(cycle.year - (cycle.year % 2)))}>
        {t('days.back', { defaultValue: '← Back to the general election' })}
      </button>
    </div>
  );
}

function BallotPage() {
  const { t } = useTranslation('c-elections');
  const { param, live } = useElectionsLive();
  const ref = useStage<HTMLDivElement>();
  return (
    <div ref={ref} className="el-page">
      <PageHead
        eyebrow={t('measures.eyebrow', { defaultValue: 'On your ballot' })}
        title={
          <>
            {t('measures.title1', { defaultValue: 'Ballot' })}{' '}
            <em>{t('measures.title2', { defaultValue: 'measures' })}</em>
          </>
        }
        lede={t('site.ballot.lede', {
          defaultValue:
            'The questions voters answer directly, and the county, city and judicial seats below the federal races. Each measure shows the yes and no count and the threshold it needs.',
        })}
      />
      <Panel id="reading" title={t('site.fx.read.title', { defaultValue: 'Reading a measure' })}>
        <ul className="el-flipcards">
          {[
            {
              id: 'yes',
              label: t('site.fx.read.yes.label', { defaultValue: 'Yes: what it means' }),
              front: t('site.fx.read.yes.front', { defaultValue: 'Yes' }),
              back: t('site.fx.read.yes.back', {
                defaultValue:
                  'The measure passes if it clears its threshold: a simple majority unless the card says otherwise.',
              }),
            },
            {
              id: 'no',
              label: t('site.fx.read.no.label', { defaultValue: 'No: what it means' }),
              front: t('site.fx.read.no.front', { defaultValue: 'No' }),
              back: t('site.fx.read.no.back', {
                defaultValue:
                  'The status quo stays. A measure that falls short of its threshold is dead for this election.',
              }),
            },
            {
              id: 'bar',
              label: t('site.fx.read.bar.label', { defaultValue: 'The threshold: what it means' }),
              front: t('site.fx.read.bar.front', { defaultValue: 'The threshold' }),
              back: t('site.fx.read.bar.back', {
                defaultValue:
                  'Most pass at 50% plus one. Bonds, tax rises and constitutional changes in some states need three fifths or two thirds.',
              }),
            },
          ].map((c) => (
            <li key={c.id}>
              <Flip3D
                trigger="hover"
                label={c.label}
                className="el-flipcard"
                front={
                  <div className="el-flipcard__face">
                    <p className="el-eyebrow">{t('site.fx.read.eyebrow', { defaultValue: 'On the card' })}</p>
                    <p className="el-flipcard__big">{c.front}</p>
                  </div>
                }
                back={
                  <div className="el-flipcard__face el-flipcard__face--back">
                    <p>{c.back}</p>
                  </div>
                }
              />
            </li>
          ))}
        </ul>
      </Panel>
      <Panel id="measures" title={t('ballot.allMeasures', { defaultValue: 'All ballot measures' })} frame>
        <BallotMeasures cycle={param} live={live} />
      </Panel>
      <Panel id="offices" title={t('ballot.allLocal', { defaultValue: 'All local and down-ballot races' })}>
        <OtherOffices cycle={param} live={live} />
      </Panel>
    </div>
  );
}

function ForecastPage() {
  const { t } = useTranslation('c-elections');
  const { snapshot, hasData, offices, cycle, param, headline } = useElectionsLive();
  const arrival = useArrival(!!snapshot);
  const ref = useStage<HTMLDivElement>([!!snapshot]);
  return (
    <div ref={ref} className="el-page">
      <PageHead
        eyebrow={t('predict.eyebrow', { defaultValue: 'Call it' })}
        title={
          <>
            {t('predict.title1', { defaultValue: 'Paint your' })}{' '}
            <em>{t('predict.title2', { defaultValue: 'map' })}</em>
          </>
        }
        lede={t('predict.lede', { defaultValue: 'Make your calls, share the link, get graded as races are called.' })}
      />
      <GeneralOnly>
        <Panel id="predict" title={t('site.forecast.painter', { defaultValue: 'The predictor' })} frame>
          {snapshot && hasData ? (
            <Host variant={4} className={arrival}>
              <PredictionPainter
                year={cycle.year}
                cycle={param}
                races={snapshot.races}
                chambers={snapshot.chambers}
                offices={offices}
              />
              <p className="el-forecast__league">
                {t('site.forecast.leagueLine', { defaultValue: 'Want a scoreboard?' })}{' '}
                <ElLink section="leagues">
                  {t('site.forecast.leagueLink', { defaultValue: 'Start or join a friends league' })}
                </ElLink>
              </p>
              <div className="el-forecast__share">
                <p className="el-eyebrow">{t('share.board', { defaultValue: 'Share the live board' })}</p>
                <ShareBar url={`${SITE_URL}/elections?cycle=${param}`} text={headline ?? cycle.title} />
              </div>
            </Host>
          ) : (
            <Skel />
          )}
        </Panel>
        <Panel
          id="markets"
          tone="salon"
          eyebrow={t('markets.eyebrow', { defaultValue: 'Put coins on it' })}
          title={
            <>
              {t('markets.title1', { defaultValue: 'The' })} <em>{t('markets.title2', { defaultValue: 'markets' })}</em>
            </>
          }
          lede={t('markets.lede', { defaultValue: 'Back your call with coins. Odds move with every trade.' })}
        >
          {/* Object click momentum: a handful of gilt coins to flick about before you stake any. Decoration only. */}
          <MomentumField
            label={t('site.fx.coins.label', { defaultValue: 'Gilt coins you can flick about' })}
            className="el-fx-coins"
            gravity={1}
            bodies={[
              {
                shape: 'cylinder',
                color: '#d7aa3a',
                metalness: 1,
                roughness: 0.28,
                size: 0.2,
                label: t('site.fx.coins.gold', { defaultValue: 'Gold coin' }),
              },
              { shape: 'cylinder', color: '#d7aa3a', metalness: 1, roughness: 0.28, size: 0.2 },
              {
                shape: 'cylinder',
                color: '#c0c0c8',
                metalness: 1,
                roughness: 0.3,
                size: 0.2,
                label: t('site.fx.coins.silver', { defaultValue: 'Silver coin' }),
              },
              {
                shape: 'sphere',
                color: '#6a2f5b',
                metalness: 0.2,
                roughness: 0.2,
                clearcoat: 1,
                size: 0.22,
                label: t('site.fx.coins.pearl', { defaultValue: 'Plum bead' }),
              },
              { shape: 'torus', color: '#d7aa3a', metalness: 1, roughness: 0.3, size: 0.2 },
            ]}
          />
          <MarketsPanel cycle={param} />
        </Panel>
      </GeneralOnly>
    </div>
  );
}

function LeaguesPage() {
  const { t } = useTranslation('c-elections');
  const { cycle } = useElectionsLive();
  const search = useSectionSearch();
  const ref = useStage<HTMLDivElement>();
  return (
    <div ref={ref} className="el-page">
      <PageHead
        eyebrow={t('site.leagues.eyebrow', { defaultValue: 'Friends leagues' })}
        title={
          <>
            {t('site.leagues.title1', { defaultValue: 'Who called' })}{' '}
            <em>{t('site.leagues.title2', { defaultValue: 'it best' })}</em>
          </>
        }
        lede={t('site.leagues.lede', {
          defaultValue:
            'A league is a code, each member’s painted map and one table. A call scores when the race is called: right or wrong. Toss-ups and blanks never count against you.',
        })}
      />
      <section className="el-panel" aria-labelledby="el-how-h">
        <div className="el-wrap">
          {/* Agentic build: three labelled clerks assemble the explanation. */}
          <AgenticBuild
            agents={[
              { name: t('site.fx.agent.whip', { defaultValue: 'Whip' }), color: '#6a2f5b' },
              { name: t('site.fx.agent.teller', { defaultValue: 'Teller' }), color: '#8a6a14' },
              { name: t('site.fx.agent.clerk', { defaultValue: 'Clerk' }), color: '#2a2350' },
            ]}
            className="el-howleague"
          >
            <h2 id="el-how-h" className="el-h2" data-fx-build="">
              {t('site.fx.how.title', { defaultValue: 'How a league runs' })}
            </h2>
            <ol className="el-howleague__steps">
              <li data-fx-build="">
                <b>{t('site.fx.how.s1.t', { defaultValue: 'Found it' })}</b>
                <span>
                  {t('site.fx.how.s1.b', {
                    defaultValue: 'One person starts a league and gets a short code to send round.',
                  })}
                </span>
              </li>
              <li data-fx-build="">
                <b>{t('site.fx.how.s2.t', { defaultValue: 'Paint it' })}</b>
                <span>
                  {t('site.fx.how.s2.b', {
                    defaultValue: 'Each member paints their own map. Maps lock when the first polls close.',
                  })}
                </span>
              </li>
              <li data-fx-build="">
                <b>{t('site.fx.how.s3.t', { defaultValue: 'Be graded' })}</b>
                <span>
                  {t('site.fx.how.s3.b', {
                    defaultValue: 'As each race is called, right calls score. Blanks and toss-ups never cost you.',
                  })}
                </span>
              </li>
            </ol>
          </AgenticBuild>
        </div>
      </section>
      <GeneralOnly>
        <Panel id="league" title={t('league.title', { defaultValue: 'Friends leagues' })} frame>
          <LeaguePanel year={cycle.year} initialCode={search.league} />
          <p className="el-forecast__league">
            <ElLink section="forecast">
              {t('site.leagues.paint', { defaultValue: 'Paint or change your map first →' })}
            </ElLink>
          </p>
        </Panel>
      </GeneralOnly>
    </div>
  );
}

function NewswirePage() {
  const { t } = useTranslation('c-elections');
  const { param, live, bullets, hasData, wireState, events, alertPrefs, setAlertPrefs, openState } = useElectionsLive();
  const ref = useStage<HTMLDivElement>();
  return (
    <div ref={ref} className="el-page">
      <PageHead
        eyebrow={t('wire.eyebrow', { defaultValue: 'Live updates' })}
        title={
          <>
            {t('site.wire.title1', { defaultValue: 'The' })}{' '}
            <em>{t('site.wire.title2', { defaultValue: 'newswire' })}</em>
          </>
        }
        lede={t('site.wire.lede', {
          defaultValue:
            'The desk in plain English, every call, flip and closing poll in order, and the wires as they land.',
        })}
      />
      {hasData ? (
        <Panel id="desk" title={t('site.wire.desk', { defaultValue: 'The AI desk' })} frame tone="ivory">
          <Host
            variant={3}
            lead={
              <>
                <p className="el-eyebrow">{t('briefing.leadEyebrow', { defaultValue: 'From the Briefing Room' })}</p>
                <p className="el-briefing__leadtext">
                  {t('briefing.lead', { defaultValue: 'What changed, in plain English.' })}
                </p>
              </>
            }
          >
            <AiDesk cycle={param} live={live} bullets={bullets} />
          </Host>
        </Panel>
      ) : null}
      <Panel
        id="timeline"
        eyebrow={t('timeline.eyebrow', { defaultValue: 'As it happened' })}
        title={
          <>
            {t('timeline.title1', { defaultValue: 'The' })} <em>{t('timeline.title2', { defaultValue: 'night' })}</em>
          </>
        }
        lede={t('timeline.lede', { defaultValue: 'Every call, flip and closing poll, in order.' })}
      >
        <div style={{ marginBottom: 20 }}>
          <AlertsPanel prefs={alertPrefs} onChange={setAlertPrefs} />
        </div>
        <Host variant={4}>
          <NightTimeline events={events} onSelectState={openState} />
        </Host>
      </Panel>
      <Panel
        id="wire"
        tone="salon"
        eyebrow={t('wire.eyebrow', { defaultValue: 'Live updates' })}
        title={
          <>
            {t('wire.title1', { defaultValue: 'The' })} <em>{t('wire.title2', { defaultValue: 'wire' })}</em>
          </>
        }
        lede={t('wire.lede', {
          defaultValue: 'Headlines from NPR, PBS, Politico, the Guardian and more, as they land.',
        })}
      >
        <Host variant={1} flip>
          <NewsWire state={wireState} live={live} />
        </Host>
      </Panel>
    </div>
  );
}

function WatchPage() {
  const { t } = useTranslation('c-elections');
  const { param, openRoom } = useElectionsLive();
  const ref = useStage<HTMLDivElement>();
  return (
    <div ref={ref} className="el-page">
      <PageHead
        eyebrow={t('live.eyebrow', { defaultValue: 'Together' })}
        title={
          <>
            {t('live.title1', { defaultValue: 'Watch &' })} <em>{t('live.title2', { defaultValue: 'talk' })}</em>
          </>
        }
        lede={t('live.lede', { defaultValue: 'Put a stream on and argue about it in real time.' })}
      />
      <Panel id="live" title={t('site.watch.party', { defaultValue: 'The watch party' })} frame>
        <div className="el-map">
          <WatchParty />
          <ElectionChat cycle={param} />
        </div>
      </Panel>
      <Panel
        id="rooms"
        tone="salon"
        eyebrow={t('rooms.eyebrow', { defaultValue: 'Split screen' })}
        title={
          <>
            {t('rooms.briefing1', { defaultValue: 'Briefing' })}{' '}
            <em>{t('rooms.briefing2', { defaultValue: 'Room' })}</em>
          </>
        }
        lede={t('rooms.lede', {
          defaultValue:
            'Full-screen, up to four panes: streams from different services at once, live graphs, the map, the wire and chat. Follow the action automatically or pick your states.',
        })}
      >
        <Host variant={2}>
          <RoomLobby cycle={param} onOpen={openRoom} />
        </Host>
      </Panel>
    </div>
  );
}

export function SectionPage({ section }: { section: ElectionSection }) {
  switch (section) {
    case 'map':
      return <MapPage />;
    case 'races':
      return <RacesPage />;
    case 'ballot':
      return <BallotPage />;
    case 'forecast':
      return <ForecastPage />;
    case 'leagues':
      return <LeaguesPage />;
    case 'calendar':
      return <CalendarPage />;
    case 'newswire':
      return <NewswirePage />;
    case 'watch':
      return <WatchPage />;
    case 'methodology':
      return <MethodologyPage />;
  }
}
