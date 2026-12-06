/**
 * Ownership and service: the coachbuilt bodies are a design study, so the car a
 * driver brings into the Mews is their own. This page is what that car needs
 * (the application's own fields and limits), which class it fits (seats per
 * class from `lib/rideshare/classes.ts`), what a driver's dashboard does, what a
 * trip pays, and the care calendar that keeps a working car on the road.
 */
import { useTranslation } from 'react-i18next';
import { PAYOUT_RATES } from '@/lib/rideshare/geo';
import { useMewsMotion } from './motion/useMewsMotion';
import { ClosingBand, Cta, PageHero, SectionHead } from './shared';
import { FrameOrnament } from './ornament';
import { useModels } from './models';
import { AgenticBuild } from '@/components/venture-fx';

export function OwnershipPage() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const ref = useMewsMotion<HTMLDivElement>();
  const keep = Math.round((1 - PAYOUT_RATES.serviceFeeRate - PAYOUT_RATES.insuranceRate) * 100);

  const care = [
    {
      when: t('care-daily', { defaultValue: 'Before each shift' }),
      what: t('care-daily-body', {
        defaultValue: 'Walk round the car: lights and indicators working, no new damage, tyres look evenly inflated, the cabin clean and the seat belts all latching.',
      }),
    },
    {
      when: t('care-weekly', { defaultValue: 'Every week' }),
      what: t('care-weekly-body', {
        defaultValue: 'Check tyre pressures cold against the placard in the driver’s door jamb, top up screen wash, and look at the oil and coolant levels on level ground.',
      }),
    },
    {
      when: t('care-monthly', { defaultValue: 'Every month' }),
      what: t('care-monthly-body', {
        defaultValue: 'Measure tread depth across each tyre; the legal minimum is 1.6 mm in the UK and EU and 2/32 of an inch in most US states, and a working car should be re-shod well before either.',
      }),
    },
    {
      when: t('care-service', { defaultValue: 'At the service interval' }),
      what: t('care-service-body', {
        defaultValue: 'Follow the maker’s schedule by distance or time, whichever comes first. A car driven for hire covers a private car’s year in months, so the distance limit usually arrives first.',
      }),
    },
  ];

  return (
    <div ref={ref} className="rmhc-page">
      <PageHero
        kicker={t('ownership-kicker', { defaultValue: 'Ownership and service' })}
        title={t('ownership-title', { defaultValue: 'Keeping a coach' })}
        line={t('ownership-line', {
          defaultValue: 'The coachbuilt bodies in the showroom are a design study. The car that carries a rider is the driver’s own, and this is what it takes to bring one into the Mews and keep it there.',
        })}
      >
        <Cta to="/rmh-cars/drive">{t('rideshare-apply', { defaultValue: 'Start your application' })}</Cta>
      </PageHero>

      <section className="rmhc-sec">
        <div className="rmhc-wrap rmhc-split">
          <SectionHead
            kicker={t('own-apply-kicker', { defaultValue: 'The application' })}
            title={t('own-apply-title', { defaultValue: 'What we ask about your car' })}
          />
          <ul className="rmhc-frame rmhc-articles" data-rise="">
            <FrameOrnament />
            <li>{t('own-apply-1', { defaultValue: 'Make, model and colour, as they appear on the car’s registration.' })}</li>
            <li>{t('own-apply-2', { defaultValue: 'The model year, 1980 or later.' })}</li>
            <li>{t('own-apply-3', { defaultValue: 'The licence plate, up to 16 characters.' })}</li>
            <li>{t('own-apply-4', { defaultValue: 'Passenger seats, from one to eight.' })}</li>
            <li>{t('own-apply-5', { defaultValue: 'Your driver’s licence number, seen only by the reviewer.' })}</li>
            <li>{t('own-apply-6', { defaultValue: 'The class you will drive. A reviewer checks the car fits it.' })}</li>
          </ul>
        </div>
      </section>

      <section className="rmhc-sec rmhc-sec-dark">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('own-class-kicker', { defaultValue: 'Which class' })}
            title={t('own-class-title', { defaultValue: 'Match your car to a class' })}
            lede={t('own-class-lede', { defaultValue: 'Riders choose a class and expect what it promises. Pick the one your car keeps.' })}
          />
          <div className="rmhc-table-scroll" data-rise="">
            <table className="rmhc-table rmhc-table-wide">
              <caption className="rmhc-caption">{t('own-class-caption', { defaultValue: 'Seats and the kind of car each class expects' })}</caption>
              <thead>
                <tr>
                  <th scope="col">{t('col-class', { defaultValue: 'Class' })}</th>
                  <th scope="col">{t('col-seats', { defaultValue: 'Seats' })}</th>
                  <th scope="col">{t('col-expects', { defaultValue: 'Expects' })}</th>
                </tr>
              </thead>
              <tbody>
                {models.map((m) => (
                  <tr key={m.slug}>
                    <th scope="row">{m.info.name}</th>
                    <td>{m.info.seats}</td>
                    <td>{classExpects(t, m.slug)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>

      <section className="rmhc-sec">
        <div className="rmhc-wrap rmhc-split">
          <SectionHead
            kicker={t('own-dash-kicker', { defaultValue: 'The driver’s seat' })}
            title={t('own-dash-title', { defaultValue: 'Once you are approved' })}
          />
          <ul className="rmhc-frame rmhc-articles" data-rise="">
            <FrameOrnament />
            <li>{t('own-dash-1', { defaultValue: 'Go online or offline with one switch. Offline, no new requests reach you.' })}</li>
            <li>{t('own-dash-2', { defaultValue: 'Open requests refresh every six seconds, each with its pickup, drop-off, distance, time and your estimated pay.' })}</li>
            <li>{t('own-dash-3', { defaultValue: 'Scheduled rides appear in the list from an hour before their pickup time.' })}</li>
            <li>
              {t('own-dash-4', {
                defaultValue: 'You keep about {{keep}}% of every fare after the service fee and the insurance share, and all of every tip. The earnings panel adds up this week and all time, fee by fee, with your recent trips and your rating.',
                keep,
              })}
            </li>
          </ul>
        </div>
      </section>

      <section className="rmhc-sec rmhc-sec-dark rmhc-roll">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('own-care-kicker', { defaultValue: 'Service' })}
            title={t('own-care-title', { defaultValue: 'The care calendar' })}
            lede={t('own-care-lede', {
              defaultValue: 'General practice for a car in daily hire work. Your maker’s handbook and your local rules come first.',
            })}
          />
          <AgenticBuild
            className="rmhc-build"
            agents={[
              { name: t('agent-mechanic', { defaultValue: 'Mechanic' }), color: '#b0172f', ink: '#fff3cf' },
              { name: t('agent-trimmer', { defaultValue: 'Trimmer' }), color: '#d4af5a', ink: '#14070a' },
              { name: t('agent-painter', { defaultValue: 'Painter' }), color: '#2f7f68', ink: '#fff3cf' },
              { name: t('agent-gilder', { defaultValue: 'Gilder' }), color: '#f2d98f', ink: '#14070a' },
            ]}
          >
          <ol className="rmhc-steps">
            {care.map((c, i) => (
              <li key={i} data-fx-build="">
                <span className="rmhc-step-num" aria-hidden="true">
                  {['I', 'II', 'III', 'IV'][i]}
                </span>
                <h3 className="rmhc-heading">{c.when}</h3>
                <p>{c.what}</p>
              </li>
            ))}
          </ol>
          </AgenticBuild>
        </div>
      </section>

      <ClosingBand line={t('own-closing', { defaultValue: 'Bring your car into the Mews.' })}>
        <Cta to="/rmh-cars/drive">{t('rideshare-apply', { defaultValue: 'Start your application' })}</Cta>
        <Cta to="/rmh-cars/fares" variant="line">
          {t('own-closing-fares', { defaultValue: 'See what a trip pays' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}

/** What each class expects of a driver's car. A literal switch, so every default is extracted. */
function classExpects(t: (key: string, o: { defaultValue: string }) => string, slug: string): string {
  switch (slug) {
    case 'x':
      return t('expects-x', { defaultValue: 'Any sound four-door or five-door car.' });
    case 'comfort':
      return t('expects-comfort', { defaultValue: 'A newer saloon with generous rear legroom.' });
    case 'black':
      return t('expects-black', { defaultValue: 'A premium saloon in a dark colour, kept immaculate.' });
    case 'green':
      return t('expects-green', { defaultValue: 'A hybrid or fully electric car.' });
    case 'xl':
      return t('expects-xl', { defaultValue: 'An SUV or van with six passenger seats.' });
    case 'bike':
      return t('expects-bike', { defaultValue: 'An e-bike or e-scooter for one rider.' });
    default:
      return t('expects-heli', { defaultValue: 'A light helicopter, with its operator’s certificates.' });
  }
}
