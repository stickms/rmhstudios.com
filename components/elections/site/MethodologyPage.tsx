/**
 * /elections/methodology — where every number on RMH Elections comes from, how
 * fresh it is, what a call means, and how swing, the predictor grade, league
 * ranks, the desk summary and the coin markets are computed. The figures quoted
 * here are the code's own constants (lib/elections/source.server.ts,
 * components/elections/hooks.ts, lib/elections/official.ts, predict.ts,
 * leagues.ts, markets.ts, ai.server.ts); change them there and here together.
 */
import { useTranslation } from 'react-i18next';
import { useElectionsLive } from './context';
import { PageHead, Panel } from './PageHead';
import { Cartouche, Escutcheon, Laurel, Rosette } from './ornament';
import { PinnedSteps } from '../motion/PinnedSteps';
import { useStage } from '../motion/useStage';
import { ElLink } from './Layout';
import { Flythrough, FlythroughSection, Tunnel } from '@/components/venture-fx';

function Numeral({ n }: { n: string }) {
  return (
    <span className="el-numeral">
      <Laurel className="el-numeral__laurel" />
      <span className="el-numeral__n">{n}</span>
    </span>
  );
}

export function MethodologyPage() {
  const { t } = useTranslation('c-elections');
  const live = useElectionsLive();
  const ref = useStage<HTMLDivElement>();
  const steps = [
    {
      id: 'chain-feed',
      figure: <Numeral n="I" />,
      content: (
        <>
          <h3 className="el-h3">{t('site.method.feed.title', { defaultValue: 'The results feed' })}</h3>
          <p>
            {t('site.method.feed.body', {
              defaultValue:
                'One free public results page per office per election day (President, Senate, House, Governors), the same data a national newsroom publishes. We read it, we do not scrape a page: the adapter turns each race into one shape (candidates, votes, share, expected vote in, rating, call) and nothing above it knows which feed it came from.',
            })}
          </p>
        </>
      ),
    },
    {
      id: 'chain-server',
      figure: <Numeral n="II" />,
      content: (
        <>
          <h3 className="el-h3">{t('site.method.server.title', { defaultValue: 'Our server' })}</h3>
          <p>
            {t('site.method.server.body', {
              defaultValue:
                'Every viewer shares one upstream request (single-flight). The copy is kept 20 seconds while votes are coming in and 5 minutes otherwise. If the feed fails mid-count we keep serving the last good snapshot rather than blanking the board; a 404 for an office means its ballots are not published yet, and the page says so.',
            })}
          </p>
        </>
      ),
    },
    {
      id: 'chain-check',
      figure: <Numeral n="III" />,
      content: (
        <>
          <h3 className="el-h3">{t('site.method.check.title', { defaultValue: 'The cross-check' })}</h3>
          <p>
            {t('site.method.check.body', {
              defaultValue:
                'Where a state election board publishes its own count (today North Carolina’s State Board of Elections), we set it beside the feed race by race. Within 1.5 points per candidate the two agree; past that the race card says they differ, so you know to wait.',
            })}
          </p>
        </>
      ),
    },
    {
      id: 'chain-events',
      figure: <Numeral n="IV" />,
      content: (
        <>
          <h3 className="el-h3">{t('site.method.events.title', { defaultValue: 'Events' })}</h3>
          <p>
            {t('site.method.events.body', {
              defaultValue:
                'Each new snapshot is compared with the last. What changed becomes an event: a call, a flip, a lead change, polls closing, a chamber clinched, a headline. Event ids are deterministic, so two servers that see the same change publish the same id and you never see it twice. They stream to the ticker, the newswire and the Briefing Room.',
            })}
          </p>
        </>
      ),
    },
    {
      id: 'chain-screen',
      figure: <Numeral n="V" />,
      content: (
        <>
          <h3 className="el-h3">{t('site.method.screen.title', { defaultValue: 'Your screen' })}</h3>
          <p>
            {t('site.method.screen.body', {
              defaultValue:
                'This site asks for a fresh snapshot every 20 seconds on election night and every 5 minutes otherwise, once, for every page you open: moving from the map to the races does not start a second poll. When an event arrives the board refreshes within 4 seconds instead of waiting for the next poll.',
            })}
          </p>
        </>
      ),
    },
  ];

  return (
    <div ref={ref} className="el-page el-page--method">
      <PageHead
        eyebrow={t('site.method.eyebrow', { defaultValue: 'The chain of custody' })}
        title={
          <>
            {t('site.method.title1', { defaultValue: 'How we' })}{' '}
            <em>{t('site.method.title2', { defaultValue: 'count' })}</em>
          </>
        }
        lede={t('site.method.lede', {
          defaultValue:
            'Five links from the count to your screen, then what every figure on this site means. RMH Elections reports other people’s counts; it never makes a call of its own.',
        })}
      />

      <div className="el-wrap">
        <PinnedSteps steps={steps} label={t('site.method.chain', { defaultValue: 'From the count to your screen' })} />
      </div>

      {/* 3D page flythrough: a toggle hangs the five parts of the method one behind another and flies through them. */}
      <Flythrough
        enterLabel={t('site.fx.fly.on', { defaultValue: 'Fly through the method' })}
        exitLabel={t('site.fx.fly.off', { defaultValue: 'Back to the page' })}
        navLabel={t('site.fx.fly.nav', { defaultValue: 'Parts of the method' })}
        toggleClassName="el-btn el-btn--ghost el-fly-toggle"
      >
        <FlythroughSection
          label={t('site.fx.fly.calls', { defaultValue: 'What a call means' })}
          className="el-fly-plane"
        >
          <Panel
            id="calls"
            title={t('site.method.calls.title', { defaultValue: 'What a call means' })}
            frame
            tone="ivory"
          >
            <div className="el-prose">
              <p className="el-illum">
                {t('site.method.calls.p1', {
                  defaultValue:
                    'A call is a projection by the feed’s race-calling desk (the Associated Press) that one candidate will win once every ballot is counted. It is not a certification: states certify weeks later, and recounts and litigation happen after that. Where no desk calls a race, a final official count can settle it by rule, and the race card names which.',
                })}
              </p>
              <p>
                {t('site.method.calls.p2', {
                  defaultValue:
                    '“Expected vote in” is the feed’s estimate of how much of the eventual total has been counted, not the share of precincts reporting. Mail ballots counted late can move a margin long after midnight, and in different directions in different states.',
                })}
              </p>
            </div>
          </Panel>
        </FlythroughSection>
        <FlythroughSection
          label={t('site.fx.fly.swing', { defaultValue: 'Swing and ratings' })}
          className="el-fly-plane"
        >
          <Panel id="swing" title={t('site.method.swing.title', { defaultValue: 'Swing, ratings and the chambers' })}>
            <dl className="el-defs">
              <div>
                <dt>{t('site.method.swing.dt', { defaultValue: 'Swing from 2024' })}</dt>
                <dd>
                  {t('site.method.swing.dd', {
                    defaultValue:
                      'The free feed keeps only recent years, so the baseline is the 2024 vote: the state’s presidential margin for a Senate or governor race, the same district’s House margin for a House race. It says where that electorate stood, not that this is a rematch.',
                  })}
                </dd>
              </div>
              <div>
                <dt>{t('site.method.ratings.dt', { defaultValue: 'Ratings' })}</dt>
                <dd>
                  {t('site.method.ratings.dd', {
                    defaultValue:
                      'Solid, likely, lean or toss-up, as the feed publishes them before the night. Before any votes, a hemicycle with no current tally is drawn from the seats not up plus these ratings, and labelled “projected from race ratings”.',
                  })}
                </dd>
              </div>
              <div>
                <dt>{t('site.method.control.dt', { defaultValue: 'Control' })}</dt>
                <dd>
                  {t('site.method.control.dd', {
                    defaultValue:
                      'A party controls a body once its seats, held and won, reach the number needed (51 in the Senate, 218 in the House, 270 electoral votes). Where the feed gives no tally we count only races called so far and say so.',
                  })}
                </dd>
              </div>
            </dl>
          </Panel>
        </FlythroughSection>
        <FlythroughSection
          label={t('site.fx.fly.predictor', { defaultValue: 'Predictor and markets' })}
          className="el-fly-plane"
        >
          <Panel
            id="predictor"
            tone="salon"
            title={t('site.method.grade.title', { defaultValue: 'The predictor, leagues and markets' })}
          >
            <dl className="el-defs">
              <div>
                <dt>{t('site.method.grade.dt', { defaultValue: 'Your grade' })}</dt>
                <dd>
                  {t('site.method.grade.dd', {
                    defaultValue:
                      'Each race you paint for a party scores once it is called: right or wrong. Accuracy is right ÷ (right + wrong). Toss-ups and blanks are abstentions and never count against you. Your map lives in your browser and in the share link, never in our database.',
                  })}
                </dd>
              </div>
              <div>
                <dt>{t('site.method.league.dt', { defaultValue: 'League ranks' })}</dt>
                <dd>
                  {t('site.method.league.dd', {
                    defaultValue:
                      'Most correct calls first; ties break on fewest wrong. Equal scores share a rank. No coins are involved.',
                  })}
                </dd>
              </div>
              <div>
                <dt>{t('site.method.markets.dt', { defaultValue: 'Coin markets' })}</dt>
                <dd>
                  {t('site.method.markets.dd', {
                    defaultValue:
                      'Trading closes at noon Eastern on Election Day, before the first polls close. A market settles no earlier than noon the day after, and only when its outcome is mathematically decided; anything ambiguous stays open and is retried.',
                  })}
                </dd>
              </div>
            </dl>
          </Panel>
        </FlythroughSection>
        <FlythroughSection label={t('site.fx.fly.desk', { defaultValue: 'The AI desk' })} className="el-fly-plane">
          <Panel id="desk" title={t('site.method.desk.title', { defaultValue: 'The AI desk' })}>
            <div className="el-prose">
              <p>
                {t('site.method.desk.p1', {
                  defaultValue:
                    'The desk summary is written by a language model that is handed only the facts we computed from the snapshot and told they are its sole source. Candidate names from the feed are fenced off as data. One summary is shared by every reader and regenerated only when a race is called or control changes, at most every 90 seconds. Beneath it, the bullet list is computed without any model at all.',
                })}
              </p>
            </div>
          </Panel>
        </FlythroughSection>
        <FlythroughSection
          label={t('site.fx.fly.limits', { defaultValue: 'Limits, plainly' })}
          className="el-fly-plane"
        >
          <Panel id="limits" title={t('site.method.limits.title', { defaultValue: 'Limits, plainly' })} frame>
            <ul className="el-prose el-limits">
              <li>
                {t('site.method.limits.l1', {
                  defaultValue:
                    'The feed is unofficial and can lag or differ from a state’s own tally. Your state election office is the authority.',
                })}
              </li>
              <li>
                {t('site.method.limits.l2', {
                  defaultValue: 'Primaries, runoffs and specials appear only where a government feed covers that day.',
                })}
              </li>
              <li>
                {t('site.method.limits.l3', {
                  defaultValue:
                    'The map gives every state an equal tile: it shows where races are, not how many people live there.',
                })}
              </li>
              <li>
                {t('site.method.limits.l4', {
                  defaultValue: 'Headlines on the wire are other outlets’ reporting, linked as published.',
                })}
              </li>
            </ul>
          </Panel>
        </FlythroughSection>
      </Flythrough>

      {/* Hyperspace tunnel: the foot of the page, streaks in plum and gilt on vellum, resolving into the data links. */}
      <Tunnel colors={['#5c2a4f', '#b08a2e', '#e7c873']} blend="normal" background="#f6efe0" className="el-fx-tunnel">
        <section className="el-panel" aria-labelledby="el-dl-h">
          <div className="el-wrap">
            <Cartouche tone="ivory" crest={<Escutcheon size={44} />} className="el-downloads">
              <h2 id="el-dl-h" className="el-h2">
                {t('site.method.dl.title', { defaultValue: 'Take the data' })}
              </h2>
              <p>
                {t('site.method.dl.body', {
                  defaultValue:
                    'Every race as a spreadsheet, or the summary as JSON, for the election this page is showing.',
                })}
              </p>
              <p className="el-downloads__links">
                <a className="el-btn" href={`/api/elections/races.csv?cycle=${live.param}`} download>
                  {t('foot.csv', { defaultValue: 'Download every race as CSV' })}
                </a>
                <a className="el-btn el-btn--ghost" href={`/api/elections/public?cycle=${live.param}`}>
                  {t('foot.json', { defaultValue: 'JSON summary' })}
                </a>
              </p>
              <p className="el-downloads__back">
                <Rosette size={28} />
                <ElLink section={null}>{t('site.method.back', { defaultValue: 'Back to the live board' })}</ElLink>
              </p>
            </Cartouche>
          </div>
        </section>
      </Tunnel>
    </div>
  );
}
