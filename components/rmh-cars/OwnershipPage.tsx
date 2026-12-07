/**
 * Ownership and service, as the service book for a car that works for the Mews. The coachbuilt bodies are a design
 * study, so the car a driver brings into the Mews is their own: this is what it needs (the application's own fields),
 * which class it fits (a sorter over the seven classes), what a driver's dashboard does and what a trip pays, and the
 * care calendar that keeps a working car on the road, one stamp per interval.
 *
 * One book, four pages, a tab for each (no pinned scroll). All four pages are in the server HTML; the tabs show one.
 */
import { useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { PAYOUT_RATES } from '@/lib/rideshare/geo';
import type { ModelSlug } from '@/lib/rmh-cars/site';
import { Tabs, type TabItem } from '@/components/ui/tabs';
import { Cta } from './shared';
import { useModels } from './models';

type Page = 'apply' | 'class' | 'dash' | 'care';
type Kind = 'petrol' | 'hybrid' | 'electric' | 'ebike' | 'heli';

const SEAT_OPTIONS = [1, 4, 6] as const;
const KINDS: readonly Kind[] = ['petrol', 'hybrid', 'electric', 'ebike', 'heli'];

/**
 * Whether a driver's vehicle fits a class, from what the class expects (the words in `classExpects`): the bicycle and
 * the helicopter want their own kind of vehicle; the rest want a car with the seats; Green wants a hybrid or an electric.
 * A reviewer still checks the car itself.
 */
export function fits(slug: ModelSlug, seatsOfClass: number, kind: Kind, seats: number): boolean {
  if (slug === 'bike') return kind === 'ebike';
  if (slug === 'heli') return kind === 'heli' && seats >= seatsOfClass;
  const car = kind === 'petrol' || kind === 'hybrid' || kind === 'electric';
  if (!car || seats < seatsOfClass) return false;
  if (slug === 'green') return kind === 'hybrid' || kind === 'electric';
  return true;
}

export function OwnershipPage() {
  const { t } = useTranslation('c-rmh-cars');
  const fmt = useLocaleFormat();
  const models = useModels();
  const [page, setPage] = useState<Page>('apply');
  const [seats, setSeats] = useState<number>(4);
  const [kind, setKind] = useState<Kind>('petrol');
  const base = useId().replace(/:/g, '');
  const keep = Math.round((1 - PAYOUT_RATES.serviceFeeRate - PAYOUT_RATES.insuranceRate) * 100);

  const pages: TabItem[] = [
    { id: 'apply', label: t('own-apply-kicker', { defaultValue: 'The application' }) },
    { id: 'class', label: t('own-class-kicker', { defaultValue: 'Which class' }) },
    { id: 'dash', label: t('own-tab-dash', { defaultValue: 'Once approved' }) },
    { id: 'care', label: t('own-tab-care', { defaultValue: 'The care calendar' }) },
  ];
  const seatTabs: TabItem[] = SEAT_OPTIONS.map((n) => ({ id: String(n), label: t('own-seat-count', { defaultValue_one: '{{n}} seat', defaultValue_other: '{{n}} seats', count: n, n: fmt.number(n) }) }));
  const kindTabs: TabItem[] = KINDS.map((k) => ({ id: k, label: kindLabel(t, k) }));

  const fields = [
    t('own-apply-1', { defaultValue: 'Make, model and colour, as they appear on the car’s registration.' }),
    t('own-apply-2', { defaultValue: 'The model year, 1980 or later.' }),
    t('own-apply-3', { defaultValue: 'The licence plate, up to 16 characters.' }),
    t('own-apply-4', { defaultValue: 'Passenger seats, from one to eight.' }),
    t('own-apply-5', { defaultValue: 'Your driver’s licence number, seen only by the reviewer.' }),
    t('own-apply-6', { defaultValue: 'The class you will drive. A reviewer checks the car fits it.' }),
  ];
  const dash = [
    t('own-dash-1', { defaultValue: 'Go online or offline with one switch. Offline, no new requests reach you.' }),
    t('own-dash-2', { defaultValue: 'Open requests refresh every six seconds, each with its pickup, drop-off, distance, time and your estimated pay.' }),
    t('own-dash-3', { defaultValue: 'Scheduled rides appear in the list from an hour before their pickup time.' }),
    t('own-dash-4', {
      defaultValue: 'You keep about {{keep}}% of every fare after the service fee and the insurance share, and all of every tip. The earnings panel adds up this week and all time, fee by fee, with your recent trips and your rating.',
      keep: fmt.number(keep),
    }),
  ];
  const care = [
    {
      stamp: t('ow-stamp-shift', { defaultValue: 'Shift' }),
      when: t('care-daily', { defaultValue: 'Before each shift' }),
      what: t('care-daily-body', {
        defaultValue: 'Walk round the car: lights and indicators working, no new damage, tyres look evenly inflated, the cabin clean and the seat belts all latching.',
      }),
    },
    {
      stamp: t('ow-stamp-week', { defaultValue: 'Week' }),
      when: t('care-weekly', { defaultValue: 'Every week' }),
      what: t('care-weekly-body', {
        defaultValue: 'Check tyre pressures cold against the placard in the driver’s door jamb, top up screen wash, and look at the oil and coolant levels on level ground.',
      }),
    },
    {
      stamp: t('ow-stamp-month', { defaultValue: 'Month' }),
      when: t('care-monthly', { defaultValue: 'Every month' }),
      what: t('care-monthly-body', {
        defaultValue: 'Measure tread depth across each tyre; the legal minimum is 1.6 mm in the UK and EU and 2/32 of an inch in most US states, and a working car should be re-shod well before either.',
      }),
    },
    {
      stamp: t('ow-stamp-service', { defaultValue: 'Service' }),
      when: t('care-service', { defaultValue: 'At the service interval' }),
      what: t('care-service-body', {
        defaultValue: 'Follow the maker’s schedule by distance or time, whichever comes first. A car driven for hire covers a private car’s year in months, so the distance limit usually arrives first.',
      }),
    },
  ];

  return (
    <div className="rmhc-pg ow-page" data-pg="ownership">
      <header className="ow-head">
        <p className="ow-kicker">{t('ownership-kicker', { defaultValue: 'Ownership and service' })}</p>
        <h1 className="ow-title">{t('ownership-title', { defaultValue: 'Keeping a coach' })}</h1>
        <p className="ow-line">
          {t('ownership-line', {
            defaultValue: 'The coachbuilt bodies in the showroom are a design study. The car that carries a rider is the driver’s own, and this is what it takes to bring one into the Mews and keep it there.',
          })}
        </p>
        <div className="ow-actions">
          <Cta to="/rmh-cars/drive">{t('rideshare-apply', { defaultValue: 'Start your application' })}</Cta>
        </div>
      </header>

      <div className="ow-book">
        <div className="ow-tabs rmhc-site-tokens">
          <Tabs
            tabs={pages}
            value={page}
            onChange={(id) => setPage(id as Page)}
            sheet={false}
            idBase={base}
            aria-label={t('own-tabs-label', { defaultValue: 'The pages of the service book' })}
          />
        </div>

        <div className="ow-leaf">
          <svg className="ow-ink-defs" width="0" height="0" aria-hidden="true" focusable="false">
            <filter id={`${base}-ink`} x="-10%" y="-10%" width="120%" height="120%">
              <feTurbulence type="fractalNoise" baseFrequency="0.05" numOctaves="2" seed="4" result="n" />
              <feDisplacementMap in="SourceGraphic" in2="n" scale="2.6" />
            </filter>
          </svg>

          <section
            role="tabpanel"
            id={`${base}-panel-apply`}
            aria-labelledby={`${base}-tab-apply`}
            hidden={page !== 'apply'}
            className="ow-pagebody"
          >
            <p className="ow-folio">{t('own-apply-kicker', { defaultValue: 'The application' })}</p>
            <h2 className="ow-h2">{t('own-apply-title', { defaultValue: 'What we ask about your car' })}</h2>
            <div className="ow-form">
              <header className="ow-form-head">
                <Crest />
                <div>
                  <p className="ow-form-kind">{t('own-form-kind', { defaultValue: 'Licence to work a coach' })}</p>
                  <p className="ow-form-no">{t('own-form-no', { defaultValue: 'Form MW-1 · Royal Mews, RMH Cars' })}</p>
                </div>
              </header>
              <ol className="ow-fields">
                {fields.map((f, i) => (
                  <li key={i}>
                    <span className="ow-fieldno" aria-hidden="true">
                      {fmt.number(i + 1)}
                    </span>
                    <span className="ow-fieldq">{f}</span>
                    <span className="ow-blank" aria-hidden="true" />
                  </li>
                ))}
              </ol>
              <footer className="ow-form-foot">
                <div className="ow-sig">
                  <span className="ow-sig-line" aria-hidden="true" />
                  <span>{t('own-form-sign', { defaultValue: 'Signature of the driver' })}</span>
                </div>
                <div className="ow-sig">
                  <span className="ow-sig-line" aria-hidden="true" />
                  <span>{t('own-form-reviewer', { defaultValue: 'Reviewer’s initials' })}</span>
                  <span className="ow-approved" aria-hidden="true" style={{ ['--ow-ink' as string]: `url(#${base}-ink)` }}>
                    {t('own-stamp-approved', { defaultValue: 'Approved' })}
                  </span>
                </div>
              </footer>
            </div>
          </section>

          <section
            role="tabpanel"
            id={`${base}-panel-class`}
            aria-labelledby={`${base}-tab-class`}
            hidden={page !== 'class'}
            className="ow-pagebody"
          >
            <p className="ow-folio">{t('own-class-kicker', { defaultValue: 'Which class' })}</p>
            <h2 className="ow-h2">{t('own-class-title', { defaultValue: 'Match your car to a class' })}</h2>
            <p className="ow-lede">{t('own-class-lede', { defaultValue: 'Riders choose a class and expect what it promises. Pick the one your car keeps.' })}</p>
            <div className="ow-sorter ow-paper">
              <div className="ow-sorter-row">
                <p className="ow-sorter-label" id={`${base}-seats-l`}>
                  {t('own-sorter-seats', { defaultValue: 'Passenger seats in your vehicle' })}
                </p>
                <Tabs
                  tabs={seatTabs}
                  value={String(seats)}
                  onChange={(id) => setSeats(Number(id))}
                  sheet={false}
                  aria-label={t('own-sorter-seats', { defaultValue: 'Passenger seats in your vehicle' })}
                />
              </div>
              <div className="ow-sorter-row">
                <p className="ow-sorter-label">{t('own-sorter-kind', { defaultValue: 'What it is' })}</p>
                <Tabs
                  tabs={kindTabs}
                  value={kind}
                  onChange={(id) => setKind(id as Kind)}
                  sheet={false}
                  aria-label={t('own-sorter-kind', { defaultValue: 'What it is' })}
                />
              </div>
            </div>
            <div className="ow-table-scroll">
              <table className="ow-table">
                <caption>{t('own-class-caption', { defaultValue: 'Seats and the kind of car each class expects' })}</caption>
                <thead>
                  <tr>
                    <th scope="col">{t('col-class', { defaultValue: 'Class' })}</th>
                    <th scope="col">{t('col-seats', { defaultValue: 'Seats' })}</th>
                    <th scope="col">{t('col-expects', { defaultValue: 'Expects' })}</th>
                    <th scope="col">{t('own-col-fare', { defaultValue: 'Fare' })}</th>
                    <th scope="col">{t('own-col-pickup', { defaultValue: 'Pickup' })}</th>
                    <th scope="col">{t('own-col-fit', { defaultValue: 'Your car' })}</th>
                  </tr>
                </thead>
                <tbody>
                  {models.map((m) => {
                    const ok = fits(m.slug, m.info.seats, kind, seats);
                    return (
                      <tr key={m.slug} data-fit={ok ? 'yes' : 'no'}>
                        <th scope="row">{m.info.name}</th>
                        <td>{fmt.number(m.info.seats)}</td>
                        <td>{classExpects(t, m.slug)}</td>
                        <td dir="ltr">{t('fact-multiplier', { defaultValue: '×{{n}}', n: fmt.number(m.info.fareMultiplier) })}</td>
                        <td>{t('fact-eta', { defaultValue: '{{min}}–{{max}} min', min: fmt.number(m.info.etaMinutes[0]), max: fmt.number(m.info.etaMinutes[1]) })}</td>
                        <td className="ow-fit">
                          <span aria-hidden="true" className="ow-fit-mark">
                            {ok ? '✓' : '✗'}
                          </span>
                          {ok ? t('own-fits', { defaultValue: 'Fits' }) : t('own-fits-not', { defaultValue: 'Does not fit' })}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
            <p className="ow-note">{t('own-sorter-note', { defaultValue: 'A reviewer checks the car itself: its age, its condition and, for Black, its colour.' })}</p>
          </section>

          <section
            role="tabpanel"
            id={`${base}-panel-dash`}
            aria-labelledby={`${base}-tab-dash`}
            hidden={page !== 'dash'}
            className="ow-pagebody"
          >
            <p className="ow-folio">{t('own-dash-kicker', { defaultValue: 'The driver’s seat' })}</p>
            <h2 className="ow-h2">{t('own-dash-title', { defaultValue: 'Once you are approved' })}</h2>
            <ol className="ow-fields ow-fields-plain">
              {dash.map((f, i) => (
                <li key={i}>
                  <span className="ow-fieldno" aria-hidden="true">
                    {fmt.number(i + 1)}
                  </span>
                  <span className="ow-fieldq">{f}</span>
                </li>
              ))}
            </ol>
          </section>

          <section
            role="tabpanel"
            id={`${base}-panel-care`}
            aria-labelledby={`${base}-tab-care`}
            hidden={page !== 'care'}
            className="ow-pagebody"
          >
            <p className="ow-folio">{t('own-care-kicker', { defaultValue: 'Service' })}</p>
            <h2 className="ow-h2">{t('own-care-title', { defaultValue: 'The care calendar' })}</h2>
            <p className="ow-lede">
              {t('own-care-lede', {
                defaultValue: 'General practice for a car in daily hire work. Your maker’s handbook and your local rules come first.',
              })}
            </p>
            <ol className="ow-calendar" style={{ ['--ow-ink' as string]: `url(#${base}-ink)` }}>
              {care.map((c, i) => (
                <li key={i} className="ow-box" style={{ ['--i' as string]: i }}>
                  <span className="ow-stamp" aria-hidden="true">
                    <span className="ow-stamp-no">{['I', 'II', 'III', 'IV'][i]}</span>
                    <span className="ow-stamp-word">{c.stamp}</span>
                  </span>
                  <h3 className="ow-h3">{c.when}</h3>
                  <p>{c.what}</p>
                </li>
              ))}
            </ol>
          </section>
        </div>
      </div>

      <footer className="ow-close">
        <p className="ow-close-line">{t('own-closing', { defaultValue: 'Bring your car into the Mews.' })}</p>
        <div className="ow-actions">
          <Cta to="/rmh-cars/drive">{t('rideshare-apply', { defaultValue: 'Start your application' })}</Cta>
          <Cta to="/rmh-cars/fares" variant="line">
            {t('own-closing-fares', { defaultValue: 'See what a trip pays' })}
          </Cta>
        </div>
      </footer>
    </div>
  );
}

/** A roundel for the licence: a wheel inside a ring of studs. No arms, no supporters, nothing borrowed. */
function Crest() {
  return (
    <svg className="ow-crest" viewBox="-50 -50 100 100" aria-hidden="true" focusable="false">
      <circle r="46" fill="none" stroke="currentColor" strokeWidth="3" />
      <circle r="40" fill="none" stroke="currentColor" strokeWidth="1" strokeDasharray="2 3.4" />
      <circle r="24" fill="none" stroke="currentColor" strokeWidth="3" />
      <circle r="5" fill="currentColor" />
      {Array.from({ length: 12 }, (_, i) => {
        const a = (i / 12) * Math.PI * 2;
        return <line key={i} x1={Math.round(Math.cos(a) * 6 * 100) / 100} y1={Math.round(Math.sin(a) * 6 * 100) / 100} x2={Math.round(Math.cos(a) * 24 * 100) / 100} y2={Math.round(Math.sin(a) * 24 * 100) / 100} stroke="currentColor" strokeWidth="1.2" />;
      })}
    </svg>
  );
}

function kindLabel(t: (key: string, o: { defaultValue: string }) => string, k: Kind): string {
  switch (k) {
    case 'petrol':
      return t('own-kind-petrol', { defaultValue: 'Petrol car' });
    case 'hybrid':
      return t('own-kind-hybrid', { defaultValue: 'Hybrid car' });
    case 'electric':
      return t('own-kind-electric', { defaultValue: 'Electric car' });
    case 'ebike':
      return t('own-kind-ebike', { defaultValue: 'E-bike or e-scooter' });
    case 'heli':
      return t('own-kind-heli', { defaultValue: 'Light helicopter' });
  }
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
