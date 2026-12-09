/**
 * /elections/methodology: where every number on RMH Elections comes from, how fresh it is, what a call means, and how
 * swing, the predictor grade, league ranks, the desk summary and the coin markets are computed. The figures quoted here
 * are the code's own constants (lib/elections/source.server.ts, components/elections/hooks.ts, lib/elections/official.ts,
 * predict.ts, leagues.ts, markets.ts, ai.server.ts); change them there and here together.
 *
 * Set as a chain of custody on a kraft evidence envelope: a luggage tag with a string tied through five numbered links
 * (the string is drawn to the link you are reading as you scroll), each link stamped with its custody line, and the
 * definitions after it as numbered clauses on a typed form. Server HTML and reduced motion get the finished page: the
 * string fully drawn and every custody line printed.
 */
import { useTranslation } from 'react-i18next';
import { useElectionsLive } from './context';
import { ElLink } from './Layout';
import { useGsapScope } from '../motion/useGsapScope';
import { MOTION_QUERY } from '../motion/prefers';
import { EditionHead } from './EditionHead';

/** Knot centres down the string, in the SVG's own units; the first and last are the ends of the drawn path. */
const KNOT_Y = [72, 136, 200, 264, 328];
const STRING_D = 'M12 11 C12 28 3 40 12 72 S21 104 12 136 S3 168 12 200 S21 232 12 264 S3 296 12 328';

/**
 * The luggage tag and its string. In motion mode a scrubbed ScrollTrigger sets the string's dash offset and the knots'
 * `data-on` straight on the DOM (no React render per frame) and the label under the list; without motion nothing is set
 * and the finished string is what the server drew.
 */
function CustodyTag({ stepsId, labels, foot, label }: { stepsId: string; labels: string[]; foot: (n: number) => string; label: string }) {
  const ref = useGsapScope<HTMLDivElement>(({ gsap, ScrollTrigger, reduced }) => {
    const root = ref.current;
    const steps = document.getElementById(stepsId);
    const path = root?.querySelector<SVGPathElement>('[data-string]');
    if (!root || !steps || !path || reduced) return;
    const mm = gsap.matchMedia();
    mm.add(MOTION_QUERY, () => {
      const len = path.getTotalLength();
      const knots = Array.from(root.querySelectorAll<HTMLElement>('[data-knot]'));
      const now = root.querySelector<HTMLElement>('[data-now]');
      const stops = KNOT_Y.map((y) => (y - KNOT_Y[0] + 61) / (KNOT_Y[KNOT_Y.length - 1] - KNOT_Y[0] + 61));
      gsap.set(path, { strokeDasharray: len, strokeDashoffset: len });
      let last = -1;
      ScrollTrigger.create({
        trigger: steps,
        start: 'top 62%',
        end: 'bottom 62%',
        scrub: true,
        onUpdate: (self) => {
          const p = self.progress;
          path.style.strokeDashoffset = String(len * (1 - p));
          let idx = -1;
          knots.forEach((k, i) => {
            const on = p >= stops[i]! - 0.001;
            if (on) idx = i;
            if (on) k.setAttribute('data-on', '');
            else k.removeAttribute('data-on');
          });
          if (idx !== last && now) {
            last = idx;
            now.textContent = idx < 0 ? foot(0) : foot(idx + 1);
          }
        },
      });
      return () => {
        path.style.strokeDasharray = '';
        path.style.strokeDashoffset = '';
        knots.forEach((k) => k.setAttribute('data-on', ''));
        if (now) now.textContent = foot(0);
      };
    });
    return () => mm.revert();
  }, []);

  return (
    <div ref={ref} className="mt-tag">
      <span className="mt-tag__eyelet" aria-hidden />
      <nav className="mt-tag__chain" aria-label={label}>
        <svg className="mt-tag__string" viewBox="0 0 24 340" aria-hidden focusable="false">
          <path d={STRING_D} className="mt-tag__guide" />
          <path d={STRING_D} className="mt-tag__twine" data-string />
        </svg>
        <ol>
          {labels.slice(0, 5).map((l, i) => (
            <li key={i}>
              <a href={`#chain-${['feed', 'server', 'check', 'events', 'screen'][i]}`} data-knot data-on="">
                <span className="mt-knot" aria-hidden>
                  {i + 1}
                </span>
                <span className="mt-tag__lab">{l}</span>
              </a>
            </li>
          ))}
        </ol>
      </nav>
      <p className="mt-tag__now" data-now aria-hidden>
        {foot(0)}
      </p>
    </div>
  );
}

export function MethodologyPage() {
  const { t } = useTranslation('c-elections');
  const live = useElectionsLive();

  const chain = [
    {
      id: 'chain-feed',
      title: t('site.method.feed.title', { defaultValue: 'The results feed' }),
      body: t('site.method.feed.body', {
        defaultValue:
          'One free public results page per office per election day (President, Senate, House, Governors), the same data a national newsroom publishes. We read it, we do not scrape a page: the adapter turns each race into one shape (candidates, votes, share, expected vote in, rating, call) and nothing above it knows which feed it came from.',
      }),
      line: t('site.method.line.feed', { defaultValue: 'Taken from the free public feed, one page per office' }),
    },
    {
      id: 'chain-server',
      title: t('site.method.server.title', { defaultValue: 'Our server' }),
      body: t('site.method.server.body', {
        defaultValue:
          'Every viewer shares one upstream request (single-flight). The copy is kept 20 seconds while votes are coming in and 5 minutes otherwise. If the feed fails mid-count we keep serving the last good snapshot rather than blanking the board; a 404 for an office means its ballots are not published yet, and the page says so.',
      }),
      line: t('site.method.line.server', { defaultValue: 'Held 20 seconds while counting, 5 minutes after' }),
    },
    {
      id: 'chain-check',
      title: t('site.method.check.title', { defaultValue: 'The cross-check' }),
      body: t('site.method.check.body', {
        defaultValue:
          'Where a state election board publishes its own count (today North Carolina’s State Board of Elections), we set it beside the feed race by race. Within 1.5 points per candidate the two agree; past that the race card says they differ, so you know to wait.',
      }),
      line: t('site.method.line.check', { defaultValue: 'Counts agree within 1.5 points per candidate' }),
    },
    {
      id: 'chain-events',
      title: t('site.method.events.title', { defaultValue: 'Events' }),
      body: t('site.method.events.body', {
        defaultValue:
          'Each new snapshot is compared with the last. What changed becomes an event: a call, a flip, a lead change, polls closing, a chamber clinched, a headline. Event ids are deterministic, so two servers that see the same change publish the same id and you never see it twice. They stream to the ticker, the newswire and the Briefing Room.',
      }),
      line: t('site.method.line.events', { defaultValue: 'The same change always gets the same id' }),
    },
    {
      id: 'chain-screen',
      title: t('site.method.screen.title', { defaultValue: 'Your screen' }),
      body: t('site.method.screen.body', {
        defaultValue:
          'This site asks for a fresh snapshot every 20 seconds on election night and every 5 minutes otherwise, once, for every page you open: moving from the map to the races does not start a second poll. When an event arrives the board refreshes within 4 seconds instead of waiting for the next poll.',
      }),
      line: t('site.method.line.screen', { defaultValue: 'Asked every 20 seconds on the night, once for all pages' }),
    },
  ];

  const swing = [
    {
      dt: t('site.method.swing.dt', { defaultValue: 'Swing from 2024' }),
      dd: t('site.method.swing.dd', {
        defaultValue:
          'The free feed keeps only recent years, so the baseline is the 2024 vote: the state’s presidential margin for a Senate or governor race, the same district’s House margin for a House race. It says where that electorate stood, not that this is a rematch.',
      }),
    },
    {
      dt: t('site.method.ratings.dt', { defaultValue: 'Ratings' }),
      dd: t('site.method.ratings.dd', {
        defaultValue:
          'Solid, likely, lean or toss-up, as the feed publishes them before the night. Before any votes, a hemicycle with no current tally is drawn from the seats not up plus these ratings, and labelled “projected from race ratings”.',
      }),
    },
    {
      dt: t('site.method.control.dt', { defaultValue: 'Control' }),
      dd: t('site.method.control.dd', {
        defaultValue:
          'A party controls a body once its seats, held and won, reach the number needed (51 in the Senate, 218 in the House, 270 electoral votes). Where the feed gives no tally we count only races called so far and say so.',
      }),
    },
  ];
  const grade = [
    {
      dt: t('site.method.grade.dt', { defaultValue: 'Your grade' }),
      dd: t('site.method.grade.dd', {
        defaultValue:
          'Each race you paint for a party scores once it is called: right or wrong. Accuracy is right ÷ (right + wrong). Toss-ups and blanks are abstentions and never count against you. Your map lives in your browser and in the share link, never in our database.',
      }),
    },
    {
      dt: t('site.method.league.dt', { defaultValue: 'League ranks' }),
      dd: t('site.method.league.dd', {
        defaultValue:
          'Most correct calls first; ties break on fewest wrong. Equal scores share a rank. No coins are involved.',
      }),
    },
    {
      dt: t('site.method.markets.dt', { defaultValue: 'Coin markets' }),
      dd: t('site.method.markets.dd', {
        defaultValue:
          'Trading closes at noon Eastern on Election Day, before the first polls close. A market settles no earlier than noon the day after, and only when its outcome is mathematically decided; anything ambiguous stays open and is retried.',
      }),
    },
  ];
  const limits = [
    t('site.method.limits.l1', {
      defaultValue:
        'The feed is unofficial and can lag or differ from a state’s own tally. Your state election office is the authority.',
    }),
    t('site.method.limits.l2', {
      defaultValue: 'Primaries, runoffs and specials appear only where a government feed covers that day.',
    }),
    t('site.method.limits.l3', {
      defaultValue: 'The map gives every state an equal tile: it shows where races are, not how many people live there.',
    }),
    t('site.method.limits.l4', {
      defaultValue: 'Headlines on the wire are other outlets’ reporting, linked as published.',
    }),
  ];

  return (
    <div className="pg" data-page="methodology">
      <div className="pg__in">
        <EditionHead page={t('site.nav.methodology', { defaultValue: 'Method' })} />
        <header className="mt-head">
          <h1>
            {t('site.method.title1', { defaultValue: 'How we' })}{' '}
            <em>{t('site.method.title2', { defaultValue: 'count' })}</em>
          </h1>
          <p className="mt-lede">
            {t('site.method.lede', {
              defaultValue:
                'Five links from the count to your screen, then what every figure on this site means. RMH Elections reports other people’s counts; it never makes a call of its own.',
            })}
          </p>
        </header>

        <div className="mt-chain">
          <CustodyTag
            stepsId="mt-steps"
            label={t('site.method.tagNav', { defaultValue: 'Jump to a link in the chain' })}
            labels={chain.map((c) => c.title)}
            foot={(n) =>
              n === 0
                ? t('site.method.tagFoot', { defaultValue: 'Five links, count to screen' })
                : t('site.method.tagNow', { defaultValue: 'Link {{n}} of 5', n })
            }
          />
          <ol id="mt-steps" className="mt-steps" aria-label={t('site.method.chain', { defaultValue: 'From the count to your screen' })}>
            {chain.map((c, i) => (
              <li key={c.id} id={c.id} className="mt-step" aria-labelledby={`${c.id}-h`}>
                <span className="mt-n" aria-hidden>
                  {i + 1}
                </span>
                <div className="mt-step__body">
                  <h2 id={`${c.id}-h`}>{c.title}</h2>
                  <p>{c.body}</p>
                  <p className="mt-stamp">
                    <span className="el-sr">{t('site.method.lineLabel', { defaultValue: 'Custody line' })}: </span>
                    {c.line}
                  </p>
                </div>
              </li>
            ))}
          </ol>
        </div>

        <section className="mt-form" aria-labelledby="mt-form-h">
          <h2 id="mt-form-h" className="mt-form__title">
            {t('site.method.defs', { defaultValue: 'What the figures mean' })}
          </h2>

          <article id="calls" className="mt-clause" aria-labelledby="calls-h">
            <h3 id="calls-h">
              <span className="mt-cl-n" aria-hidden>
                6
              </span>
              {t('site.method.calls.title', { defaultValue: 'What a call means' })}
            </h3>
            <div className="mt-clause__body">
              <p>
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
          </article>

          <article id="swing" className="mt-clause" aria-labelledby="swing-h">
            <h3 id="swing-h">
              <span className="mt-cl-n" aria-hidden>
                7
              </span>
              {t('site.method.swing.title', { defaultValue: 'Swing, ratings and the chambers' })}
            </h3>
            <dl className="mt-clause__body mt-defs">
              {swing.map((d, i) => (
                <div key={i}>
                  <dt>
                    <span aria-hidden>7.{i + 1}</span> {d.dt}
                  </dt>
                  <dd>{d.dd}</dd>
                </div>
              ))}
            </dl>
          </article>

          <article id="predictor" className="mt-clause" aria-labelledby="predictor-h">
            <h3 id="predictor-h">
              <span className="mt-cl-n" aria-hidden>
                8
              </span>
              {t('site.method.grade.title', { defaultValue: 'The predictor, leagues and markets' })}
            </h3>
            <dl className="mt-clause__body mt-defs">
              {grade.map((d, i) => (
                <div key={i}>
                  <dt>
                    <span aria-hidden>8.{i + 1}</span> {d.dt}
                  </dt>
                  <dd>{d.dd}</dd>
                </div>
              ))}
            </dl>
          </article>

          <article id="desk" className="mt-clause" aria-labelledby="desk-h">
            <h3 id="desk-h">
              <span className="mt-cl-n" aria-hidden>
                9
              </span>
              {t('site.method.desk.title', { defaultValue: 'The AI desk' })}
            </h3>
            <div className="mt-clause__body">
              <p>
                {t('site.method.desk.p1', {
                  defaultValue:
                    'The desk summary is written by a language model that is handed only the facts we computed from the snapshot and told they are its sole source. Candidate names from the feed are fenced off as data. One summary is shared by every reader and regenerated only when a race is called or control changes, at most every 90 seconds. Beneath it, the bullet list is computed without any model at all.',
                })}
              </p>
            </div>
          </article>

          <article id="limits" className="mt-clause" aria-labelledby="limits-h">
            <h3 id="limits-h">
              <span className="mt-cl-n" aria-hidden>
                10
              </span>
              {t('site.method.limits.title', { defaultValue: 'Limits, plainly' })}
            </h3>
            <ol className="mt-clause__body mt-defs mt-limits">
              {limits.map((l, i) => (
                <li key={i}>
                  <span aria-hidden>10.{i + 1}</span>
                  <p>{l}</p>
                </li>
              ))}
            </ol>
          </article>
        </section>

        <section className="mt-take" aria-labelledby="el-dl-h">
          <div>
            <h2 id="el-dl-h">{t('site.method.dl.title', { defaultValue: 'Take the data' })}</h2>
            <p>
              {t('site.method.dl.body', {
                defaultValue:
                  'Every race as a spreadsheet, or the summary as JSON, for the election this page is showing.',
              })}
            </p>
          </div>
          <p className="mt-take__links">
            <a className="mt-btn mt-btn--solid" href={`/api/elections/races.csv?cycle=${live.param}`} download>
              {t('foot.csv', { defaultValue: 'Download every race as CSV' })}
            </a>
            <a className="mt-btn" href={`/api/elections/public?cycle=${live.param}`}>
              {t('foot.json', { defaultValue: 'JSON summary' })}
            </a>
            <ElLink section={null} className="mt-back">
              {t('site.method.back', { defaultValue: 'Back to the live board' })}
            </ElLink>
          </p>
        </section>
      </div>
    </div>
  );
}
