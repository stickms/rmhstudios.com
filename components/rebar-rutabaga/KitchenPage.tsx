/**
 * The kitchen: one service, minute by minute (a pinned scene: the clock runs
 * from the first course to the last and each pearl lights as it leaves the
 * pass), the six techniques and which courses use them, the brigade, and the
 * producers as a table.
 */
import { useTranslation } from 'react-i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { courseText, techniqueText } from './copy';
import { Frame, PEARL_VAR } from './ornament';
import { ClosingBand, PageHead, RrLink, SectionHead } from './shared';
import { usePinnedScene } from './motion/useGsapScope';
import { BuildBrigade, SphereChapters } from './fx';

/** Minutes after the guest sits down that each course leaves the pass, in running order. */
export const LEAVES_PASS_MIN = [12, 24, 41, 62, 80, 98, 118, 140, 158] as const;
/** A seating's length at the table, in minutes: 2 h 50 min. */
export const SEATING_MIN = 170;

const TECHNIQUES = ['direct', 'reverse', 'frozen-reverse', 'fluid-gel', 'espuma', 'aerogel'] as const;

function Service() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const ref = usePinnedScene<HTMLElement>((tl, root) => {
    const pearls = root.querySelectorAll('.rr-svc-pearl');
    tl.fromTo(root.querySelector('.rr-svc-hand'), { x: 0 }, { x: 1000, duration: 1 }, 0).fromTo(
      root.querySelector('.rr-svc-line'),
      { strokeDasharray: 1, strokeDashoffset: 1 },
      { strokeDashoffset: 0, duration: 1 },
      0,
    );
    pearls.forEach((p, i) => {
      tl.fromTo(p, { opacity: 0.2, scale: 0.5, transformOrigin: '50% 50%' }, { opacity: 1, scale: 1, duration: 0.05 }, LEAVES_PASS_MIN[i]! / SEATING_MIN - 0.03);
    });
  }, '+=150%');
  return (
    <section className="rr-section" ref={ref} aria-labelledby="rr-service" style={{ minHeight: '100svh', display: 'grid', alignContent: 'center' }}>
      <div className="rr-wrap">
        <SectionHead
          id="rr-service"
          kicker={t('kitchen.serviceKicker', { defaultValue: 'One seating' })}
          title={t('kitchen.serviceTitle', { defaultValue: 'Nine courses in two hours and fifty minutes.' })}
          lede={t('kitchen.serviceLede', {
            defaultValue:
              'Each sphere holds for about four minutes, so the kitchen does not plate a course until the table before it is cleared. This is when each one leaves the pass, counted from the moment you sit down.',
          })}
        />
        <Frame>
          <svg className="rr-table-svg" viewBox="-30 0 1060 200" aria-hidden="true" focusable="false">
            <path d="M0 120H1000" stroke="var(--rr-rule)" strokeWidth="2" />
            <path className="rr-svc-line" d="M0 120H1000" stroke="url(#rr-gilt)" strokeWidth="2" pathLength={1} />
            {[0, 30, 60, 90, 120, 150, 170].map((m) => (
              <g key={m}>
                <path d={`M${(m / SEATING_MIN) * 1000} 112V128`} stroke="var(--rr-gilt-deep)" />
                <text x={(m / SEATING_MIN) * 1000} y="160" textAnchor="middle" fill="var(--rr-linen-faint)" fontSize="15">
                  {`${Math.floor(m / 60)}:${String(m % 60).padStart(2, '0')}`}
                </text>
              </g>
            ))}
            {COURSES.map((c, i) => {
              const x = (LEAVES_PASS_MIN[i]! / SEATING_MIN) * 1000;
              const r = 6 + c.diameterMm * 0.42;
              return (
                <g key={c.id} className="rr-svc-pearl" style={{ ['--pearl' as string]: PEARL_VAR[c.id] }}>
                  <circle cx={x} cy={120 - r - 10} r={r} className="rr-pearl-body" />
                  <circle cx={x} cy={120 - r - 10} r={r} fill="url(#rr-sheen)" />
                  <text x={x} y="186" textAnchor="middle" fill="var(--rr-gilt)" fontSize="16" fontFamily="var(--rr-black)">
                    {c.no}
                  </text>
                </g>
              );
            })}
            <g className="rr-svc-hand">
              <path d="M0 20V140" stroke="var(--rr-lemon)" strokeWidth="1.5" />
              <circle cx="0" cy="20" r="4" fill="var(--rr-lemon)" />
            </g>
          </svg>
        </Frame>
        <ol className="rr-skip-h">
          {COURSES.map((c, i) => (
            <li key={c.id}>
              {t('kitchen.serviceRow', {
                defaultValue: 'Course {{no}}, {{name}}: leaves the pass at {{min}} minutes',
                no: c.no,
                name: courseText(c.id, t).name,
                min: LEAVES_PASS_MIN[i],
              })}
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}

function Techniques() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rr-section" aria-labelledby="rr-tech">
      <div className="rr-wrap">
        <SectionHead
          id="rr-tech"
          kicker={t('kitchen.techKicker', { defaultValue: 'Hydrocolloids' })}
          title={t('kitchen.techTitle', { defaultValue: 'Six ways to give a liquid a skin.' })}
        />
        <div className="rr-grid rr-grid-3">
          {TECHNIQUES.map((id) => {
            const tx = techniqueText(id, t);
            const used = COURSES.filter((c) => c.technique === id);
            return (
              <Frame key={id} className="rr-panel" as="article">
                <h3 className="rr-heading">{tx.name}</h3>
                <p className="rr-body">{tx.body}</p>
                <p className="rr-small">
                  {t('kitchen.techUsed', { defaultValue: 'On tonight’s menu:' })}{' '}
                  {used.map((c, i) => (
                    <span key={c.id}>
                      {i > 0 ? ', ' : ''}
                      <RrLink to={`/rebar-rutabaga/menu/${c.id}`} className="rr-link">
                        {courseText(c.id, t).name}
                      </RrLink>
                    </span>
                  ))}
                </p>
              </Frame>
            );
          })}
        </div>
      </div>
    </section>
  );
}

function Brigade() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const rows = [
    [t('kitchen.roleHead', { defaultValue: 'Head chef' }), '1', t('kitchen.roleHeadDuty', { defaultValue: 'Calls every course from the pass; tastes every bath at 16:00.' })],
    [t('kitchen.roleSous', { defaultValue: 'Sous chefs' }), '2', t('kitchen.roleSousDuty', { defaultValue: 'One on the hot line, one on the cold; they swap on Fridays.' })],
    [t('kitchen.roleBath', { defaultValue: 'Bath cooks' }), '2', t('kitchen.roleBathDuty', { defaultValue: 'Drop, time, rinse and plate every sphere; nobody else touches the bath.' })],
    [t('kitchen.roleGarde', { defaultValue: 'Garde-manger' }), '1', t('kitchen.roleGardeDuty', { defaultValue: 'Oysters, cures, the 400-day salt, and the koji room.' })],
    [t('kitchen.rolePastry', { defaultValue: 'Pastry' }), '1', t('kitchen.rolePastryDuty', { defaultValue: 'The cloudberry, the gravel, and Tuesday’s butter.' })],
    [t('kitchen.rolePass', { defaultValue: 'Pass and plates' }), '2', t('kitchen.rolePassDuty', { defaultValue: 'Warm the steel, wipe the rims, carry. Two hundred plates a seating.' })],
  ] as const;
  return (
    <section className="rr-section" aria-labelledby="rr-brigade">
      <BuildBrigade>
      <div className="rr-wrap rr-split">
        <div className="rr-sticky" data-fx-build="">
          <SectionHead
            id="rr-brigade"
            kicker={t('kitchen.brigadeKicker', { defaultValue: 'The brigade' })}
            title={t('kitchen.brigadeTitle', { defaultValue: 'Nine cooks for twenty-two guests.' })}
            lede={t('kitchen.brigadeLede', { defaultValue: 'Most of the work happens before the doors open. The bath is made at 15:00, tasted at 16:00 and discarded after the second seating.' })}
          />
        </div>
        <div className="rr-table-wrap" data-fx-build="">
          <table className="rr-table">
            <caption>{t('kitchen.brigadeCaption', { defaultValue: 'Who cooks, and what they own' })}</caption>
            <thead>
              <tr>
                <th scope="col">{t('kitchen.colRole', { defaultValue: 'Station' })}</th>
                <th scope="col">{t('kitchen.colCount', { defaultValue: 'Cooks' })}</th>
                <th scope="col">{t('kitchen.colDuty', { defaultValue: 'What they own' })}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(([role, n, duty]) => (
                <tr key={role}>
                  <td className="rr-cell-key">{role}</td>
                  <td className="rr-cell-num">{n}</td>
                  <td>{duty}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
      </BuildBrigade>
    </section>
  );
}

function Producers() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const rows = [
    [t('kitchen.pBirch', { defaultValue: 'Birch sap' }), t('kitchen.pBirchFrom', { defaultValue: 'A stand of 140 trees, north of Alingsås' }), 45, 2021],
    [t('kitchen.pOyster', { defaultValue: 'Flat oysters' }), t('kitchen.pOysterFrom', { defaultValue: 'Hand-lifted, Bohuslän coast' }), 150, 2021],
    [t('kitchen.pSwede', { defaultValue: 'Rutabaga' }), t('kitchen.pSwedeFrom', { defaultValue: 'One field outside Varberg' }), 75, 2019],
    [t('kitchen.pCod', { defaultValue: 'Cod' }), t('kitchen.pCodFrom', { defaultValue: 'Line-caught Skagerrak, via the Göteborg auction' }), 2, 2021],
    [t('kitchen.pMarrow', { defaultValue: 'Marrow bones' }), t('kitchen.pMarrowFrom', { defaultValue: 'A butcher in Halland' }), 90, 2022],
    [t('kitchen.pLingon', { defaultValue: 'Lingonberries' }), t('kitchen.pLingonFrom', { defaultValue: 'Picked in Dalsland, September' }), 160, 2021],
    [t('kitchen.pReindeer', { defaultValue: 'Reindeer' }), t('kitchen.pReindeerFrom', { defaultValue: 'A Sámi herding family near Sarek' }), 1100, 2022],
    [t('kitchen.pCloud', { defaultValue: 'Cloudberries' }), t('kitchen.pCloudFrom', { defaultValue: 'One family in Norrbotten (location withheld)' }), 1000, 2021],
    [t('kitchen.pRye', { defaultValue: 'Rye' }), t('kitchen.pRyeFrom', { defaultValue: 'Stone-milled in Västergötland' }), 110, 2021],
    [t('kitchen.pBeer', { defaultValue: 'Pilsner and malt' }), t('kitchen.pBeerFrom', { defaultValue: 'Bruket Bryggeri' }), 30, 2021],
    [t('kitchen.pCoffee', { defaultValue: 'Coffee' }), t('kitchen.pCoffeeFrom', { defaultValue: 'Kaffeverket, roasted Mondays' }), 4, 2021],
  ] as const;
  return (
    <section className="rr-section" aria-labelledby="rr-producers">
      <div className="rr-wrap">
        <SectionHead
          id="rr-producers"
          kicker={t('kitchen.producersKicker', { defaultValue: 'Producers' })}
          title={t('kitchen.producersTitle', { defaultValue: 'Eleven suppliers, and how far each one travels.' })}
        />
        <div className="rr-table-wrap">
          <table className="rr-table">
            <caption>{t('kitchen.producersCaption', { defaultValue: 'Distances are by road from Verkstadsgatan, rounded to five kilometres where they are more than ten.' })}</caption>
            <thead>
              <tr>
                <th scope="col">{t('kitchen.colProduct', { defaultValue: 'What' })}</th>
                <th scope="col">{t('kitchen.colFrom', { defaultValue: 'From' })}</th>
                <th scope="col">{t('kitchen.colKm', { defaultValue: 'Distance' })}</th>
                <th scope="col">{t('kitchen.colSince', { defaultValue: 'Since' })}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(([what, from, km, since]) => (
                <tr key={what}>
                  <td className="rr-cell-key">{what}</td>
                  <td>{from}</td>
                  <td className="rr-cell-num">{t('kitchen.km', { defaultValue: '{{km}} km', km })}</td>
                  <td className="rr-cell-num">{since}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </section>
  );
}

export function KitchenPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <>
      <PageHead
        kicker={t('kitchen.kicker', { defaultValue: 'The kitchen' })}
        title={t('kitchen.title', { defaultValue: 'Chemistry, timed to the minute.' })}
        lede={t('kitchen.lede', {
          defaultValue:
            'Alginate, calcium, gellan, lecithin and liquid nitrogen, used on ingredients from people we can name. The technique is the same every night; the timing is what makes it dinner.',
        })}
      />
      <Service />
      <SphereChapters />
      <Techniques />
      <Brigade />
      <Producers />
      <ClosingBand line={t('kitchen.closingLine', { defaultValue: 'The bath is made at three. The doors open at quarter past five.' })} />
    </>
  );
}
