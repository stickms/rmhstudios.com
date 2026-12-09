/**
 * The Mews' front page: the wall of the coach-houses at night. The first screen is the wall itself: a sign-writer's
 * fascia board with the name painted on it, a gas lantern, and seven boarded doors in a row, each as wide as the body
 * stood behind it (true relative scale: the bicycle's door is a third of the helicopter's). The pointer is a second
 * lantern: the door it lights swings open on an albumen photograph of its body, framed in its livery panel. One quiet
 * action sits in the plinth.
 *
 * Wide, with motion allowed, the wall is pinned and scroll walks it sideways (`useWall`). Narrower, or under reduced
 * motion, it is a strip you swipe or tab along, every door open and every body lit. Below the wall the rest of the
 * Mews is plain text. The page is complete server HTML; scripts add the travel, the lamp and the doors' swing.
 */
import { useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { FARE_RATES, formatUsd } from '@/lib/rideshare/geo';
import { RIDE_REPORT_WINDOW_DAYS } from '@/lib/rideshare/report-window';
import { formatMetres } from '@/lib/rmh-cars/specs';
import { useWall } from './motion/useWall';
import { CarsLink, Cta } from './shared';
import { coachworkBox } from './Coachwork';
import { useModels } from './models';

/** Metres of wall either side of a body: a door is as wide as the body (or its rotor) plus this. */
const DOOR_MARGIN = 1.5;
/** A door stands this many metres high, whatever stands behind it. */
const DOOR_HEIGHT = 4;

/** Pixel width of each `door-<slug>.webp` (all 486 high), so the picture reserves its box before it loads. */
const DOOR_PLATE_PX: Record<string, [number]> = {
  x: [821],
  comfort: [875],
  black: [918],
  green: [836],
  xl: [933],
  bike: [462],
  heli: [1113],
};

const STRAPS = ['18%', '50%', '82%'] as const;

function Leaf({ side, number }: { side: 'a' | 'b'; number?: number }) {
  return (
    <span className={`mh-leaf mh-leaf-${side}`}>
      {STRAPS.map((y) => (
        <span key={y} className="mh-strap" style={{ insetBlockStart: y }} />
      ))}
      {number ? <span className="mh-painted">{number}</span> : <span className="mh-ring" />}
    </span>
  );
}

/** An iron gas lantern on a wall bracket, drawn in line. */
function Lantern() {
  return (
    <svg className="mh-lantern" viewBox="0 0 64 96" aria-hidden="true" focusable="false">
      <path d="M2 6H34Q52 6 52 22V28" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" />
      <path d="M2 14Q20 14 34 6" fill="none" stroke="currentColor" strokeWidth="2" />
      <circle cx="52" cy="30" r="3" fill="currentColor" />
      <path d="M40 34H64L60 42H44Z" fill="currentColor" />
      <path d="M44 42H60L63 80H41Z" className="mh-lantern-glass" stroke="currentColor" strokeWidth="2.5" />
      <path d="M52 48C48 56 49 64 52 70C55 64 56 56 52 48Z" className="mh-lantern-flame" />
      <path d="M41 80H63L60 88H44Z" fill="currentColor" />
      <path d="M52 42V80M46 42L44 80M58 42L60 80" stroke="currentColor" strokeWidth="1.2" fill="none" />
    </svg>
  );
}

export function HomePage() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const run = useRef<HTMLDivElement>(null);
  const wall = useRef<HTMLDivElement>(null);
  useWall(wall, run);
  const shortest = models.reduce((a, b) => (a.dims.length < b.dims.length ? a : b));
  const longest = models.reduce((a, b) => (a.dims.length > b.dims.length ? a : b));
  const cheapest = models.reduce((a, b) => (a.info.fareMultiplier < b.info.fareMultiplier ? a : b));
  const dearest = models.reduce((a, b) => (a.info.fareMultiplier > b.info.fareMultiplier ? a : b));

  return (
    <div className="rmhc-pg mh-index" data-pg="index">
      <div ref={run} className="mh-run">
        <div ref={wall} className="mh-wall">
          <div className="mh-brick mh-brick-dim" aria-hidden="true" />
          <div className="mh-brick mh-brick-lit" aria-hidden="true" />

          <header className="mh-fascia">
            <p className="mh-fascia-kicker">{t('home-kicker', { defaultValue: 'The Royal Mews of RMH Studios' })}</p>
            <h1 className="mh-fascia-name">{t('brand-name', { defaultValue: 'RMH Cars' })}</h1>
            <p className="mh-fascia-tag">
              {t('home-tagline', {
                defaultValue: 'Seven coachbuilt bodies, and the rideshare that sends them to your door.',
              })}
            </p>
            <Lantern />
          </header>

          <section className="mh-stage" aria-labelledby="mh-doors-h">
            <h2 className="mh-sr" id="mh-doors-h">
              {t('home-doors-title', { defaultValue: 'The seven doors of the yard' })}
            </h2>
            <ol className="mh-doors">
              {models.map((m, i) => {
                const box = coachworkBox(m.body);
                const width = box.width + DOOR_MARGIN;
                return (
                  <li
                    key={m.slug}
                    className="mh-door"
                    data-model={m.slug}
                    style={{ ['--dm' as string]: width, ['--dh' as string]: DOOR_HEIGHT }}
                  >
                    <CarsLink to={`/rmh-cars/models/${m.slug}`} className="mh-door-link">
                      <span className="mh-opening" aria-hidden="true">
                        <span className="mh-room">
                          <img
                            className="mh-door-plate"
                            src={`/images/rmh-cars/door-${m.slug}.webp`}
                            width={DOOR_PLATE_PX[m.slug]?.[0]}
                            height={486}
                            alt=""
                            decoding="async"
                            loading={i < 3 ? 'eager' : 'lazy'}
                            // the site's media-reveal script stamps `data-loaded` on an <img> as it loads
                            suppressHydrationWarning
                          />
                        </span>
                        <Leaf side="a" number={i + 1} />
                        <Leaf side="b" />
                      </span>
                      <span className="mh-plaque">
                        <span className="mh-door-no" aria-hidden="true">
                          {i + 1}
                        </span>
                        <span className="mh-door-name">{m.info.name}</span>
                        <span className="mh-door-epithet">{m.copy.epithet}</span>
                        <span className="mh-door-meta">
                          <span dir="ltr">{formatMetres(m.dims.length)}</span>
                          <span>
                            {t('home-door-from', {
                              defaultValue: 'after {{ancestor}}',
                              ancestor: m.copy.ancestor.toLowerCase(),
                            })}
                          </span>
                        </span>
                      </span>
                    </CarsLink>
                  </li>
                );
              })}
            </ol>
          </section>

          <div className="mh-plinth">
            <p className="mh-plinth-line">
              {t('home-plinth-yard', {
                defaultValue: 'Seven bodies stand in the yard. Choose one and be collected.',
              })}
            </p>
            <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
          </div>
          <div className="mh-pool" aria-hidden="true" />
          <div className="mh-lamp" aria-hidden="true" />
        </div>
      </div>

      <div className="mh-after">
        <section className="mh-row" aria-labelledby="mh-houses-h">
          <div className="mh-row-head">
            <p className="mh-kicker">{t('home-houses-kicker', { defaultValue: 'Under one roof' })}</p>
            <h2 className="mh-h2" id="mh-houses-h">
              {t('home-houses-title', { defaultValue: 'Two houses, one Mews' })}
            </h2>
          </div>
          <div className="mh-row-body">
            <p className="mh-lede">
              {t('home-houses-lede', {
                defaultValue:
                  'The coach-house keeps the bodies; the yard sends them out. One side of the Mews is a showroom you can walk round. The other is a working rideshare with a map, a meter and a driver.',
              })}
            </p>
            <div className="mh-two">
              <div>
                <h3 className="mh-h3">{t('home-showroom-title', { defaultValue: 'Seven bodies, one hull' })}</h3>
                <p>
                  {t('home-showroom-body', {
                    defaultValue:
                      'Every body is lofted from the same handful of cross-sections, from the {{short}} {{shortName}} to the {{long}} {{longName}}. Turn any of them in 3D, read its draught, and meet the carriage it descends from.',
                    short: formatMetres(shortest.dims.length),
                    shortName: shortest.info.name,
                    long: formatMetres(longest.dims.length),
                    longName: longest.info.name,
                  })}
                </p>
                <CarsLink to="/rmh-cars/models" className="mh-more">
                  {t('cta-showroom', { defaultValue: 'Tour the showroom' })}
                </CarsLink>
              </div>
              <div>
                <h3 className="mh-h3">{t('home-yard-title', { defaultValue: 'A rideshare that runs' })}</h3>
                <p>
                  {t('home-yard-body', {
                    defaultValue:
                      'Set a pickup and a drop-off on OpenStreetMap, pick one of seven classes and see the fare before you book. A vetted driver claims the trip; you follow them on the map, chat while the trip is under way, and tip if they earned it.',
                  })}
                </p>
                <p className="mh-links">
                  <CarsLink to="/rmh-cars/ride" className="mh-more">
                    {t('cta-ride', { defaultValue: 'Request a ride' })}
                  </CarsLink>
                  <CarsLink to="/rmh-cars/drive" className="mh-more">
                    {t('cta-drive', { defaultValue: 'Drive with us' })}
                  </CarsLink>
                </p>
              </div>
            </div>
          </div>
        </section>

        <section className="mh-row" aria-labelledby="mh-tariff-h">
          <div className="mh-row-head">
            <p className="mh-kicker">{t('home-tariff-kicker', { defaultValue: 'The tariff' })}</p>
            <h2 className="mh-h2" id="mh-tariff-h">
              {t('home-tariff-title', { defaultValue: 'Every fare, in one line' })}
            </h2>
          </div>
          <div className="mh-row-body">
            <p className="mh-equation" dir="auto">
              {t('home-tariff-equation', {
                defaultValue: '({{base}} + {{perKm}} a km + {{perMin}} a minute) × the class',
                base: formatUsd(FARE_RATES.baseCents),
                perKm: formatUsd(FARE_RATES.perKmCents),
                perMin: formatUsd(FARE_RATES.perMinCents),
              })}
            </p>
            <p className="mh-lede">
              {t('home-tariff-lede', {
                defaultValue:
                  'The same sum prices every trip in every class. The class multiplies it; nothing else does: no surge, no booking fee.',
              })}{' '}
              {t('home-tariff-minimum', {
                defaultValue:
                  'Never less than {{min}}. The class runs from ×{{low}} for {{lowName}} to ×{{high}} for {{highName}}.',
                min: formatUsd(FARE_RATES.minimumCents),
                low: cheapest.info.fareMultiplier,
                lowName: cheapest.info.name,
                high: dearest.info.fareMultiplier,
                highName: dearest.info.name,
              })}
            </p>
            <CarsLink to="/rmh-cars/fares" className="mh-more">
              {t('home-tariff-cta', { defaultValue: 'Read the tariff' })}
            </CarsLink>
          </div>
        </section>

        <section className="mh-row" aria-labelledby="mh-promises-h">
          <div className="mh-row-head">
            <p className="mh-kicker">{t('home-safety-kicker', { defaultValue: 'On the road' })}</p>
            <h2 className="mh-h2" id="mh-promises-h">
              {t('home-safety-title', { defaultValue: 'Three promises' })}
            </h2>
          </div>
          <div className="mh-row-body">
            <ol className="mh-promise-list">
              <li>
                <h3 className="mh-h3">{t('home-promise-chat-title', { defaultValue: 'The chat closes itself' })}</h3>
                <p>
                  {t('home-promise-chat-body', {
                    defaultValue:
                      'Rider and driver can message only while a trip is under way. The moment it ends, or either of you blocks the other, the chat is off.',
                  })}
                </p>
              </li>
              <li>
                <h3 className="mh-h3">
                  {t('home-promise-report-title', {
                    defaultValue: 'Report within {{days}} days',
                    days: RIDE_REPORT_WINDOW_DAYS,
                  })}
                </h3>
                <p>
                  {t('home-promise-report-body', {
                    defaultValue:
                      'Any accepted trip can be reported for {{days}} days after it ends. Moderators see its times, its pickup and drop-off names and its chat; never your coordinates.',
                    days: RIDE_REPORT_WINDOW_DAYS,
                  })}
                </p>
              </li>
              <li>
                <h3 className="mh-h3">{t('home-promise-block-title', { defaultValue: 'A block works both ways' })}</h3>
                <p>
                  {t('home-promise-block-body', {
                    defaultValue:
                      'Block someone and your requests never reach them, theirs never reach you, and any chat between you closes.',
                  })}
                </p>
              </li>
            </ol>
            <CarsLink to="/rmh-cars/safety" className="mh-more">
              {t('home-safety-cta', { defaultValue: 'How we keep trips safe' })}
            </CarsLink>
          </div>
        </section>

        <section className="mh-row" aria-labelledby="mh-close-h">
          <div className="mh-row-head">
            <p className="mh-kicker">{t('home-lineage-kicker', { defaultValue: 'Heritage' })}</p>
            <h2 className="mh-h2" id="mh-close-h">
              {t('home-lineage-title', { defaultValue: 'A carriage behind every car' })}
            </h2>
          </div>
          <div className="mh-row-body">
            <ul className="mh-lineage">
              {models.map((m) => (
                <li key={m.slug}>
                  <CarsLink to={`/rmh-cars/models/${m.slug}`} className="mh-lineage-row">
                    <span className="mh-lineage-name">{m.info.name}</span>
                    <span className="mh-lineage-rule" aria-hidden="true" />
                    <span className="mh-lineage-ancestor">{m.copy.ancestor}</span>
                  </CarsLink>
                </li>
              ))}
            </ul>
            <CarsLink to="/rmh-cars/heritage" className="mh-more">
              {t('home-lineage-cta', { defaultValue: 'From coach-house to kerb' })}
            </CarsLink>
          </div>
        </section>

        <section className="mh-row mh-close" aria-labelledby="mh-coach-h">
          <div className="mh-row-head">
            <h2 className="mh-coach" id="mh-coach-h">
              {t('home-closing-line', { defaultValue: 'The coach is at the door.' })}
            </h2>
          </div>
          <div className="mh-row-body">
            <p className="mh-lede">
              {t('home-closing-body', {
                defaultValue:
                  'Request a ride in any of the seven classes, or bring your own car and drive for the Mews.',
              })}
            </p>
            <div className="mh-actions">
              <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
              <Cta to="/rmh-cars/drive" variant="line">
                {t('cta-drive', { defaultValue: 'Drive with us' })}
              </Cta>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
