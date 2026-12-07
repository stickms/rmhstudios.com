/**
 * The menu as an instrument plate, then a ledger: the nine spheres at true size on a millimetre ruler (Plate.tsx), a
 * ruled table of the courses, the bath in three line drawings and what it costs set with leader dots.
 * Steel ground; the plate and the ledger are one card laid on it; the one on the sign is deep violet.
 */
import { useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { COURSES, JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/menu';
import { courseText, techniqueText } from './copy';
import { Plate } from './Plate';
import { RrLink, useKronor } from './shared';

function Ledger({ hot, onHot }: { hot: string | null; onHot: (id: string | null) => void }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rp-ledger" aria-labelledby="rp-bill">
      <h2 id="rp-bill" className="rp-kicker">
        {t('menu.billTitle', { defaultValue: 'The bill of fare' })} · {t('menu.billKicker', { defaultValue: 'Winter, as served' })}
      </h2>
      <table className="rp-table" aria-label={t('menu.globeList', { defaultValue: 'The nine courses' })}>
        <thead>
          <tr>
            <th scope="col">{t('menu.colNo', { defaultValue: 'No.' })}</th>
            <th scope="col">{t('menu.colCourse', { defaultValue: 'Course' })}</th>
            <th scope="col">{t('course.technique', { defaultValue: 'Technique' })}</th>
            <th scope="col" className="rp-num">
              {t('menu.colMm', { defaultValue: 'mm' })}
            </th>
            <th scope="col" className="rp-num">
              {t('menu.colTemp', { defaultValue: '°C' })}
            </th>
            <th scope="col">{t('course.wine', { defaultValue: 'In the glass' })}</th>
          </tr>
        </thead>
        <tbody>
          {COURSES.map((c) => {
            const text = courseText(c.id, t);
            return (
              <tr key={c.id} data-hot={hot === c.id ? 'true' : 'false'} onMouseEnter={() => onHot(c.id)} onMouseLeave={() => onHot(null)}>
                <td className="rp-t-no">{String(c.no).padStart(2, '0')}</td>
                <th scope="row" className="rp-t-name">
                  <RrLink to={`/rebar-rutabaga/menu/${c.id}`} onFocus={() => onHot(c.id)} onBlur={() => onHot(null)}>
                    {text.name}
                  </RrLink>
                  {c.signature ? <span className="rp-sig">{t('menu.signature', { defaultValue: 'The one on the sign' })}</span> : null}
                </th>
                <td>{techniqueText(c.technique, t).name}</td>
                <td className="rp-num" data-unit=" mm">{c.diameterMm}</td>
                <td className="rp-num" data-unit=" °C">{c.tempC}</td>
                <td>{text.pairing}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </section>
  );
}

/** Three line drawings, 1 px: a beaker of alginate, a drop into the bath, the rinse. */
function Bath() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const steps = [
    {
      n: 'I',
      title: t('menu.bath1Title', { defaultValue: 'Bind' }),
      body: t('menu.bath1Body', {
        defaultValue: 'The liquid takes half a per cent of sodium alginate, blended and rested overnight so the air leaves it. Or, for reverse spheres, two per cent calcium lactate, which tastes of nothing.',
      }),
      art: (
        <>
          <path d="M42 18H98M48 18L52 100H88L92 18" />
          <path d="M50 52H90" strokeDasharray="3 3" />
          <path d="M70 6V40M62 32L70 40L78 32" />
          <path d="M46 44H54M46 70H54M46 96H54" />
        </>
      ),
    },
    {
      n: 'II',
      title: t('menu.bath2Title', { defaultValue: 'Drop' }),
      body: t('menu.bath2Body', {
        defaultValue: 'A spoon or a pipette lowers it into the bath behind the glass: calcium chloride at half a per cent, held at 4 °C. The skin begins the instant the two touch.',
      }),
      art: (
        <>
          <path d="M66 4H74V30L70 38L66 30Z" />
          <path d="M20 58H120V108H20Z" />
          <path d="M22 70H118" />
          <circle cx="70" cy="86" r="12" />
          <ellipse cx="70" cy="70" rx="26" ry="4" strokeDasharray="3 3" />
        </>
      ),
    },
    {
      n: 'III',
      title: t('menu.bath3Title', { defaultValue: 'Hold' }),
      body: t('menu.bath3Body', {
        defaultValue: 'Forty-five seconds for a caviar pearl, three minutes for the rutabaga. Rinsed in cold water to stop the set, plated, and carried. At the table it holds for about four minutes.',
      }),
      art: (
        <>
          <circle cx="70" cy="56" r="40" />
          <path d="M70 56V22M70 56L92 66" />
          <path d="M70 16V22M70 96V90M30 56H36M104 56H110" />
          <path d="M52 112Q70 104 88 112" />
        </>
      ),
    },
  ];
  return (
    <section className="rp-bath" aria-labelledby="rp-bath">
      <div className="rp-rule" aria-hidden="true" />
      <h2 id="rp-bath" className="rp-h2">
        {t('menu.bathTitle', { defaultValue: 'Every course starts in the same bath.' })}
      </h2>
      <p className="rp-kicker">{t('menu.bathKicker', { defaultValue: 'Behind the glass' })}</p>
      <ol className="rp-steps">
        {steps.map((s) => (
          <li key={s.n}>
            <svg viewBox="0 0 140 120" width="140" height="120" fill="none" stroke="currentColor" strokeWidth="1" aria-hidden="true">
              {s.art}
            </svg>
            <p className="rp-step-n">{s.n}</p>
            <h3 className="rp-h3">{s.title}</h3>
            <p>{s.body}</p>
          </li>
        ))}
      </ol>
    </section>
  );
}

function Cost() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const rows: [string, string][] = [
    [t('menu.priceLabel', { defaultValue: 'The menu, per guest · nine courses' }), kr(MENU_PRICE_SEK)],
    [t('book.wine', { defaultValue: 'Wine pairing' }), kr(WINE_PAIRING_SEK)],
    [t('book.juice', { defaultValue: 'Juice pairing' }), kr(JUICE_PAIRING_SEK)],
    [t('book.atTable', { defaultValue: 'At table' }), t('book.atTableValue', { defaultValue: '2 h 50 min' })],
    [t('menu.service', { defaultValue: 'Service' }), t('menu.serviceValue', { defaultValue: 'Included' })],
    [t('menu.changes', { defaultValue: 'Menu changes' }), t('menu.changesValue', { defaultValue: 'Four times a year' })],
  ];
  return (
    <section className="rp-cost" aria-labelledby="rp-price">
      <div className="rp-rule" aria-hidden="true" />
      <div>
        <p className="rp-kicker">{t('menu.priceKicker', { defaultValue: 'One menu, one price' })}</p>
        <h2 id="rp-price" className="rp-h2">
          {t('menu.priceTitle', { defaultValue: 'What it costs' })}
        </h2>
        <div className="rp-cost-actions">
          <Link to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid">
            {t('menu.priceCta', { defaultValue: 'Take a table' })}
          </Link>
          <Link to="/rebar-rutabaga/cellar" className="rp-textlink">
            {t('menu.cellarCta', { defaultValue: 'The pairings' })}
          </Link>
        </div>
      </div>
      <dl className="rp-leaders">
        {rows.map(([k, v]) => (
          <div key={k}>
            <dt>{k}</dt>
            <dd>
              <bdi>{v}</bdi>
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

export function MenuPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [hot, setHot] = useState<string | null>(null);
  return (
    <div className="rp-page rp-site rp-p-menu">
      <header className="rp-menu-head">
        <div className="rp-rule" aria-hidden="true" />
        <p className="rp-big-nine" aria-hidden="true">
          9
        </p>
        <div>
          <p className="rp-kicker">{t('menu.kicker', { defaultValue: 'The tasting menu' })}</p>
          <h1 className="rp-menu-title">{t('menu.pageTitle', { defaultValue: 'Nine courses. All of them spheres.' })}</h1>
          <p className="rp-menu-lede">
            {t('menu.lede', {
              defaultValue:
                'One menu a night, the same for every table, in the same order. It runs from cold to hot to cold again, and from a pearl of two millimetres to a ravioli of thirty-eight. Tell us about allergies when you book.',
            })}
          </p>
        </div>
      </header>
      <div className="rp-card rp-sheet">
        <Plate hot={hot} onHot={setHot} />
        <Ledger hot={hot} onHot={setHot} />
      </div>
      <Bath />
      <Cost />
      <p className="rp-menu-close">{t('menu.closingLine', { defaultValue: 'Course three has been in the bath since you parked.' })}</p>
    </div>
  );
}
