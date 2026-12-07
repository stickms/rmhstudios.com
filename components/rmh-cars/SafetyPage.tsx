/**
 * Safety on the road: what happens before, during and after a trip, written
 * from what the rideshare's code does (`lib/rideshare/safety.server.ts`,
 * `report-window.ts`, `useDriverLocationShare.ts`, the driver review in
 * `/admin/rideshare`), with its numbers read from the same constants.
 */
import { useTranslation } from 'react-i18next';
import { RIDE_REPORT_WINDOW_DAYS } from '@/lib/rideshare/report-window';
import { useMewsMotion } from './motion/useMewsMotion';
import { ClosingBand, Cta, PageHero, SectionHead } from './shared';
import { FrameOrnament } from './ornament';

export function SafetyPage() {
  const { t } = useTranslation('c-rmh-cars');
  const ref = useMewsMotion<HTMLDivElement>();
  const stages = [
    {
      id: 'before',
      kicker: t('safety-before-kicker', { defaultValue: 'Before the trip' }),
      title: t('safety-before-title', { defaultValue: 'Every driver is reviewed' }),
      items: [
        t('safety-before-1', {
          defaultValue: 'A driver applies with their car’s make, model, year, colour, plate and seats, the class it fits, and their driver’s licence number.',
        }),
        t('safety-before-2', {
          defaultValue: 'An RMH reviewer approves or rejects each application by hand. A rejected driver is told why and can correct the details and apply again.',
        }),
        t('safety-before-3', {
          defaultValue: 'The licence number is shown to reviewers and to no one else. Riders see the driver’s name, car, colour and plate.',
        }),
      ],
    },
    {
      id: 'during',
      kicker: t('safety-during-kicker', { defaultValue: 'During the trip' }),
      title: t('safety-during-title', { defaultValue: 'You can see who is coming' }),
      items: [
        t('safety-during-1', {
          defaultValue: 'Once a driver accepts, the rider sees the car, the plate and the driver’s position on the map. The driver’s phone shares its position about every eight seconds, and only while a trip is live.',
        }),
        t('safety-during-2', {
          defaultValue: 'Rider and driver can message each other while the trip is accepted or under way. Before that and after it, the chat is off.',
        }),
        t('safety-during-3', {
          defaultValue: 'Either party can cancel, and the trip panel keeps a report button on every trip that had a driver.',
        }),
      ],
    },
    {
      id: 'after',
      kicker: t('safety-after-kicker', { defaultValue: 'After the trip' }),
      title: t('safety-after-title', { defaultValue: 'Reports, ratings and blocks' }),
      items: [
        t('safety-after-1', {
          defaultValue: 'Any trip that a driver accepted can be reported by its rider or its driver for {{days}} days after it ended or was cancelled.',
          days: RIDE_REPORT_WINDOW_DAYS,
        }),
        t('safety-after-2', {
          defaultValue: 'A moderator reading a report sees the trip’s times, the names of its pickup and drop-off, the two people involved and the trip’s chat. Never coordinates, never a saved place.',
        }),
        t('safety-after-3', {
          defaultValue: 'Rider and driver rate each other from one to five stars. A block works in both directions: a blocked rider’s requests never appear in that driver’s list, and any chat between them closes.',
        }),
      ],
    },
  ];

  return (
    <div ref={ref} className="rmhc-page">
      <PageHero
        kicker={t('safety-kicker', { defaultValue: 'Safety' })}
        title={t('safety-title', { defaultValue: 'Safe conduct' })}
        line={t('safety-line', {
          defaultValue: 'A coach used to travel under a letter of safe conduct. Ours is a set of rules built into the rideshare itself, before, during and after every trip.',
        })}
      />

      {stages.map((stage, i) => (
        <section key={stage.id} className={`rmhc-sec ${i % 2 ? 'rmhc-sec-dark' : ''}`.trim()}>
          <div className="rmhc-wrap rmhc-split">
            <SectionHead kicker={stage.kicker} title={stage.title} />
            <ol className="rmhc-frame rmhc-articles" data-rise="">
              <FrameOrnament />
              {stage.items.map((item, k) => (
                <li key={k}>{item}</li>
              ))}
            </ol>
          </div>
        </section>
      ))}

      <section className="rmhc-sec">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('safety-places-kicker', { defaultValue: 'Your places' })}
            title={t('safety-places-title', { defaultValue: 'Saved places stay yours' })}
            lede={t('safety-places-lede', {
              defaultValue: 'Home, work and the rest of your saved places are visible only to you. A trip records the names of its pickup and drop-off, and that is what a driver and, if it is reported, a moderator will read.',
            })}
          />
        </div>
      </section>

      <ClosingBand line={t('safety-closing', { defaultValue: 'Ride under safe conduct.' })}>
        <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
        <Cta to="/rmh-cars/drive" variant="line">
          {t('cta-drive', { defaultValue: 'Drive with us' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
