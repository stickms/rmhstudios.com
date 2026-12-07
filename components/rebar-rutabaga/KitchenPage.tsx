/* eslint-disable jsx-a11y/no-redundant-roles -- the stacked-ticket layout sets display:block on table parts, which drops the native table semantics in Safari; the explicit roles restore them */
/**
 * The kitchen: a steel ticket rail on the pass with the seating clipped across it, one docket per course (when it
 * leaves the pass, how big it is, what is in the glass), then the prep sheet, the stations and the suppliers on their
 * own rails, with a printed map slip of where the food comes from. Anonymous Pro on paper, on brushed stainless.
 *
 * The dockets are in the server HTML, whole. Scripts only arm a stepped print as each rail scrolls into view.
 */
import { useEffect, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { PRODUCERS, fanAngles, producerPoint } from '@/lib/rebar-rutabaga/producers';
import type { Producer } from '@/lib/rebar-rutabaga/producers';
import { MAP_KM, MAP_UNITS, NEIGHBOUR_PATHS, SWEDEN_PATH } from '@/lib/rebar-rutabaga/sweden-outline';
import { courseText, techniqueText } from './copy';
import { RrLink } from './shared';
import { usePageGround } from './usePageGround';
import { prefersReducedMotion } from './motion/prefers';

/** Minutes after the guest sits down that each course leaves the pass, in running order. */
export const LEAVES_PASS_MIN = [12, 24, 41, 62, 80, 98, 118, 140, 158] as const;
/** A seating's length at the table, in minutes: 2 h 50 min. */
export const SEATING_MIN = 170;

const TECHNIQUES = ['direct', 'reverse', 'frozen-reverse', 'fluid-gel', 'espuma', 'aerogel'] as const;

const clock = (min: number) => `${Math.floor(min / 60)}:${String(min % 60).padStart(2, '0')}`;

/** A docket, clipped to the rail by a steel clip. `i` staggers the print. */
function Slot({ i, className, children }: { i: number; className?: string; children: ReactNode }) {
  return (
    <div className={`rp-slot ${className ?? ''}`} style={{ '--i': i } as CSSProperties}>
      <span className="rp-clip" aria-hidden="true" />
      {children}
    </div>
  );
}

function Service() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [active, setActive] = useState<number | null>(null);
  const shown = active === null ? SEATING_MIN : LEAVES_PASS_MIN[active]!;
  const on = (i: number | null) => ({
    onMouseEnter: () => setActive(i),
    onMouseLeave: () => setActive(null),
    onFocus: () => setActive(i),
    onBlur: () => setActive(null),
  });
  return (
    <section className="rp-service" aria-labelledby="rp-service">
      <div className="rp-service-head">
        <div>
          <p className="rp-kicker">{t('kitchen.serviceKicker', { defaultValue: 'One seating' })}</p>
          <h2 id="rp-service" className="rp-h2">
            {t('kitchen.serviceTitle', { defaultValue: 'Nine courses in two hours and fifty minutes.' })}
          </h2>
          <p className="rp-lede">
            {t('kitchen.serviceLede', {
              defaultValue:
                'Each sphere holds for about four minutes, so the kitchen does not plate a course until the table before it is cleared. This is when each one leaves the pass, counted from the moment you sit down.',
            })}
          </p>
        </div>
        <p className="rp-led" aria-hidden="true">
          <span className="rp-led-digits">
            <bdi>{clock(shown)}</bdi>
          </span>
          <span className="rp-led-label">
            {active === null
              ? t('kitchen.ledSeating', { defaultValue: 'At the table' })
              : t('kitchen.ledPass', { defaultValue: 'Leaves the pass' })}
          </span>
        </p>
      </div>

      <div className="rp-ruler" aria-hidden="true">
        <span className="rp-ruler-end" style={{ insetInlineStart: 0 }}>
          0:00
        </span>
        <span className="rp-ruler-end" style={{ insetInlineEnd: 0 }}>
          {clock(SEATING_MIN)}
        </span>
        {COURSES.map((c, i) => (
          <span
            key={c.id}
            className="rp-tick"
            data-on={active === i ? 'true' : 'false'}
            style={{ insetInlineStart: `${(LEAVES_PASS_MIN[i]! / SEATING_MIN) * 100}%` }}
          >
            <i>{c.no}</i>
          </span>
        ))}
      </div>
      {[0, 3, 6].map((from) => (
        <div className="rp-rail" data-rail="" key={from}>
          <div
            className="rp-rail-scroll"
            role="group"
            aria-label={t('kitchen.railLabel2', {
              defaultValue: 'Courses {{from}} to {{to}}',
              from: from + 1,
              to: from + 3,
            })}
          >
            <div className="rp-rail-track">
              <span className="rp-bar" aria-hidden="true" />
              <ol className="rp-dockets">
                {COURSES.slice(from, from + 3).map((c, k) => {
                  const i = from + k;
                  const text = courseText(c.id, t);
                  return (
                    <li key={c.id}>
                      <Slot i={k}>
                        <article
                          className="rp-dkt rp-dkt-course"
                          data-on={active === i ? 'true' : 'false'}
                          style={{ '--tilt': `${(((i * 7) % 5) - 2) * 0.3}deg` } as CSSProperties}
                        >
                          <header className="rp-dkt-head">
                            <span className="rp-dkt-no">
                              {t('kitchen.dktNo', { defaultValue: 'No. {{no}}', no: c.no })}
                            </span>
                            <span className="rp-dkt-time">
                              <span className="rp-dkt-small">
                                {t('kitchen.dktLeaves', { defaultValue: 'Leaves the pass' })}
                              </span>
                              <b>
                                <bdi>{clock(LEAVES_PASS_MIN[i]!)}</bdi>
                              </b>
                            </span>
                          </header>
                          <h3 className="rp-dkt-name">
                            <RrLink to={`/rebar-rutabaga/menu/${c.id}`} {...on(i)}>
                              {text.name}
                            </RrLink>
                          </h3>
                          <p className="rp-dkt-spec">{techniqueText(c.technique, t).name}</p>
                          <dl className="rp-dkt-rows">
                            <div>
                              <dt>{t('kitchen.dktSize', { defaultValue: 'Size' })}</dt>
                              <dd>
                                <bdi>{c.diameterMm} mm</bdi>
                              </dd>
                            </div>
                            <div>
                              <dt>{t('kitchen.dktTemp', { defaultValue: 'Served at' })}</dt>
                              <dd>
                                <bdi>{c.tempC} °C</bdi>
                              </dd>
                            </div>
                            <div>
                              <dt>{t('kitchen.dktBath', { defaultValue: 'In the bath' })}</dt>
                              <dd>
                                {c.bathSec > 0 ? (
                                  <bdi>{c.bathSec} s</bdi>
                                ) : (
                                  t('kitchen.dktNoBath', { defaultValue: 'none' })
                                )}
                              </dd>
                            </div>
                          </dl>
                          <p className="rp-dkt-pair">{text.pairing}</p>
                        </article>
                      </Slot>
                    </li>
                  );
                })}
              </ol>
            </div>
          </div>
        </div>
      ))}
    </section>
  );
}

function PrepSheet() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <Slot i={0} className="rp-slot-prep">
      <article className="rp-dkt rp-dkt-prep" aria-labelledby="rp-tech">
        <header className="rp-dkt-head">
          <span className="rp-dkt-no">{t('kitchen.techKicker', { defaultValue: 'Hydrocolloids' })}</span>
          <span className="rp-dkt-small">{t('kitchen.prepStamp', { defaultValue: 'Prep sheet' })}</span>
        </header>
        <h2 id="rp-tech" className="rp-dkt-title">
          {t('kitchen.techTitle', { defaultValue: 'Six ways to give a liquid a skin.' })}
        </h2>
        <ol className="rp-prep">
          {TECHNIQUES.map((id, n) => {
            const tx = techniqueText(id, t);
            const used = COURSES.filter((c) => c.technique === id);
            return (
              <li key={id}>
                <h3>
                  <span aria-hidden="true">{String(n + 1).padStart(2, '0')}</span> {tx.name}
                </h3>
                <p>{tx.body}</p>
                <p className="rp-prep-used">
                  {t('kitchen.techUsed', { defaultValue: 'On tonight’s menu:' })}{' '}
                  {used.map((c, k) => (
                    <span key={c.id}>
                      {k > 0 ? ', ' : ''}
                      <RrLink to={`/rebar-rutabaga/menu/${c.id}`}>{courseText(c.id, t).name}</RrLink>
                    </span>
                  ))}
                </p>
              </li>
            );
          })}
        </ol>
      </article>
    </Slot>
  );
}

function Stations() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const rows = [
    [
      t('kitchen.roleHead', { defaultValue: 'Head chef' }),
      '1',
      t('kitchen.roleHeadDuty', { defaultValue: 'Calls every course from the pass; tastes every bath at 16:00.' }),
    ],
    [
      t('kitchen.roleSous', { defaultValue: 'Sous chefs' }),
      '2',
      t('kitchen.roleSousDuty', { defaultValue: 'One on the hot line, one on the cold; they swap on Fridays.' }),
    ],
    [
      t('kitchen.roleBath', { defaultValue: 'Bath cooks' }),
      '2',
      t('kitchen.roleBathDuty', {
        defaultValue: 'Drop, time, rinse and plate every sphere; nobody else touches the bath.',
      }),
    ],
    [
      t('kitchen.roleGarde', { defaultValue: 'Garde-manger' }),
      '1',
      t('kitchen.roleGardeDuty', { defaultValue: 'Oysters, cures, the 400-day salt, and the koji room.' }),
    ],
    [
      t('kitchen.rolePastry', { defaultValue: 'Pastry' }),
      '1',
      t('kitchen.rolePastryDuty', { defaultValue: 'The cloudberry, the gravel, and Tuesday’s butter.' }),
    ],
    [
      t('kitchen.rolePass', { defaultValue: 'Pass and plates' }),
      '2',
      t('kitchen.rolePassDuty', {
        defaultValue: 'Warm the steel, wipe the rims, carry. Two hundred plates a seating.',
      }),
    ],
  ] as const;
  return (
    <Slot i={1} className="rp-slot-stations">
      <article className="rp-dkt rp-dkt-stations" aria-labelledby="rp-brigade">
        <header className="rp-dkt-head">
          <span className="rp-dkt-no">{t('kitchen.brigadeKicker', { defaultValue: 'The brigade' })}</span>
          <span className="rp-dkt-small">{t('kitchen.stationsStamp', { defaultValue: 'Stations' })}</span>
        </header>
        <h2 id="rp-brigade" className="rp-dkt-title">
          {t('kitchen.brigadeTitle', { defaultValue: 'Nine cooks for twenty-two guests.' })}
        </h2>
        <p className="rp-dkt-lede">
          {t('kitchen.brigadeLede', {
            defaultValue:
              'Most of the work happens before the doors open. The bath is made at 15:00, tasted at 16:00 and discarded after the second seating.',
          })}
        </p>
        <table className="rp-dtable rp-dtable-stn" role="table">
          <caption>{t('kitchen.brigadeCaption', { defaultValue: 'Who cooks, and what they own' })}</caption>
          <thead>
            <tr>
              <th scope="col">{t('kitchen.colRole', { defaultValue: 'Station' })}</th>
              <th scope="col" className="rp-r">
                {t('kitchen.colCount', { defaultValue: 'Cooks' })}
              </th>
              <th scope="col">{t('kitchen.colDuty', { defaultValue: 'What they own' })}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(([role, n, duty]) => (
              <tr key={role} role="row">
                <th scope="row">{role}</th>
                <td className="rp-r" data-label={t('kitchen.colCount', { defaultValue: 'Cooks' })}>
                  {n}
                </td>
                <td data-label={t('kitchen.colDuty', { defaultValue: 'What they own' })}>{duty}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </article>
    </Slot>
  );
}

function producerText(id: Producer['id'], t: TFunction): { what: string; from: string } {
  switch (id) {
    case 'birch':
      return {
        what: t('kitchen.pBirch', { defaultValue: 'Birch sap' }),
        from: t('kitchen.pBirchFrom', { defaultValue: 'A stand of 140 trees, north of Alingsås' }),
      };
    case 'oyster':
      return {
        what: t('kitchen.pOyster', { defaultValue: 'Flat oysters' }),
        from: t('kitchen.pOysterFrom', { defaultValue: 'Hand-lifted, Bohuslän coast' }),
      };
    case 'swede':
      return {
        what: t('kitchen.pSwede', { defaultValue: 'Rutabaga' }),
        from: t('kitchen.pSwedeFrom', { defaultValue: 'One field outside Varberg' }),
      };
    case 'cod':
      return {
        what: t('kitchen.pCod', { defaultValue: 'Cod' }),
        from: t('kitchen.pCodFrom', { defaultValue: 'Line-caught Skagerrak, via the Göteborg auction' }),
      };
    case 'marrow':
      return {
        what: t('kitchen.pMarrow', { defaultValue: 'Marrow bones' }),
        from: t('kitchen.pMarrowFrom', { defaultValue: 'A butcher in Halland' }),
      };
    case 'lingon':
      return {
        what: t('kitchen.pLingon', { defaultValue: 'Lingonberries' }),
        from: t('kitchen.pLingonFrom', { defaultValue: 'Picked in Dalsland, September' }),
      };
    case 'reindeer':
      return {
        what: t('kitchen.pReindeer', { defaultValue: 'Reindeer' }),
        from: t('kitchen.pReindeerFrom', { defaultValue: 'A Sámi herding family near Sarek' }),
      };
    case 'cloud':
      return {
        what: t('kitchen.pCloud', { defaultValue: 'Cloudberries' }),
        from: t('kitchen.pCloudFrom', { defaultValue: 'One family in Norrbotten (location withheld)' }),
      };
    case 'rye':
      return {
        what: t('kitchen.pRye', { defaultValue: 'Rye' }),
        from: t('kitchen.pRyeFrom', { defaultValue: 'Stone-milled in Västergötland' }),
      };
    case 'beer':
      return {
        what: t('kitchen.pBeer', { defaultValue: 'Pilsner and malt' }),
        from: t('kitchen.pBeerFrom', { defaultValue: 'Bruket Bryggeri' }),
      };
    case 'coffee':
      return {
        what: t('kitchen.pCoffee', { defaultValue: 'Coffee' }),
        from: t('kitchen.pCoffeeFrom', { defaultValue: 'Kaffeverket, roasted Mondays' }),
      };
  }
}

const NEAR_KM = 200;
const LABEL_R = 70;

/** The map slip: Sweden on an azimuthal equidistant projection centred on the kitchen; distance from the centre is true. */
function MapSlip({ hot, onHot }: { hot: Producer['id'] | null; onHot: (id: Producer['id'] | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const near = PRODUCERS.filter((p) => p.km < NEAR_KM);
  const fan = fanAngles(near, 29);
  const lf = useLocaleFormat();
  const nf = (n: number) => lf.number(n);
  return (
    <Slot i={2} className="rp-slot-map">
      <figure className="rp-dkt rp-dkt-map">
        <header className="rp-dkt-head">
          <span className="rp-dkt-no">{t('kitchen.mapStamp', { defaultValue: 'Map slip' })}</span>
          <span className="rp-dkt-small">{t('kitchen.mapCentre', { defaultValue: 'Centred on Verkstadsgatan' })}</span>
        </header>
        <svg
          className="rp-map"
          viewBox={`${-MAP_UNITS - 6} ${-MAP_UNITS - 6} ${(MAP_UNITS + 6) * 2} ${(MAP_UNITS + 6) * 2}`}
          role="img"
          aria-label={t('kitchen.mapLabel', {
            defaultValue:
              'Map of Sweden centred on the kitchen in Göteborg, with the eleven producers plotted at their distance from it. The table lists them.',
          })}
        >
          <defs>
            <clipPath id="rp-map-clip">
              <circle r={MAP_UNITS} />
            </clipPath>
          </defs>
          <g clipPath="url(#rp-map-clip)">
            <circle r={MAP_UNITS} className="rp-map-sea" />
            {NEIGHBOUR_PATHS.map((d, i) => (
              <path key={i} d={d} className="rp-map-land2" />
            ))}
            <path d={SWEDEN_PATH} className="rp-map-land" />
          </g>
          <circle r={MAP_UNITS} className="rp-map-edge" />
          {[100, 500, 1000].map((km) => (
            <g key={km}>
              <circle r={(km / MAP_KM) * MAP_UNITS} className="rp-map-ring" />
              <text x={0} y={-(km / MAP_KM) * MAP_UNITS - 3} className="rp-map-ringlabel" textAnchor="middle">
                {t('kitchen.km', { defaultValue: '{{km}} km', km: nf(km) })}
              </text>
            </g>
          ))}
          <path d="M-6 0H6M0 -6V6" className="rp-map-cross" />
          {PRODUCERS.map((p, idx) => {
            const pt = producerPoint(p, MAP_KM, MAP_UNITS);
            const far = p.km >= NEAR_KM;
            const a = far ? (p.bearing * Math.PI) / 180 : (fan[p.id]! * Math.PI) / 180;
            const r2 = (v: number) => Math.round(v * 100) / 100;
            const lx = r2(far ? pt.x + Math.sin(a) * 20 : Math.sin(a) * LABEL_R);
            const ly = r2(far ? pt.y - Math.cos(a) * 20 : -Math.cos(a) * LABEL_R);
            const n = idx + 1;
            return (
              <g
                key={p.id}
                className="rp-map-p"
                data-hot={hot === p.id ? 'true' : 'false'}
                onMouseEnter={() => onHot(p.id)}
                onMouseLeave={() => onHot(null)}
              >
                <path d={`M${pt.x} ${pt.y}L${lx} ${ly}`} className="rp-map-lead" />
                <circle cx={pt.x} cy={pt.y} r={2.6} className="rp-map-dot" />
                <circle cx={lx} cy={ly} r={9.5} className="rp-map-tag" />
                <text x={lx} y={ly + 4.6} textAnchor="middle" className="rp-map-no">
                  {n}
                </text>
              </g>
            );
          })}
        </svg>
        <figcaption className="rp-dkt-legend">
          {t('kitchen.mapLegend', {
            defaultValue:
              'Radius is distance, drawn linear: rings at 100, 500 and 1,000 km. Each dot sits at its distance in the table (by road) on the bearing to the named place. Cod (2 km) and coffee (4 km) sit under the cross at the centre. The cloudberry family’s location is withheld: its dot is at the middle of Norrbotten.',
          })}
        </figcaption>
      </figure>
    </Slot>
  );
}

function Suppliers({ hot, onHot }: { hot: Producer['id'] | null; onHot: (id: Producer['id'] | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <Slot i={3} className="rp-slot-suppliers">
      <article className="rp-dkt rp-dkt-suppliers" aria-labelledby="rp-producers">
        <header className="rp-dkt-head">
          <span className="rp-dkt-no">{t('kitchen.producersKicker', { defaultValue: 'Producers' })}</span>
          <span className="rp-dkt-small">{t('kitchen.suppliersStamp', { defaultValue: 'Suppliers' })}</span>
        </header>
        <h2 id="rp-producers" className="rp-dkt-title">
          {t('kitchen.producersTitle', { defaultValue: 'Eleven suppliers, and how far each one travels.' })}
        </h2>
        <table className="rp-dtable rp-dtable-sup" role="table">
          <caption>
            {t('kitchen.producersCaption', {
              defaultValue:
                'Distances are by road from Verkstadsgatan, rounded to five kilometres where they are more than ten.',
            })}
          </caption>
          <thead>
            <tr>
              <th scope="col" className="rp-r">
                {t('kitchen.colNo', { defaultValue: 'No.' })}
              </th>
              <th scope="col">{t('kitchen.colProduct', { defaultValue: 'What' })}</th>
              <th scope="col">{t('kitchen.colFrom', { defaultValue: 'From' })}</th>
              <th scope="col" className="rp-r">
                {t('kitchen.colKm', { defaultValue: 'Distance' })}
              </th>
              <th scope="col" className="rp-r">
                {t('kitchen.colSince', { defaultValue: 'Since' })}
              </th>
            </tr>
          </thead>
          <tbody>
            {PRODUCERS.map((p, i) => {
              const tx = producerText(p.id, t);
              return (
                <tr
                  key={p.id}
                  role="row"
                  data-hot={hot === p.id ? 'true' : 'false'}
                  onMouseEnter={() => onHot(p.id)}
                  onMouseLeave={() => onHot(null)}
                >
                  <td className="rp-r rp-no">{i + 1}</td>
                  <th scope="row">{tx.what}</th>
                  <td className="rp-from">{tx.from}</td>
                  <td className="rp-r rp-km">{t('kitchen.km', { defaultValue: '{{km}} km', km: p.km })}</td>
                  <td className="rp-r rp-since" data-label={t('kitchen.colSince', { defaultValue: 'Since' })}>
                    {p.since}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </article>
    </Slot>
  );
}

export function KitchenPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [hot, setHot] = useState<Producer['id'] | null>(null);
  usePageGround('#262b30');

  // Arm the stepped print once per rail as it scrolls into view. Without IntersectionObserver, or under reduced
  // motion, nothing is armed and every docket stays printed. The observer disconnects when each rail has printed.
  useEffect(() => {
    if (prefersReducedMotion() || typeof IntersectionObserver === 'undefined') return;
    const rails = Array.from(document.querySelectorAll<HTMLElement>('[data-rail]'));
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (!e.isIntersecting) continue;
          (e.target as HTMLElement).dataset.printed = 'true';
          io.unobserve(e.target);
        }
      },
      { threshold: 0.12 },
    );
    for (const r of rails) {
      r.dataset.armed = 'true';
      io.observe(r);
    }
    return () => io.disconnect();
  }, []);

  return (
    <div className="rp-page rp-p-kitchen">
      <header className="rp-kitchen-head">
        <p className="rp-kicker">{t('kitchen.kicker', { defaultValue: 'The kitchen' })}</p>
        <h1 className="rp-title">{t('kitchen.title', { defaultValue: 'Chemistry, timed to the minute.' })}</h1>
        <p className="rp-lede">
          {t('kitchen.lede', {
            defaultValue:
              'Alginate, calcium, gellan, lecithin and liquid nitrogen, used on ingredients from people we can name. The technique is the same every night; the timing is what makes it dinner.',
          })}
        </p>
      </header>

      <Service />

      <section className="rp-rails2" aria-label={t('kitchen.sheetsLabel', { defaultValue: 'Prep sheet and stations' })}>
        <div className="rp-rail" data-rail="">
          <span className="rp-bar" aria-hidden="true" />
          <div className="rp-pair2">
            <PrepSheet />
            <Stations />
          </div>
        </div>
      </section>

      <section className="rp-rails3">
        <div className="rp-rail" data-rail="">
          <span className="rp-bar" aria-hidden="true" />
          <div className="rp-pair3">
            <MapSlip hot={hot} onHot={setHot} />
            <Suppliers hot={hot} onHot={setHot} />
          </div>
        </div>
      </section>

      <footer className="rp-kitchen-foot">
        <p className="rp-closing">
          {t('kitchen.closingLine', {
            defaultValue: 'The bath is made at three. The doors open at quarter past five.',
          })}
        </p>
        <RrLink to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid">
          {t('site.closing.reserve', { defaultValue: 'Take a table' })}
        </RrLink>
      </footer>
    </div>
  );
}
