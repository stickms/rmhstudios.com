/**
 * The menu: the bill of fare as an engraved list, the nine pearls on the glass
 * globe set in a pewter charger (turn it, or pick from the list beside it,
 * which is the keyboard and screen-reader path), the bath (a pinned scene: a
 * drop falls, a skin forms, the clock runs), and the prices.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from '@tanstack/react-router';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/prices';
import { courseText, techniqueText } from './copy';
import { MenuGlobe } from './MenuGlobe';
import { Frame, Pearl, Rosette } from './ornament';
import { ClosingBand, PageHead, RrLink, SectionHead, useKronor } from './shared';
import { usePinnedScene } from './motion/useGsapScope';
import { CourseCylinder, TurnCards } from './fx';

function BillOfFare() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rr-section" aria-labelledby="rr-bill">
      <div className="rr-wrap">
        <Frame className="rr-bill">
          <SectionHead
            id="rr-bill"
            kicker={t('menu.billKicker', { defaultValue: 'Winter, as served' })}
            title={t('menu.billTitle', { defaultValue: 'The bill of fare' })}
          />
          <ol className="rr-bill-list">
            {COURSES.map((c) => {
              const text = courseText(c.id, t);
              return (
                <li key={c.id} className="rr-bill-row" data-rr-rise="">
                  <span className="rr-course-no" aria-hidden="true">
                    {c.no}
                  </span>
                  <h3 className="rr-bill-name">
                    <RrLink to={`/rebar-rutabaga/menu/${c.id}`} className="rr-link">
                      {text.name}
                    </RrLink>
                    {c.signature ? <span className="rr-bill-sig">{t('menu.signature', { defaultValue: 'The one on the sign' })}</span> : null}
                  </h3>
                  <p className="rr-bill-specs">
                    <span>{techniqueText(c.technique, t).name}</span>
                    <span>{t('site.course.mm', { defaultValue: '{{mm}} mm', mm: c.diameterMm })}</span>
                    <span>{t('site.course.temp', { defaultValue: '{{temp}} °C', temp: c.tempC })}</span>
                    <span>{text.pairing}</span>
                  </p>
                </li>
              );
            })}
          </ol>
        </Frame>
      </div>
    </section>
  );
}

function GlobeSection() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [selected, setSelected] = useState(0);
  const course = COURSES[selected] ?? COURSES[0]!;
  const text = courseText(course.id, t);
  return (
    <section className="rr-section" aria-labelledby="rr-globe">
      <div className="rr-wrap">
        <SectionHead
          id="rr-globe"
          kicker={t('menu.globeKicker', { defaultValue: 'Turn the charger' })}
          title={t('menu.globeTitle', { defaultValue: 'The menu is a sphere because the food is.' })}
          lede={t('menu.globeLede', {
            defaultValue:
              'Every pearl on the glass is a course, drawn at the diameter it is served and in the colour it is. Drag the globe to turn it, press it to send a wave across the surface, or choose from the list.',
          })}
        />
        <div className="rr-globe-wrap">
          <div className="rr-charger">
            <div className="rr-charger-in">
              <MenuGlobe selected={selected} onSelect={setSelected} />
            </div>
          </div>
          <div>
            <ul className="rr-globe-list" aria-label={t('menu.globeList', { defaultValue: 'The nine courses' })}>
              {COURSES.map((c, i) => (
                <li key={c.id}>
                  <button type="button" className="rr-globe-btn" aria-pressed={i === selected} onClick={() => setSelected(i)}>
                    <span className="rr-course-no" aria-hidden="true">
                      {c.no}
                    </span>
                    <span>{courseText(c.id, t).name}</span>
                    <span className="rr-small rr-num">{t('site.course.mm', { defaultValue: '{{mm}} mm', mm: c.diameterMm })}</span>
                  </button>
                </li>
              ))}
            </ul>
            <div className="rr-globe-detail" aria-live="polite">
              <h3 className="rr-heading">{text.name}</h3>
              <p className="rr-body" style={{ marginBlockStart: 10 }}>
                {text.blurb}
              </p>
              <p style={{ marginBlockStart: 14 }}>
                <RrLink to={`/rebar-rutabaga/menu/${course.id}`} className="rr-more rr-link">
                  {t('menu.globeMore', { defaultValue: 'The course in full' })}
                </RrLink>
              </p>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}

/** The bath, pinned: a drop leaves the pipette, falls into calcium, grows a skin, and the clock runs. */
function Bath() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const ref = usePinnedScene<HTMLElement>((tl, root) => {
    const q = (s: string) => root.querySelector(s);
    const steps = root.querySelectorAll('.rr-step');
    tl.fromTo(q('.rr-bath-drop'), { y: -150, scale: 0.7 }, { y: 0, scale: 1, duration: 0.3, ease: 'power2.in' }, 0)
      .fromTo(
        q('.rr-bath-ripple'),
        { scale: 0.2, opacity: 0.9, transformOrigin: '50% 50%' },
        { scale: 1.6, opacity: 0, duration: 0.25, immediateRender: false },
        0.3,
      )
      .fromTo(q('.rr-bath-skin'), { strokeDasharray: 1, strokeDashoffset: 1 }, { strokeDashoffset: 0, duration: 0.35 }, 0.42)
      .fromTo(q('.rr-bath-clock'), { strokeDasharray: 1, strokeDashoffset: 1 }, { strokeDashoffset: 0, duration: 0.45 }, 0.5)
      .fromTo(steps, { opacity: 0.25 }, { opacity: 1, duration: 0.15, stagger: 0.32 }, 0);
  }, '+=130%');

  const steps = [
    {
      n: 'I',
      title: t('menu.bath1Title', { defaultValue: 'Bind' }),
      body: t('menu.bath1Body', {
        defaultValue: 'The liquid takes half a per cent of sodium alginate, blended and rested overnight so the air leaves it. Or, for reverse spheres, two per cent calcium lactate, which tastes of nothing.',
      }),
    },
    {
      n: 'II',
      title: t('menu.bath2Title', { defaultValue: 'Drop' }),
      body: t('menu.bath2Body', {
        defaultValue: 'A spoon or a pipette lowers it into the bath behind the glass: calcium chloride at half a per cent, held at 4 °C. The skin begins the instant the two touch.',
      }),
    },
    {
      n: 'III',
      title: t('menu.bath3Title', { defaultValue: 'Hold' }),
      body: t('menu.bath3Body', {
        defaultValue: 'Forty-five seconds for a caviar pearl, three minutes for the rutabaga. Rinsed in cold water to stop the set, plated, and carried. At the table it holds for about four minutes.',
      }),
    },
  ];

  return (
    <section className="rr-wrap rr-bath" ref={ref} aria-labelledby="rr-bath">
      <div>
        <SectionHead
          id="rr-bath"
          kicker={t('menu.bathKicker', { defaultValue: 'Behind the glass' })}
          title={t('menu.bathTitle', { defaultValue: 'Every course starts in the same bath.' })}
        />
        <ol className="rr-steps">
          {steps.map((s) => (
            <li key={s.n} className="rr-step">
              <span className="rr-step-n" aria-hidden="true">
                {s.n}
              </span>
              <h3 className="rr-heading">{s.title}</h3>
              <p className="rr-body">{s.body}</p>
            </li>
          ))}
        </ol>
      </div>
      <div className="rr-bath-stage" aria-hidden="true">
        <svg className="rr-bath-svg" viewBox="0 0 400 460">
          {/* pipette */}
          <path d="M188 0H212V70L204 96H196L188 70Z" fill="rgba(230,240,240,0.12)" stroke="url(#rr-gilt)" strokeWidth="1.4" />
          {/* bath: a glass tank, liquid at 4 °C */}
          <path d="M40 200H360V420C360 436 348 448 332 448H68C52 448 40 436 40 420Z" fill="rgba(170,200,210,0.08)" stroke="rgba(220,235,240,0.5)" strokeWidth="2" />
          <path d="M44 250H356V420C356 434 346 444 332 444H68C54 444 44 434 44 420Z" fill="rgba(120,170,190,0.18)" />
          <path d="M44 250H356" stroke="rgba(220,240,250,0.6)" strokeWidth="1.2" />
          <ellipse className="rr-bath-ripple" cx="200" cy="250" rx="60" ry="8" fill="none" stroke="#e6f2f5" strokeWidth="1.4" />
          {/* the drop, which becomes the sphere */}
          <g className="rr-bath-drop" style={{ ['--pearl' as string]: 'var(--rebar-pearl-rutabaga)' }}>
            <circle cx="200" cy="300" r="34" className="rr-pearl-body" />
            <circle cx="200" cy="300" r="34" fill="url(#rr-shade)" />
            <circle cx="200" cy="300" r="34" fill="url(#rr-sheen)" />
            <circle className="rr-bath-skin" cx="200" cy="300" r="37" fill="none" stroke="#f6edd0" strokeWidth="2" pathLength={1} />
          </g>
          {/* the clock: three minutes */}
          <circle cx="330" cy="130" r="34" fill="none" stroke="var(--rr-rule)" strokeWidth="4" />
          <circle
            className="rr-bath-clock"
            cx="330"
            cy="130"
            r="34"
            fill="none"
            stroke="url(#rr-gilt)"
            strokeWidth="4"
            pathLength={1}
            transform="rotate(-90 330 130)"
          />
          <text x="330" y="137" textAnchor="middle" fill="var(--rr-linen)" fontSize="20" fontStyle="italic">
            3:00
          </text>
        </svg>
      </div>
    </section>
  );
}

function Prices() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  return (
    <section className="rr-section" aria-labelledby="rr-price">
      <div className="rr-wrap rr-split rr-split-even">
        <div>
          <SectionHead kicker={t('menu.priceKicker', { defaultValue: 'One menu, one price' })} title={t('menu.priceTitle', { defaultValue: 'What it costs' })} />
          <p id="rr-price" className="rr-price">
            {kr(MENU_PRICE_SEK)}
          </p>
          <p className="rr-small" style={{ marginBlockStart: 10 }}>
            {t('book.perGuest', { defaultValue: 'Per guest · nine courses' })}
          </p>
          <div className="rr-actions">
            <Link to="/rebar-rutabaga/reservations" className="rr-btn rr-btn-gilt">
              {t('menu.priceCta', { defaultValue: 'Take a table' })}
            </Link>
            <Link to="/rebar-rutabaga/cellar" className="rr-btn rr-btn-line">
              {t('menu.cellarCta', { defaultValue: 'The pairings' })}
            </Link>
          </div>
        </div>
        <dl className="rr-facts">
          <div>
            <dt>{t('book.wine', { defaultValue: 'Wine pairing' })}</dt>
            <dd>{kr(WINE_PAIRING_SEK)}</dd>
          </div>
          <div>
            <dt>{t('book.juice', { defaultValue: 'Juice pairing' })}</dt>
            <dd>{kr(JUICE_PAIRING_SEK)}</dd>
          </div>
          <div>
            <dt>{t('book.atTable', { defaultValue: 'At table' })}</dt>
            <dd>{t('book.atTableValue', { defaultValue: '2 h 50 min' })}</dd>
          </div>
          <div>
            <dt>{t('menu.service', { defaultValue: 'Service' })}</dt>
            <dd>{t('menu.serviceValue', { defaultValue: 'Included' })}</dd>
          </div>
          <div>
            <dt>{t('menu.changes', { defaultValue: 'Menu changes' })}</dt>
            <dd>{t('menu.changesValue', { defaultValue: 'Four times a year' })}</dd>
          </div>
        </dl>
      </div>
    </section>
  );
}

export function MenuPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <>
      <PageHead
        kicker={t('menu.kicker', { defaultValue: 'The tasting menu' })}
        title={t('menu.pageTitle', { defaultValue: 'Nine courses. All of them spheres.' })}
        lede={t('menu.lede', {
          defaultValue:
            'One menu a night, the same for every table, in the same order. It runs from cold to hot to cold again, and from a pearl of two millimetres to a ravioli of thirty-eight. Tell us about allergies when you book.',
        })}
        aside={
          <div className="rr-pearl-stand">
            <Rosette />
            <div className="rr-pearl-row">
              {COURSES.map((c) => (
                <Pearl key={c.id} course={c.id} style={{ width: `${10 + c.diameterMm}px` }} />
              ))}
            </div>
          </div>
        }
      />
      <BillOfFare />
      <CourseCylinder />
      <GlobeSection />
      <Bath />
      <TurnCards />
      <Prices />
      <ClosingBand line={t('menu.closingLine', { defaultValue: 'Course three has been in the bath since you parked.' })} />
    </>
  );
}
