/**
 * /rmh-datacenter/tour — the hall tour, walked as a cathedral is: west door to sacristy.
 *
 * Eight bays, from the narthex (the lobby and the perimeter) to the sacristy (the NOC), each with the floor plan lit
 * at its own station. The kit's Flythrough hangs them one behind another down the nave on request and flies the
 * camera through them on native scroll; without script or under reduced motion they are an ordinary page. The names
 * are the cathedral's; the rooms and every figure in them are the real ones an engineer would show you on the tour.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { ClosingBand, Cta, Divider, PageHero } from './shared';
import { Draw } from './motion/Draw';
import { Flythrough, FlythroughSection } from '@/components/venture-fx';

/** Each station's point on the plan (a 400 × 640 cruciform drawing, west door at the bottom). */
const STATION_POINTS: [number, number][] = [
  [200, 600],
  [200, 530],
  [200, 420],
  [200, 300],
  [92, 250],
  [308, 250],
  [200, 150],
  [200, 68],
];

function Plan({ step, label }: { step: number; label: string }) {
  return (
    <figure className="dc-plan" data-step={step}>
      <Draw duration={2.2}>
        <svg viewBox="0 0 400 640" role="img" aria-label={label}>
          <path
            data-draw
            pathLength={1}
            className="dc-plan-wall"
            d="M150 630V330H40V180H150V120C150 60 172 24 200 16c28 8 50 44 50 104v60h110v150H250v300z"
          />
          <path
            data-draw
            pathLength={1}
            className="dc-plan-wall dc-thin"
            d="M162 618V342H52V192H162V122C162 72 180 40 200 32c20 8 38 40 38 90v70h110v138H238v288z"
          />
          {Array.from({ length: 7 }, (_, i) => (
            <g key={i} className="dc-plan-piers">
              <circle data-gild cx="172" cy={570 - i * 42} r="4" />
              <circle data-gild cx="228" cy={570 - i * 42} r="4" />
            </g>
          ))}
          <path data-draw pathLength={1} className="dc-plan-aisle" d="M200 610V40" />
          {STATION_POINTS.map(([x, y], i) => (
            <g
              key={i}
              className={`dc-plan-station${step === -1 || step === i ? ' is-lit' : ''}`}
              style={{ '--i': i } as CSSProperties}
            >
              <circle cx={x} cy={y} r="15" />
              <text x={x} y={y + 4.5} textAnchor="middle">
                {i + 1}
              </text>
            </g>
          ))}
        </svg>
      </Draw>
    </figure>
  );
}

export default function TourPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const stations = [
    {
      id: 'narthex',
      name: t('tour-1-name', { defaultValue: 'Narthex — the lobby' }),
      room: t('tour-1-room', { defaultValue: 'Perimeter and lobby · L1, L2' }),
      body: t('tour-1-body', {
        defaultValue:
          'You arrive through a vehicle trap and an anti-ram fence to a staffed desk. Your name is on a ticket raised at least 24 hours ago, and the photo ID you bring has to match it. Nobody is on the floor without one.',
      }),
    },
    {
      id: 'rood-screen',
      name: t('tour-2-name', { defaultValue: 'Rood screen — the mantrap' }),
      room: t('tour-2-room', { defaultValue: 'Interlock · L3' }),
      body: t('tour-2-body', {
        defaultValue:
          'A single-occupancy interlock that weighs you and reads your badge. The door behind closes before the one in front opens, so tailgating is not against the rules; it is impossible.',
      }),
    },
    {
      id: 'nave',
      name: t('tour-3-name', { defaultValue: 'Nave — the data hall' }),
      room: t('tour-3-room', { defaultValue: 'Cold aisle, hot aisle · L4' }),
      body: t('tour-3-body', {
        defaultValue:
          'Ninety-six metres of cabinets at Ashburn, in rows like organ pipes, cold aisle in front and a contained hot aisle behind. Biometric at the hall door; cameras on every aisle, kept 90 days.',
      }),
    },
    {
      id: 'crossing',
      name: t('tour-4-name', { defaultValue: 'Crossing — your cage' }),
      room: t('tour-4-room', { defaultValue: 'Cage and cabinet · L5' }),
      body: t('tour-4-body', {
        defaultValue:
          'Biometric again at the cage, an electronic lock on every cabinet and a log of each opening you can export. The A and B busway taps are labelled at the top of the rack, metered per outlet.',
      }),
    },
    {
      id: 'north-transept',
      name: t('tour-5-name', { defaultValue: 'North transept — the meet-me room' }),
      room: t('tour-5-room', { defaultValue: 'Carriers and cross-connects' }),
      body: t('tour-5-body', {
        defaultValue:
          'Fourteen carriers at Ashburn, eighteen at Frankfurt, entering through two diverse conduits. A cross-connect from your cage to any of them is a one-time fee and a patch documented with both ends named.',
      }),
    },
    {
      id: 'south-transept',
      name: t('tour-6-name', { defaultValue: 'South transept — the electrical rooms' }),
      room: t('tour-6-room', { defaultValue: 'Switchgear and UPS' }),
      body: t('tour-6-body', {
        defaultValue:
          'Two of everything, in two rooms with a fire wall between them: switchgear, then two lithium-ion UPS trains, each holding the hall for eight minutes. Either room can be shut for work while the hall runs on the other.',
      }),
    },
    {
      id: 'choir',
      name: t('tour-7-name', { defaultValue: 'Choir — generators and the roof' }),
      room: t('tour-7-room', { defaultValue: 'Plant yard and roof deck' }),
      body: t('tour-7-body', {
        defaultValue:
          'The generator yard, with 72 hours of fuel and two contracted resupply routes, then up to the roof deck where the dry coolers and chillers reject the heat — or, at Frankfurt, the exchangers that sell it.',
      }),
    },
    {
      id: 'sacristy',
      name: t('tour-8-name', { defaultValue: 'Sacristy — the NOC' }),
      room: t('tour-8-room', { defaultValue: 'Network operations centre' }),
      body: t('tour-8-body', {
        defaultValue:
          'Where it ends: the room that watches all six campuses. Every outlet’s draw at one-minute resolution, every inlet temperature, every border router. A P1 raised here is acknowledged in fifteen minutes by a named person.',
      }),
    },
  ];

  return (
    <>
      <PageHero
        kicker={t('nav-tour', { defaultValue: 'Hall tour' })}
        title={t('tour-title', { defaultValue: 'From the west door to the sacristy, in eight rooms.' })}
        line={t('tour-lede', {
          defaultValue:
            'The tour every campus runs on weekday mornings, escorted by the engineer who runs that floor. Scroll to walk it; the plan beside you keeps your place. The figures are Ashburn’s unless a room says otherwise.',
        })}
      />

      {/* Eight bays, each with the plan lit at its own station. The toggle hangs them one behind another down the
          nave and the scroll flies the camera through them; without it (and without motion) they are the page. */}
      <Flythrough
        className="dc-tour-fly"
        toggleClassName="dc-fly-toggle"
        enterLabel={t('tour-fly-on', { defaultValue: 'Fly down the nave' })}
        exitLabel={t('tour-fly-off', { defaultValue: 'Back to the page' })}
        navLabel={t('tour-fly-nav', { defaultValue: 'Stations' })}
      >
        {stations.map((s, i) => (
          <FlythroughSection key={s.id} id={s.id} label={s.name} className="dc-bay">
            <div className="dc-bay-inner">
              <div className="dc-step">
                <p className="dc-kicker">
                  <span className="dc-mono dc-step-n">{String(i + 1).padStart(2, '0')}</span> {s.room}
                </p>
                <h2 className="dc-h2">{s.name}</h2>
                <p className="dc-body">{s.body}</p>
              </div>
              <Plan
                step={i}
                label={t('tour-plan-at', {
                  defaultValue: 'The floor plan with station {{n}} of eight lit: {{name}}.',
                  n: i + 1,
                  name: s.name,
                })}
              />
            </div>
          </FlythroughSection>
        ))}
      </Flythrough>

      <Divider />

      <ClosingBand
        kicker={t('fac-cta-kicker', { defaultValue: 'Site tour' })}
        heading={t('fac-cta-heading', { defaultValue: 'Walk the hall before you sign for it' })}
        body={t('con-response-tour', {
          defaultValue:
            'Site tours run on weekday mornings and are escorted by the engineer who runs that floor. Bring photo ID that matches the name on the request.',
        })}
      >
        <Cta to="/rmh-datacenter/contact" intent="Site tour">
          {t('book-a-tour', { defaultValue: 'Book a tour' })}
        </Cta>
        <Cta to="/rmh-datacenter/facilities" variant="line">
          {t('all-six-campuses', { defaultValue: 'All six campuses' })}
        </Cta>
      </ClosingBand>
    </>
  );
}
