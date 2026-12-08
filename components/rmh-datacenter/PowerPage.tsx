/**
 * /rmh-datacenter/power — a single-line electrical drawing you walk: utility to cabinet, left to right, the A path
 * above the B path.
 *
 * Four stations (utility, UPS, generation, distribution) each carry their own length of the drawing and their note; the
 * lengths join at the edges because both paths cross every boundary at the same height. With scripting and motion the
 * track is pinned and the scroll scrubs it sideways and runs the dashed "current" along both paths; without either, the
 * same track is a labelled, focusable region scrolled by hand, and every note is also in the page as text. "Lose the
 * utility" is a real control in both: it opens the A breaker, the A UPS holds for eight minutes, the A generator takes
 * the load after its stated delay, and the cabinet stays lit on B throughout. State is said in words and shown as an
 * open breaker, never by colour alone. The per-campus PUE table is read from `lib/datacenter/campuses.ts`, worst last.
 */
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import {
  CAMPUSES,
  FLEET_PUE,
  FLEET_RENEWABLE,
  FLEET_WUE,
  PUE_TARGET,
  TOTAL_HEAT_EXPORT_GWH,
} from '@/lib/datacenter/campuses';
import { DcLink, PanelHead } from './chrome';
import { Segment, type Feed, type DrawingLabels } from './PowerDrawing';
import { useCampusNames } from './useCampusNames';

/** Stated delay before the generator takes the load. */
const GEN_DELAY_MS = 2400;

export default function PowerPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const ranked = [...CAMPUSES].sort((a, b) => a.pue - b.pue);
  const worst = ranked[ranked.length - 1]!;

  const [feed, setFeed] = useState<Feed>('live');
  const [pinned, setPinned] = useState(false);
  const scene = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const timer = useRef(0);

  const stations = [
    {
      id: 'train-utility',
      label: t('pow-utility', { defaultValue: 'Utility' }),
      body: t('pow-utility-desc', {
        defaultValue:
          'Two feeds from separate substations on separate transmission paths at the four largest campuses; a single feed with a second ring connection at the two smallest.',
      }),
    },
    {
      id: 'train-ups',
      label: t('pow-ups', { defaultValue: 'UPS' }),
      body: t('pow-ups-desc', {
        defaultValue:
          'Two independent 2N lithium-ion trains per hall, each holding the full load for eight minutes — long enough for the generators, and short enough that nobody is tempted to treat the battery as a plan.',
      }),
    },
    {
      id: 'train-generation',
      label: t('pow-gen', { defaultValue: 'Generation' }),
      body: t('pow-gen-desc', {
        defaultValue:
          'N+1 diesel plant with 72 hours of fuel on site and two contracted resupply routes. Started under load monthly and run to full rated output twice a year.',
      }),
    },
    {
      id: 'train-distribution',
      label: t('pow-dist', { defaultValue: 'Distribution' }),
      body: t('pow-dist-desc', {
        defaultValue:
          'A+B busway to every cabinet, metered per outlet, with the readings exposed in the portal and over the API at one-minute resolution.',
      }),
    },
  ];

  const labels: DrawingLabels = {
    titleBlock: t('pow-tb-title', { defaultValue: 'MAIN POWER TRAIN, ONE-LINE' }),
    sheet: t('pow-tb-sheet', { defaultValue: 'SHEET' }),
    scale: t('pow-tb-scale', { defaultValue: 'SCALE' }),
    scaleValue: t('pow-tb-scale-v', { defaultValue: 'NONE' }),
    rev: t('pow-tb-rev', { defaultValue: 'REV' }),
    of: '',
    genStart: t('pow-svg-gen-start', { defaultValue: 'STARTING' }),
    genReady: t('pow-svg-gen-ready', { defaultValue: 'READY' }),
    upsFull: t('pow-svg-ups-full', { defaultValue: 'CHARGED 8:00' }),
    cabinet: t('pow-svg-cab', { defaultValue: 'CABINET, 40 kW' }),
    ats: t('pow-svg-ats', { defaultValue: 'ATS' }),
    busA: t('pow-svg-bus-a', { defaultValue: 'BUSWAY A' }),
    busB: t('pow-svg-bus-b', { defaultValue: 'BUSWAY B' }),
    dead: t('pow-svg-dead', { defaultValue: 'A FEED: DEAD' }),
    live: t('pow-svg-live', { defaultValue: 'LIVE' }),
    open: t('pow-svg-open', { defaultValue: 'BREAKER OPEN' }),
    hold: t('pow-svg-hold', { defaultValue: 'HOLDING' }),
    gen: t('pow-svg-gen', { defaultValue: 'ON GENERATOR' }),
  };

  const lose = () => {
    window.clearTimeout(timer.current);
    if (feed !== 'live') {
      setFeed('live');
      return;
    }
    setFeed('lost');
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    timer.current = window.setTimeout(() => setFeed('gen'), reduced ? 0 : GEN_DELAY_MS);
  };
  useEffect(() => () => window.clearTimeout(timer.current), []);

  // Pinned scrub: the scroll through the scene's height is the walk along the track.
  // Pinned only from 900px up: below it nothing is sticky, the drawing is a plain scroller the reader pans by hand.
  const [wide, setWide] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia('(min-width: 900px)');
    const on = () => setWide(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  useEffect(() => {
    if (!wide || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const sc = scene.current;
    const tr = track.current;
    if (!sc || !tr) return;
    setPinned(true);
    let raf = 0;
    const measure = () => {
      const travel = Math.max(0, tr.scrollWidth - tr.parentElement!.clientWidth);
      sc.style.setProperty('--pw-h', `${travel + window.innerHeight}px`);
      const v = tr.parentElement!.clientHeight;
      if (v) sc.style.setProperty('--pw-stage-js', `${Math.max(380, v)}px`);
      read();
    };
    const read = () => {
      raf = 0;
      const r = sc.getBoundingClientRect();
      const travel = Math.max(1, tr.scrollWidth - tr.parentElement!.clientWidth);
      const p = Math.max(0, Math.min(1, -r.top / Math.max(1, r.height - window.innerHeight)));
      const dir = -1; // the drawing is a technical sheet and runs left to right in every language
      sc.style.setProperty('--pw-x', `${dir * p * travel}px`);
      sc.style.setProperty('--pw-p', p.toFixed(4));
    };
    const onScroll = () => {
      if (!raf) raf = requestAnimationFrame(read);
    };
    measure();
    window.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', measure);
    return () => {
      window.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', measure);
      if (raf) cancelAnimationFrame(raf);
      setPinned(false);
    };
  }, [wide]);

  const aLine =
    feed === 'live'
      ? t('pow-st-a-live', { defaultValue: 'A feed: live' })
      : t('pow-st-a-dead', { defaultValue: 'A feed: dead, breaker open' });
  const upsLine =
    feed === 'live'
      ? t('pow-st-ups-live', { defaultValue: 'A UPS: charged, on standby' })
      : feed === 'lost'
        ? t('pow-st-ups-hold', { defaultValue: 'A UPS: holding the hall on battery, 8 minutes in hand' })
        : t('pow-st-ups-rest', { defaultValue: 'A UPS: relieved, recharging' });
  const genLine =
    feed === 'live'
      ? t('pow-st-gen-ready', { defaultValue: 'Generator A: ready' })
      : feed === 'lost'
        ? t('pow-st-gen-start', { defaultValue: 'Generator A: starting, takes the load in about 10 seconds' })
        : t('pow-st-gen-carry', { defaultValue: 'Generator A: carrying the hall' });
  const cabLine = t('pow-st-cab', { defaultValue: 'Cabinet: lit on the B path throughout' });

  return (
    <div className="pw-page">
      <div className="dc-stripe" aria-hidden="true" />
      <header className="pw-intro">
        <PanelHead id="power" />
        <h1 className="pw-h1">{t('pow-title-power', { defaultValue: 'Power' })}</h1>
        <p className="pw-deck">
          {t('pow-description', {
            defaultValue: 'Where the watts go, published per campus with the worst one included.',
          })}
        </p>
        <p className="pw-lede">
          {t('pow-lede-power', {
            defaultValue:
              'Two utility feeds, two UPS trains, two generator plants and two paths to every cabinet, either of which can fail on its own. Everything below is a trailing twelve-month figure, which means it includes the heat waves.',
          })}
        </p>
      </header>

      <section className="pw-walk" aria-labelledby="pw-s1">
        <div className="pw-walk-head">
          <p className="dc-label pw-kicker">{t('pow-s1-kicker', { defaultValue: 'The train' })}</p>
          <h2 id="pw-s1" className="pw-h2">
            {t('pow-s1-heading', { defaultValue: 'From the substation to the PDU' })}
          </h2>
          <p className="pw-lede">
            {t('pow-s1-lede', {
              defaultValue:
                'Every hall is fed by two independent paths from the utility to the cabinet, and each path is sized to carry the whole load on its own. Concurrent maintainability is the design goal: any component can be taken out for work with the hall still running on the other side.',
            })}
          </p>
        </div>

        <div ref={scene} className="pw-scene" data-pin={pinned ? 'on' : 'off'} data-feed={feed}>
          <div className="pw-stick">
            <div className="pw-ctl">
              <button type="button" className="pw-toggle" aria-pressed={feed !== 'live'} onClick={lose}>
                <svg className="pw-toggle-sym" viewBox="0 0 24 24" aria-hidden="true">
                  <rect x="3" y="3" width="18" height="18" />
                  <path d={feed === 'live' ? 'M7 7L17 17M7 17L17 7' : 'M6 18L18 6'} />
                </svg>
                {feed === 'live'
                  ? t('pow-lose', { defaultValue: 'Lose the utility' })
                  : t('pow-restore', { defaultValue: 'Restore the utility' })}
              </button>
              <ul className="pw-status" role="status" aria-live="polite">
                <li>{aLine}</li>
                <li>{upsLine}</li>
                <li>{genLine}</li>
                <li>{cabLine}</li>
              </ul>
            </div>
            <p className="dc-label pw-pan" aria-hidden="true">
              {t('pow-pan', { defaultValue: 'Drag the drawing sideways: the feeds run on to the right' })}
            </p>
            <div
              className="pw-view"
              {...(pinned
                ? {}
                : {
                    tabIndex: 0,
                    role: 'region',
                    'aria-label': t('pow-region-label', {
                      defaultValue: 'The one-line drawing of the power train, scrollable sideways',
                    }),
                  })}
            >
              <div ref={track} className="pw-track">
                {stations.map((s, i) => (
                  <article key={s.id} id={s.id} className="pw-station" style={{ '--pw-i': i } as CSSProperties}>
                    <div className="pw-draw">
                      <Segment i={i} feed={feed} l={labels} />
                      <p className="pw-n">{String(i + 1).padStart(2, '0')}</p>
                      <h3 className="pw-title">{s.label}</h3>
                      <p className="pw-note">{s.body}</p>
                    </div>
                  </article>
                ))}
              </div>
            </div>
            {/* On a phone the drawing is wider than the screen, so each sheet's own title block would be cut by the
                viewport. One title block for the set stays under the drawing instead, inside the gutter. */}
            <dl className="pw-tbh" aria-hidden="true">
              <div className="pw-tbh-t">
                <dt>{labels.titleBlock}</dt>
              </div>
              <div>
                <dt>{labels.sheet}</dt>
                <dd>E-101 – E-104</dd>
              </div>
              <div>
                <dt>{labels.scale}</dt>
                <dd>{labels.scaleValue}</dd>
              </div>
              <div>
                <dt>{labels.rev}</dt>
                <dd>C</dd>
              </div>
            </dl>
          </div>
        </div>
      </section>

      <section className="pw-eff" aria-labelledby="pw-s2">
        <div className="pw-eff-head">
          <p className="dc-label pw-kicker">{t('pow-s2-kicker', { defaultValue: 'Efficiency' })}</p>
          <h2 id="pw-s2" className="pw-h2">
            {t('pow-s2-heading', { defaultValue: 'PUE per campus, worst included' })}
          </h2>
          <p className="pw-lede">
            {t('pow-s2-lede', {
              defaultValue:
                'Singapore is the outlier and stays on the list. A tropical hall running 40 kW cabinets on liquid will never post a Dublin number, and hiding it behind a fleet average would misrepresent both.',
            })}
          </p>
          <dl className="pw-stats">
            <div>
              <dt>{t('pow-stat-pue', { defaultValue: 'Fleet PUE' })}</dt>
              <dd>{FLEET_PUE.toFixed(2)}</dd>
            </div>
            <div>
              <dt>{t('pow-stat-renew', { defaultValue: 'Renewable' })}</dt>
              <dd>{Math.round(FLEET_RENEWABLE * 100)}%</dd>
            </div>
            <div>
              <dt>{t('pow-stat-wue', { defaultValue: 'Fleet WUE' })}</dt>
              <dd>{FLEET_WUE.toFixed(2)}</dd>
            </div>
            <div>
              <dt>{t('pow-stat-heat', { defaultValue: 'Heat exported' })}</dt>
              <dd>{TOTAL_HEAT_EXPORT_GWH} GWh</dd>
            </div>
          </dl>
        </div>
        <div>
          <ol className="pw-pue">
            {ranked.map((c) => (
              <li key={c.id} data-over={c.pue > PUE_TARGET ? 'true' : undefined}>
                <DcLink to={`/rmh-datacenter/facilities/${c.id}`} className="pw-pue-row">
                  <span className="pw-pue-name">
                    <span className="pw-mono">{c.code}</span> {names[c.id]}
                    {c.id === worst.id && <span className="pw-worst">{t('pow-worst', { defaultValue: 'worst' })}</span>}
                  </span>
                  <span className="pw-pue-bar" data-dc-light="" aria-hidden="true">
                    <span className="dc-fill" style={{ inlineSize: `${((c.pue - 1) / 0.4) * 100}%`, '--n': 20 } as CSSProperties} />
                  </span>
                  <span className="pw-mono pw-pue-v">{c.pue.toFixed(2)}</span>
                </DcLink>
              </li>
            ))}
          </ol>
          <p className="pw-note-s">
            {t('pow-s2-note-v3', {
              defaultValue:
                'The bar is total facility power divided by IT load, measured at the utility intake and averaged over the trailing twelve months, drawn from 1.00 to a 1.40 floor. A shorter bar is a better ratio, and a campus above the 1.20 target is marked.',
            })}
          </p>
        </div>
      </section>

      <section className="pw-heat" aria-labelledby="pw-s4">
        <div>
          <p className="dc-label pw-kicker">{t('pow-s4-kicker', { defaultValue: 'Afterwards' })}</p>
          <h2 id="pw-s4" className="pw-h2">
            {t('pow-s4-heading', { defaultValue: 'The heat has somewhere to go' })}
          </h2>
          <p className="pw-lede">
            {t('pow-s4-lede', {
              defaultValue:
                'A datacenter converts almost all of its electricity into low-grade heat. Rejecting that to the sky is the default; selling it into a district loop is better, and at Frankfurt it is what happens.',
            })}
          </p>
        </div>
        <dl className="pw-defs">
          <div>
            <dt>{t('pow-heat-fra', { defaultValue: 'Frankfurt · 42 °C out' })}</dt>
            <dd>
              {t('pow-heat-fra-desc', {
                defaultValue:
                  'Recovered water leaves FRA-03 into the municipal heating loop at 42 °C, roughly 14 GWh over the last twelve months — about 1,300 homes through a German winter.',
              })}
            </dd>
          </div>
          <div>
            <dt>{t('pow-heat-water', { defaultValue: 'Water, counted' })}</dt>
            <dd>
              {t('pow-heat-water-desc', {
                defaultValue:
                  'Fleet WUE is 0.31 L/kWh and Hillsboro is 0.21. Evaporative cooling trades water for electricity, so publishing PUE without WUE tells only the flattering half of that trade.',
              })}
            </dd>
          </div>
          <div className="pw-links">
            <DcLink to="/rmh-datacenter/cooling" className="pw-link">
              {t('pow-to-cooling', { defaultValue: 'The three cooling loops, and the thermal window' })}
            </DcLink>
            <DcLink to="/rmh-datacenter/sustainability" className="pw-link">
              {t('pow-to-sustainability', { defaultValue: 'Where every campus buys its power' })}
            </DcLink>
          </div>
        </dl>
      </section>

      <section className="pw-cta" aria-labelledby="pw-cta-h">
        <p className="dc-label pw-kicker">{t('pow-cta-kicker', { defaultValue: 'Reporting' })}</p>
        <h2 id="pw-cta-h" className="pw-h2">
          {t('pow-cta-heading', { defaultValue: 'Your share of all of this, monthly' })}
        </h2>
        <p className="pw-lede">
          {t('pow-cta-body', {
            defaultValue:
              'Customers get their own energy, water and carbon attribution against measured load rather than a floor-space ratio — the numbers a sustainability report can actually be built from.',
          })}
        </p>
        <DcLink to="/rmh-datacenter/contact" intent="Sustainability reporting" className="pw-btn">
          {t('pow-cta-button', { defaultValue: 'Ask for a sample report' })}
        </DcLink>
      </section>
      <div className="dc-stripe" aria-hidden="true" />
    </div>
  );
}
