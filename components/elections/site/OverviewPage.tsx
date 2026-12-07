/**
 * /elections — the overview: the hero, the chambers as a pinned hemicycle scene
 * over the dense balance-of-power cards, the races to watch, where Congress is
 * leaning, the desk's bulletin, and the directory of the microsite's rooms.
 *
 * Old one-page anchors (`#races`, `#race-<key>`, `#wire`…) only exist in the
 * browser, so they are mapped here (lib/elections/site.ts `legacyTarget`).
 */
import { useEffect } from 'react';
import { useNavigate, useSearch } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { RefreshCw } from 'lucide-react';
import { legacyTarget, type ElectionSection } from '@/lib/elections/site';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useElectionsLive } from './context';
import { Panel, Skel } from './PageHead';
import { ChamberScene } from './Chamber';
import { Cartouche, Escutcheon, Filigree, Rosette } from './ornament';
import { ElLink, useSectionLabels } from './Layout';
import { useStage } from '../motion/useStage';
import { Hero } from '../Hero';
import { BalanceOfPower } from '../BalanceOfPower';
import { MyStates } from '../MyStates';
import { NailBiters } from '../NailBiters';
import { PathPanel } from '../PathPanel';
import { LiquidGlobe } from '../LiquidGlobe';
import { timeAgo } from '../hooks';
import { Cylinder, Genie, LiquidReveal } from '@/components/venture-fx';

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

/** One line per room of the microsite, for the directory. */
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

export function OverviewPage() {
  useLegacyHash();
  const { t, i18n } = useTranslation('c-elections');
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
    leans,
    openState,
  } = live;
  const arrival = useArrival(!!snapshot);
  const labels = useSectionLabels();
  const rooms = useRoomCopy();
  const ref = useStage<HTMLDivElement>([!!snapshot]);

  return (
    <div ref={ref} className="el-page el-page--overview">
      {/* Liquid cursor reveal: the damask round the hero cartouche parts like silk under the pointer, the plum
          lining showing through. The hero's own frame keeps its solid vellum, so no ornament sits under text. */}
      <LiquidReveal
        base="/elections/fx/damask-ivory.svg"
        reveal="/elections/fx/damask-plum.svg"
        alt=""
        tint="#e7c873"
        tintStrength={0.45}
        className="el-fx-liquid"
      >
        <Hero
          cycle={cycle}
          phase={live.phase}
          serverTime={live.data?.serverTime}
          racesCalled={facts?.racesCalled ?? 0}
          racesTotal={facts?.racesTotal ?? 0}
          onShare={() => void live.share()}
        />
      </LiquidReveal>

      {isError && !snapshot ? (
        <div className="el-wrap el-alert" role="alert">
          <p className="el-h2">{t('error.title', { defaultValue: 'Can’t reach the results feed.' })}</p>
          <button type="button" className="el-btn" onClick={() => refetch()}>
            <RefreshCw size={16} aria-hidden />
            {t('error.retry', { defaultValue: 'Try again' })}
          </button>
        </div>
      ) : null}

      <Panel
        id="results"
        tone="salon"
        eyebrow={t('results.eyebrow', { defaultValue: 'Balance of power' })}
        title={
          <>
            {t('site.results.title1', { defaultValue: 'The' })}{' '}
            <em>{t('site.results.title2', { defaultValue: 'chambers' })}</em>
          </>
        }
        lede={
          hasData
            ? bullets[0]
            : t('results.empty', { defaultValue: 'The board fills in as each state’s polls report.' })
        }
      >
        {!snapshot ? <Skel /> : null}
        {snapshot ? (
          <div className={arrival}>
            <ChamberScene chambers={snapshot.chambers} live={live.live} races={snapshot.races} />
            <div className="el-bop-wrap">
              <BalanceOfPower chambers={snapshot.chambers} live={live.live} races={snapshot.races} />
            </div>
          </div>
        ) : null}
        <p className="el-updated">
          {snapshot ? (
            <>
              <span>
                {t('results.updated', {
                  defaultValue: 'Updated {{ago}}',
                  ago: timeAgo(new Date(dataUpdatedAt).toISOString(), now, i18n.language),
                })}
              </span>
              {isFetching ? <RefreshCw size={12} aria-hidden /> : null}
            </>
          ) : null}
        </p>
      </Panel>

      {snapshot && hasData ? (
        <Panel
          id="watch"
          eyebrow={t('site.watch.eyebrow', { defaultValue: 'Keep an eye on' })}
          title={
            <>
              {t('site.watch.title1', { defaultValue: 'Races to' })}{' '}
              <em>{t('site.watch.title2', { defaultValue: 'watch' })}</em>
            </>
          }
          lede={t('site.watch.lede', {
            defaultValue: 'The states you follow, the margins under two points, and what each party still needs.',
          })}
        >
          <div className={cn('el-stack', arrival)}>
            <div data-el-rise="">
              <MyStates races={snapshot.races} onSelectState={openState} />
            </div>
            <div data-el-rise="">
              <NailBiters races={snapshot.races} onSelectState={openState} />
            </div>
            <div data-el-rise="">
              <PathPanel chambers={snapshot.chambers} races={snapshot.races} />
            </div>
          </div>
        </Panel>
      ) : null}

      {leans.senate || leans.house ? <LiquidGlobe leans={leans} /> : null}

      {hasData && bullets.length ? (
        <section className="el-panel" aria-labelledby="el-bulletin-h">
          <div className="el-wrap">
            {/* Genie scroll: the bulletin pours up out of the foot of the screen as it arrives. */}
            <Genie>
              <Cartouche tone="ivory" crest={<Rosette size={56} spin />} className="el-bulletin">
                <p className="el-eyebrow">{t('briefing.leadEyebrow', { defaultValue: 'From the Briefing Room' })}</p>
                <h2 id="el-bulletin-h" className="el-h2">
                  {t('site.bulletin.title', { defaultValue: 'The bulletin' })}
                </h2>
                <ol className="el-bulletin__list">
                  {bullets.map((b, i) => (
                    <li key={i} className={i === 0 ? 'el-illum' : undefined}>
                      {b}
                    </li>
                  ))}
                </ol>
                <p>
                  <ElLink section="newswire" className="el-btn el-btn--ghost">
                    {t('site.bulletin.more', { defaultValue: 'The desk, the wire and the night so far' })}
                  </ElLink>
                </p>
              </Cartouche>
            </Genie>
          </div>
        </section>
      ) : null}

      <section className="el-panel el-rooms" aria-labelledby="el-rooms-h">
        <div className="el-wrap">
          <div className="el-panel__head" data-el-rise="">
            <p className="el-eyebrow el-panel__eyebrow">
              {t('site.rooms.eyebrow', { defaultValue: 'Nine rooms, one count' })}
            </p>
            <h2 id="el-rooms-h" className="el-h2">
              {t('site.rooms.title1', { defaultValue: 'The rooms of the' })}{' '}
              <em>{t('site.rooms.title2', { defaultValue: 'republic' })}</em>
            </h2>
          </div>
          {/* Cylinder carousel: the nine rooms on a turning drum (drag, wheel or arrow keys). Without JS or with
              reduced motion it is the plain grid it has always been. */}
          <Cylinder
            items={SECTION_ORDER}
            label={t('site.rooms.carousel', { defaultValue: 'The nine rooms of the republic' })}
            getKey={(s) => s}
            listClassName="el-rooms__grid"
            className="el-fx-cylinder"
            renderItem={(s, i) => (
              <ElLink section={s} className="el-room-card">
                <span className="el-room-card__num" aria-hidden>
                  {['I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX'][i]}
                </span>
                <span className="el-room-card__name">{labels[s]}</span>
                <span className="el-room-card__line">{rooms[s]}</span>
              </ElLink>
            )}
          />
          <Filigree className="el-rooms__rule" />
          <p className="el-rooms__seal" aria-hidden>
            <Escutcheon size={56} />
          </p>
        </div>
      </section>
    </div>
  );
}
