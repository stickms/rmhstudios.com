/**
 * The Mews' front page: the door panel, the two houses (showroom and rideshare),
 * the procession of the fleet at one scale (pinned), the tariff in one line,
 * the three promises of the safety page, the lineage, and the closing band.
 */
import { useTranslation } from 'react-i18next';
import { FARE_RATES, formatUsd } from '@/lib/rideshare/geo';
import { RIDE_REPORT_WINDOW_DAYS } from '@/lib/rideshare/report-window';
import { useMewsMotion } from './motion/useMewsMotion';
import { Procession } from './motion/Procession';
import { CarsLink, ClosingBand, Cta, PageHero, SectionHead } from './shared';
import { AcanthusFrieze, CoachWheel, FrameOrnament } from './ornament';
import { CoachSilhouette } from './CoachSilhouette';
import { useModels } from './models';
import { formatMetres } from '@/lib/rmh-cars/specs';
import { DoorReveal, LanternTunnel } from './fx/effects';

export function HomePage() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const ref = useMewsMotion<HTMLDivElement>();
  const shortest = models.reduce((a, b) => (a.dims.length < b.dims.length ? a : b));
  const longest = models.reduce((a, b) => (a.dims.length > b.dims.length ? a : b));
  const cheapest = models.reduce((a, b) => (a.info.fareMultiplier < b.info.fareMultiplier ? a : b));
  const dearest = models.reduce((a, b) => (a.info.fareMultiplier > b.info.fareMultiplier ? a : b));

  return (
    <div ref={ref} className="rmhc-page">
      <PageHero
        kicker={t('home-kicker', { defaultValue: 'The Royal Mews of RMH Studios' })}
        title={t('brand-name', { defaultValue: 'RMH Cars' })}
        line={t('home-line', {
          defaultValue:
            'Seven coachbuilt bodies, and the rideshare that sends them to your door. Choose a carriage, see its fare before you book, and be collected.',
        })}
      >
        <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
        <Cta to="/rmh-cars/models" variant="line">
          {t('cta-showroom', { defaultValue: 'Tour the showroom' })}
        </Cta>
      </PageHero>

      <DoorReveal />

      <section className="rmhc-sec">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('home-houses-kicker', { defaultValue: 'Under one roof' })}
            title={t('home-houses-title', { defaultValue: 'Two houses, one Mews' })}
            lede={t('home-houses-lede', {
              defaultValue:
                'The coach-house keeps the bodies; the yard sends them out. One side of the Mews is a showroom you can walk round. The other is a working rideshare with a map, a meter and a driver.',
            })}
          />
          <div className="rmhc-pair">
            <article className="rmhc-frame rmhc-door" data-rise="">
              <FrameOrnament />
              <p className="rmhc-kicker">{t('home-showroom-kicker', { defaultValue: 'The showroom' })}</p>
              <h3 className="rmhc-heading">{t('home-showroom-title', { defaultValue: 'Seven bodies, one hull' })}</h3>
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
              <Cta to="/rmh-cars/models" variant="line">
                {t('cta-showroom', { defaultValue: 'Tour the showroom' })}
              </Cta>
            </article>
            <article className="rmhc-frame rmhc-door rmhc-door-green" data-rise="">
              <FrameOrnament />
              <p className="rmhc-kicker">{t('home-yard-kicker', { defaultValue: 'The yard' })}</p>
              <h3 className="rmhc-heading">{t('home-yard-title', { defaultValue: 'A rideshare that runs' })}</h3>
              <p>
                {t('home-yard-body', {
                  defaultValue:
                    'Set a pickup and a drop-off on OpenStreetMap, pick one of seven classes and see the fare before you book. A vetted driver claims the trip; you follow them on the map, chat while the trip is under way, and tip if they earned it.',
                })}
              </p>
              <div className="rmhc-inline-actions">
                <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
                <Cta to="/rmh-cars/drive" variant="line">
                  {t('cta-drive', { defaultValue: 'Drive with us' })}
                </Cta>
              </div>
            </article>
          </div>
        </div>
      </section>

      <Procession
        head={
          <SectionHead
            kicker={t('home-proc-kicker', { defaultValue: 'The procession' })}
            title={t('home-proc-title', { defaultValue: 'The whole fleet, to one scale' })}
            lede={t('home-proc-lede', {
              defaultValue: 'Drawn in metres from the measurements the 3D bodies are built from, so the bike is as small beside the helicopter as it would be in the yard.',
            })}
          />
        }
      >
        {models.map((m) => (
          <li key={m.slug} className="rmhc-proc-item">
            <CoachSilhouette spec={m.body} frame="fleet" flip className="rmhc-proc-body" />
            <CarsLink to={`/rmh-cars/models/${m.slug}`} className="rmhc-proc-caption">
              <span className="rmhc-proc-name">{m.info.name}</span>
              <span className="rmhc-proc-epithet">{m.copy.epithet}</span>
            </CarsLink>
          </li>
        ))}
      </Procession>

      <AcanthusFrieze />

      <section className="rmhc-sec">
        <div className="rmhc-wrap rmhc-split">
          <SectionHead
            kicker={t('home-tariff-kicker', { defaultValue: 'The tariff' })}
            title={t('home-tariff-title', { defaultValue: 'Every fare, in one line' })}
            lede={t('home-tariff-lede', {
              defaultValue: 'The same sum prices every trip in every class. The class multiplies it; nothing else does: no surge, no booking fee.',
            })}
          />
          <div className="rmhc-frame rmhc-equation" data-rise="">
            <FrameOrnament />
            <p className="rmhc-equation-line">
              {t('home-tariff-equation', {
                defaultValue: '({{base}} + {{perKm}} a km + {{perMin}} a minute) × the class',
                base: formatUsd(FARE_RATES.baseCents),
                perKm: formatUsd(FARE_RATES.perKmCents),
                perMin: formatUsd(FARE_RATES.perMinCents),
              })}
            </p>
            <p className="rmhc-equation-note">
              {t('home-tariff-minimum', {
                defaultValue: 'Never less than {{min}}. The class runs from ×{{low}} for {{lowName}} to ×{{high}} for {{highName}}.',
                min: formatUsd(FARE_RATES.minimumCents),
                low: cheapest.info.fareMultiplier,
                lowName: cheapest.info.name,
                high: dearest.info.fareMultiplier,
                highName: dearest.info.name,
              })}
            </p>
            <Cta to="/rmh-cars/fares" variant="line">
              {t('home-tariff-cta', { defaultValue: 'Read the tariff' })}
            </Cta>
          </div>
        </div>
      </section>

      <section className="rmhc-sec rmhc-sec-dark rmhc-roll">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('home-safety-kicker', { defaultValue: 'On the road' })}
            title={t('home-safety-title', { defaultValue: 'Three promises' })}
          />
          <ol className="rmhc-promises">
            <li data-rise="">
              <CoachWheel className="rmhc-promise-wheel" spokes={10} />
              <h3 className="rmhc-heading">{t('home-promise-chat-title', { defaultValue: 'The chat closes itself' })}</h3>
              <p>
                {t('home-promise-chat-body', {
                  defaultValue: 'Rider and driver can message only while a trip is under way. The moment it ends, or either of you blocks the other, the chat is off.',
                })}
              </p>
            </li>
            <li data-rise="">
              <CoachWheel className="rmhc-promise-wheel" spokes={12} />
              <h3 className="rmhc-heading">{t('home-promise-report-title', { defaultValue: 'Report within {{days}} days', days: RIDE_REPORT_WINDOW_DAYS })}</h3>
              <p>
                {t('home-promise-report-body', {
                  defaultValue: 'Any accepted trip can be reported for {{days}} days after it ends. Moderators see its times, its pickup and drop-off names and its chat; never your coordinates.',
                  days: RIDE_REPORT_WINDOW_DAYS,
                })}
              </p>
            </li>
            <li data-rise="">
              <CoachWheel className="rmhc-promise-wheel" spokes={14} />
              <h3 className="rmhc-heading">{t('home-promise-block-title', { defaultValue: 'A block works both ways' })}</h3>
              <p>
                {t('home-promise-block-body', {
                  defaultValue: 'Block someone and your requests never reach them, theirs never reach you, and any chat between you closes.',
                })}
              </p>
            </li>
          </ol>
          <div className="rmhc-center">
            <Cta to="/rmh-cars/safety" variant="line">
              {t('home-safety-cta', { defaultValue: 'How we keep trips safe' })}
            </Cta>
          </div>
        </div>
      </section>

      <section className="rmhc-sec">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('home-lineage-kicker', { defaultValue: 'Heritage' })}
            title={t('home-lineage-title', { defaultValue: 'A carriage behind every car' })}
            lede={t('home-lineage-lede', {
              defaultValue: 'Each body in the Mews is named for the carriage that did its job first.',
            })}
          />
          <ul className="rmhc-lineage">
            {models.map((m) => (
              <li key={m.slug} data-rise="">
                <CarsLink to={`/rmh-cars/models/${m.slug}`} className="rmhc-lineage-row">
                  <span className="rmhc-lineage-name">{m.info.name}</span>
                  <span className="rmhc-lineage-rule" aria-hidden="true" />
                  <span className="rmhc-lineage-ancestor">{m.copy.ancestor}</span>
                </CarsLink>
              </li>
            ))}
          </ul>
          <div className="rmhc-center">
            <Cta to="/rmh-cars/heritage" variant="line">
              {t('home-lineage-cta', { defaultValue: 'From coach-house to kerb' })}
            </Cta>
          </div>
        </div>
      </section>

      <LanternTunnel>
      <ClosingBand
        line={t('home-closing-line', { defaultValue: 'The coach is at the door.' })}
        body={t('home-closing-body', { defaultValue: 'Request a ride in any of the seven classes, or bring your own car and drive for the Mews.' })}
      >
        <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
        <Cta to="/rmh-cars/drive" variant="line">
          {t('cta-drive', { defaultValue: 'Drive with us' })}
        </Cta>
      </ClosingBand>
      </LanternTunnel>
    </div>
  );
}
