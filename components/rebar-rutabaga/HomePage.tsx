/**
 * The front of the house: a hall at nine per cent light and one candle. A full-bleed live panorama (still painted
 * first, see Panorama.tsx), the premise set as a poster page, the nine spheres hung on a crane rail at true size, the
 * house in one running sentence, three ruled doors and the line that sends you to the book.
 *
 * Everything is whole in server HTML. With no script, reduced motion or a weak device the scene is the graded still.
 */
import { lazy, Suspense, useEffect, useRef, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { COURSE_THEME } from '@/lib/rebar-rutabaga/theme';
import { MENU_PRICE_SEK } from '@/lib/rebar-rutabaga/prices';
import { courseText } from './copy';
import { RrLink, useKronor } from './shared';
import { usePageGround } from './usePageGround';

const Panorama = lazy(() => import('./Panorama').then((m) => ({ default: m.Panorama })));

/** One millimetre as a CSS pixel count (the 96 dpi reference pixel), so the spheres are drawn at the size they arrive. */
export const PX_PER_MM = 3.78;

function Scene() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const host = useRef<HTMLElement>(null);
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  return (
    <section ref={host} className="rp-scene" aria-labelledby="rp-hero-title">
      <div className="rp-hall">
        <img
          className="rp-hall-still"
          src="/images/rebar-rutabaga/hall-1600.webp"
          width={1600}
          height={900}
          alt=""
          fetchPriority="high"
          decoding="async"
          suppressHydrationWarning
        />
        {mounted ? (
          <Suspense fallback={null}>
            <Panorama hostRef={host} />
          </Suspense>
        ) : null}
        <div className="rp-hall-pool" aria-hidden="true" />
      </div>
      <div className="rp-scrim" aria-hidden="true" />

      <div className="rp-scene-text">
        <p className="rp-kicker">{t('home.kicker', { defaultValue: 'Göteborg · since 2021' })}</p>
        <h1 className="rp-h1" id="rp-hero-title">
          <span>Rebar</span> <span className="rp-amp">&amp;</span> <span>Rutabaga</span>
        </h1>
        <p className="rp-scene-lede">
          {t('home.lede', {
            defaultValue:
              'Nine courses, every one of them a sphere, served on blackened steel in a rebar foundry that closed in 1998. Twenty-four bulbs at nine per cent. One candle per table.',
          })}
        </p>
      </div>

      <div className="rp-scene-foot">
        <ul className="rp-readouts">
          <li>{t('hero.stars', { defaultValue: 'Two stars' })}</li>
          <li>{t('hero.nights', { defaultValue: 'Wed – Sat' })}</li>
          <li>
            <bdi>{kr(MENU_PRICE_SEK)}</bdi>
          </li>
        </ul>
        <div className="rp-scene-actions">
          <Link to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid">
            {t('home.ctaBook', { defaultValue: 'Reserve a table' })}
          </Link>
          <Link to="/rebar-rutabaga/menu" className="rp-textlink">
            {t('home.ctaMenu', { defaultValue: 'Read the menu' })}
          </Link>
        </div>
        <p className="rp-caption">
          {t('home.hallCaption', {
            defaultValue: 'A fabrication hall with an overhead crane, standing in for ours. Ours has the same rail and fewer bulbs.',
          })}
        </p>
      </div>
    </section>
  );
}

function Premise() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rp-premise" aria-labelledby="rp-premise">
      <h2 id="rp-premise" className="rp-poster">
        {t('premise.title', { defaultValue: 'The hall bent steel for thirty-five years. Now it bends liquids.' })}
      </h2>
      <div className="rp-story">
        <p>
          {t('premise.body', {
            defaultValue:
              'When we took the foundry over, everyone told us to warm it up — something on the walls, carpet, a smaller light. We took the walls back to lime plaster instead, kept the board-formed concrete with the patches where the rebar cages sat, and hung twenty-four bulbs at nine per cent. Then we built a menu that could survive in here. Every course is set into a sphere: bound with alginate, dropped into a calcium bath, and held until it is bitten. It is the same trade as the one this building was built for — something liquid, given a shape it keeps until it is put under load.',
          })}
        </p>
        <p>
          {t('home.premise2', {
            defaultValue:
              'The Dutch painted their banquets so the lemon was always half peeled and the glass half drunk: a feast caught at the moment before it is gone. We serve it that way. Each sphere holds for about four minutes at the table before the skin starts to give, so the plate arrives, you are told what it is in one sentence, and then it is yours.',
          })}
        </p>
      </div>
      <p className="rp-story-link">
        <RrLink to="/rebar-rutabaga/house" className="rp-textlink">
          {t('home.premiseCta', { defaultValue: 'The story of the house' })}
        </RrLink>
      </p>
    </section>
  );
}

/** The crane rail: nine spheres hang from a trolley track, each on a cable as long as it is wide, at true size. */
function Rail() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const [at, setAt] = useState(3);
  return (
    <section className="rp-rail" aria-labelledby="rp-courses">
      <header className="rp-rail-head">
        <p className="rp-kicker">{t('home.coursesKicker', { defaultValue: 'The bill of fare' })}</p>
        <h2 id="rp-courses" className="rp-rail-title">
          {t('home.coursesTitle', { defaultValue: 'Nine spheres, from two millimetres to thirty-eight.' })}
        </h2>
        <p className="rp-rail-lede">
          {t('home.coursesLede', {
            defaultValue:
              'Each course is drawn at the size it arrives. The smallest is a birch-sap pearl you take three hundred of on one spoon; the largest is a single ravioli of 400-day rutabaga that holds until it reaches 62 °C.',
          })}
        </p>
      </header>
      <div className="rp-rail-scroll" tabIndex={-1}>
        <div className="rp-rail-track" style={{ ['--at' as string]: at }}>
          <div className="rp-rail-beam" aria-hidden="true">
            <svg viewBox="0 0 1000 24" preserveAspectRatio="none" width="100%" height="24">
              <path d="M0 6H1000" stroke="currentColor" strokeWidth="2" fill="none" />
              <path d="M0 18H1000" stroke="currentColor" strokeWidth="1" fill="none" opacity=".6" />
              <path d={Array.from({ length: 84 }, (_, i) => `M${i * 12 + 2} 18l6-12`).join('')} stroke="currentColor" strokeWidth="1" fill="none" opacity=".5" />
            </svg>
            <span className="rp-trolley" />
          </div>
          <ol className="rp-rail-list">
            {COURSES.map((c, i) => {
              const text = courseText(c.id, t);
              const size = Math.max(8, c.diameterMm * PX_PER_MM);
              return (
                <li key={c.id} className="rp-hang" onMouseEnter={() => setAt(i)} onFocus={() => setAt(i)}>
                  <RrLink to={`/rebar-rutabaga/menu/${c.id}`} className="rp-hang-link">
                    <span className="rp-cable" style={{ blockSize: `${28 + size}px` }} aria-hidden="true" />
                    <span
                      className="rp-sphere"
                      aria-hidden="true"
                      style={{ inlineSize: size, blockSize: size, ['--c' as string]: COURSE_THEME[c.id].accent }}
                    />
                    <span className="rp-hang-no">{String(c.no).padStart(2, '0')}</span>
                    <span className="rp-hang-name">{text.name}</span>
                    <span className="rp-hang-spec">
                      <bdi>
                        {t('site.course.mm', { defaultValue: '{{mm}} mm', mm: c.diameterMm })} ·{' '}
                        {t('site.course.temp', { defaultValue: '{{temp}} °C', temp: c.tempC })}
                      </bdi>
                    </span>
                  </RrLink>
                </li>
              );
            })}
          </ol>
        </div>
      </div>
    </section>
  );
}

function Figures() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const notes = [
    t('home.fig1963', { defaultValue: 'The year the hall was poured. The floor is the original slab.' }),
    t('home.figLight', { defaultValue: 'Twenty-four tungsten bulbs, dimmed to nine per cent of forty watts.' }),
    t('home.figCovers', { defaultValue: 'Covers a seating, and never one more. There is no bar to wait at.' }),
    t('home.figDays', { defaultValue: 'Days the signature rutabaga spends in salt before it is a sphere.' }),
  ];
  const mark = (n: number) => (
    <sup>
      <a href={`#rp-note-${n}`} aria-label={t('home.noteLabel', { defaultValue: 'Note {{n}}', n })}>
        {n}
      </a>
    </sup>
  );
  return (
    <section className="rp-figures" aria-labelledby="rp-figures">
      <h2 id="rp-figures" className="rp-kicker">
        {t('home.figuresTitle', { defaultValue: 'The house in four figures' })}
      </h2>
      <p className="rp-sentence">
        {t('home.sentPoured', { defaultValue: 'Poured in' })} <em>1963</em>
        {mark(1)}. {t('home.sentLit', { defaultValue: 'Lit at' })} <em>9&nbsp;%</em>
        {mark(2)}. <em>22</em>
        {mark(3)} {t('home.sentCovers', { defaultValue: 'covers, never one more.' })} <em>400</em>
        {mark(4)} {t('home.sentDays', { defaultValue: 'days in salt.' })}
      </p>
      <ol className="rp-notes">
        {notes.map((n, i) => (
          <li key={i} id={`rp-note-${i + 1}`}>
            {n}
          </li>
        ))}
      </ol>
    </section>
  );
}

function Doors() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const doors = [
    {
      to: '/rebar-rutabaga/rooms' as const,
      title: t('home.doorRooms', { defaultValue: 'The rooms' }),
      body: t('home.doorRoomsBody', {
        defaultValue: 'A working weighbridge at the door, a hall thirty-one metres long, the calcium bath behind glass, and a private room hung with the foundry’s bending templates.',
      }),
    },
    {
      to: '/rebar-rutabaga/kitchen' as const,
      title: t('home.doorKitchen', { defaultValue: 'The kitchen' }),
      body: t('home.doorKitchenBody', {
        defaultValue: 'Nine cooks for twenty-two guests, six ways to set a liquid, and eleven producers within a day’s drive, plus one family in Norrbotten who will not say where the cloudberries grow.',
      }),
    },
    {
      to: '/rebar-rutabaga/cellar' as const,
      title: t('home.doorCellar', { defaultValue: 'The cellar' }),
      body: t('home.doorCellarBody', {
        defaultValue: 'Eight pours for nine courses (the first needs nothing), a juice pairing pressed that afternoon, and 1,400 bottles in the old oil store at eleven degrees.',
      }),
    },
  ];
  return (
    <section className="rp-doors" aria-labelledby="rp-doors">
      <h2 id="rp-doors" className="rp-kicker">
        {t('home.doorsTitle', { defaultValue: 'Three doors off the hall.' })}
      </h2>
      <ul>
        {doors.map((d) => (
          <li key={d.to}>
            <Link to={d.to} className="rp-door">
              <span className="rp-door-name">{d.title}</span>
              <span className="rp-door-body">{d.body}</span>
              <span className="rp-door-go">{t('home.doorMore', { defaultValue: 'Go in' })} →</span>
            </Link>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Close() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rp-close" aria-labelledby="rp-close">
      <p id="rp-close" className="rp-close-line">
        {t('home.closingLine', { defaultValue: 'Two seatings a night. Twenty-two chairs. The candle is already lit.' })}
      </p>
      <p className="rp-close-body">
        {t('home.closingBody', { defaultValue: 'Bookings open on the first of each month at 09:00 CET, for the month after next.' })}
      </p>
      <Link to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid">
        {t('site.closing.reserve', { defaultValue: 'Take a table' })}
      </Link>
    </section>
  );
}

export function HomePage() {
  usePageGround('#0b0907');
  return (
    <div className="rp-page rp-p-index">
      <Scene />
      <Premise />
      <Rail />
      <Figures />
      <Doors />
      <Close />
    </div>
  );
}
