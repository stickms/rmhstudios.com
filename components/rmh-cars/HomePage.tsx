/**
 * The Mews' front page: a yard wall at dusk. Seven coach-house doors stand in a row along it, the pointer is the
 * lantern, and vertical scroll walks the wall sideways (pinned, wide screens only). The opening panel, the two
 * houses, the seven doors, the tariff plaque, the three promises and the closing line are all on the one wall; below
 * 900px, or when motion is reduced, it is a plain vertical list with the wall fully lit.
 *
 * The page is complete server HTML: scripts add the travel and the lamp, nothing else.
 */
import { useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { FARE_RATES, formatUsd } from '@/lib/rideshare/geo';
import { RIDE_REPORT_WINDOW_DAYS } from '@/lib/rideshare/report-window';
import { formatMetres } from '@/lib/rmh-cars/specs';
import { useWall } from './motion/useWall';
import { CarsLink, Cta } from './shared';
import { CoachSilhouette } from './CoachSilhouette';
import { useModels } from './models';

const ROMAN = ['I', 'II', 'III', 'IV', 'V', 'VI', 'VII'] as const;

export function HomePage() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const wall = useRef<HTMLDivElement>(null);
  useWall(wall);
  const shortest = models.reduce((a, b) => (a.dims.length < b.dims.length ? a : b));
  const longest = models.reduce((a, b) => (a.dims.length > b.dims.length ? a : b));
  const cheapest = models.reduce((a, b) => (a.info.fareMultiplier < b.info.fareMultiplier ? a : b));
  const dearest = models.reduce((a, b) => (a.info.fareMultiplier > b.info.fareMultiplier ? a : b));

  return (
    <div className="rmhc-pg mh-index" data-pg="index">
      <div ref={wall} className="mh-wall">
        <div className="mh-brick mh-brick-dim" aria-hidden="true" />
        <div className="mh-brick mh-brick-lit" aria-hidden="true" />
        <div className="mh-track">
          <header className="mh-panel mh-open">
            <p className="mh-kicker">{t('home-kicker', { defaultValue: 'The Royal Mews of RMH Studios' })}</p>
            <h1 className="mh-title">{t('brand-name', { defaultValue: 'RMH Cars' })}</h1>
            <p className="mh-tagline">
              {t('home-tagline', { defaultValue: 'Seven coachbuilt bodies, and the rideshare that sends them to your door.' })}
            </p>
            <p className="mh-line">
              {t('home-line-wall', {
                defaultValue: 'Choose a carriage, see its fare before you book, and be collected. Walk the wall to meet them.',
              })}
            </p>
            <div className="mh-actions">
              <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
              <Cta to="/rmh-cars/models" variant="line">
                {t('cta-showroom', { defaultValue: 'Tour the showroom' })}
              </Cta>
            </div>
          </header>

          <section className="mh-panel mh-houses" aria-labelledby="mh-houses-h">
            <p className="mh-kicker">{t('home-houses-kicker', { defaultValue: 'Under one roof' })}</p>
            <h2 className="mh-h2" id="mh-houses-h">
              {t('home-houses-title', { defaultValue: 'Two houses, one Mews' })}
            </h2>
            <p>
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
          </section>

          <section className="mh-doors-group" aria-labelledby="mh-doors-h">
            <h2 className="mh-sr" id="mh-doors-h">
              {t('home-doors-title', { defaultValue: 'The seven doors of the yard' })}
            </h2>
            <ol className="mh-doors">
              {models.map((m, i) => (
                <li key={m.slug} className="mh-door">
                  <CarsLink to={`/rmh-cars/models/${m.slug}`} className="mh-door-link">
                    <span className="mh-door-num" aria-hidden="true">
                      {ROMAN[i]}
                    </span>
                    <span className="mh-door-frame" aria-hidden="true">
                      <span className="mh-door-room">
                        <CoachSilhouette spec={m.body} frame="fleet" className="mh-door-car" />
                        <span className="mh-door-sill" />
                      </span>
                      <span className="mh-door-leaf" />
                    </span>
                    <span className="mh-door-name">{m.info.name}</span>
                    <span className="mh-door-epithet">{m.copy.epithet}</span>
                    <span className="mh-door-meta">
                      <span dir="ltr">{formatMetres(m.dims.length)}</span>
                      <span>{t('home-door-from', { defaultValue: 'after {{ancestor}}', ancestor: m.copy.ancestor.toLowerCase() })}</span>
                    </span>
                  </CarsLink>
                </li>
              ))}
            </ol>
          </section>

          <section className="mh-panel mh-tariff" aria-labelledby="mh-tariff-h">
            <p className="mh-kicker">{t('home-tariff-kicker', { defaultValue: 'The tariff' })}</p>
            <h2 className="mh-h2" id="mh-tariff-h">
              {t('home-tariff-title', { defaultValue: 'Every fare, in one line' })}
            </h2>
            <p className="mh-equation">
              {t('home-tariff-equation', {
                defaultValue: '({{base}} + {{perKm}} a km + {{perMin}} a minute) × the class',
                base: formatUsd(FARE_RATES.baseCents),
                perKm: formatUsd(FARE_RATES.perKmCents),
                perMin: formatUsd(FARE_RATES.perMinCents),
              })}
            </p>
            <p>
              {t('home-tariff-lede', {
                defaultValue: 'The same sum prices every trip in every class. The class multiplies it; nothing else does: no surge, no booking fee.',
              })}{' '}
              {t('home-tariff-minimum', {
                defaultValue: 'Never less than {{min}}. The class runs from ×{{low}} for {{lowName}} to ×{{high}} for {{highName}}.',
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
          </section>

          <section className="mh-panel mh-promises" aria-labelledby="mh-promises-h">
            <p className="mh-kicker">{t('home-safety-kicker', { defaultValue: 'On the road' })}</p>
            <h2 className="mh-h2" id="mh-promises-h">
              {t('home-safety-title', { defaultValue: 'Three promises' })}
            </h2>
            <ol className="mh-promise-list">
              <li>
                <h3 className="mh-h3">{t('home-promise-chat-title', { defaultValue: 'The chat closes itself' })}</h3>
                <p>
                  {t('home-promise-chat-body', {
                    defaultValue: 'Rider and driver can message only while a trip is under way. The moment it ends, or either of you blocks the other, the chat is off.',
                  })}
                </p>
              </li>
              <li>
                <h3 className="mh-h3">
                  {t('home-promise-report-title', { defaultValue: 'Report within {{days}} days', days: RIDE_REPORT_WINDOW_DAYS })}
                </h3>
                <p>
                  {t('home-promise-report-body', {
                    defaultValue: 'Any accepted trip can be reported for {{days}} days after it ends. Moderators see its times, its pickup and drop-off names and its chat; never your coordinates.',
                    days: RIDE_REPORT_WINDOW_DAYS,
                  })}
                </p>
              </li>
              <li>
                <h3 className="mh-h3">{t('home-promise-block-title', { defaultValue: 'A block works both ways' })}</h3>
                <p>
                  {t('home-promise-block-body', {
                    defaultValue: 'Block someone and your requests never reach them, theirs never reach you, and any chat between you closes.',
                  })}
                </p>
              </li>
            </ol>
            <CarsLink to="/rmh-cars/safety" className="mh-more">
              {t('home-safety-cta', { defaultValue: 'How we keep trips safe' })}
            </CarsLink>
          </section>

          <section className="mh-panel mh-close" aria-labelledby="mh-close-h">
            <p className="mh-kicker">{t('home-lineage-kicker', { defaultValue: 'Heritage' })}</p>
            <h2 className="mh-h2" id="mh-close-h">
              {t('home-lineage-title', { defaultValue: 'A carriage behind every car' })}
            </h2>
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
            <p className="mh-coach">{t('home-closing-line', { defaultValue: 'The coach is at the door.' })}</p>
            <p>{t('home-closing-body', { defaultValue: 'Request a ride in any of the seven classes, or bring your own car and drive for the Mews.' })}</p>
            <div className="mh-actions">
              <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
              <Cta to="/rmh-cars/drive" variant="line">
                {t('cta-drive', { defaultValue: 'Drive with us' })}
              </Cta>
            </div>
          </section>
        </div>
        <div className="mh-lamp" aria-hidden="true" />
      </div>
    </div>
  );
}
