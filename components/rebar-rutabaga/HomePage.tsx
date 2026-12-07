/**
 * The front of the house: the still life lit by one candle (a pinned scene: the
 * light spreads, the peel unspools, the pearls come up out of the dark), the
 * premise under an illuminated initial, the nine courses on a track that scrolls
 * sideways while the page holds still, the house in four figures, three doors,
 * and the candle at the foot.
 *
 * With no script, reduced motion or a small screen, every scene is drawn in its
 * finished state and scrolls like the rest of the page.
 */
import { useTranslation } from 'react-i18next';
import { Link } from '@tanstack/react-router';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { MENU_PRICE_SEK } from '@/lib/rebar-rutabaga/prices';
import { courseText } from './copy';
import { Cartouche, Frame, Pearl, PeelRule, Rosette, StillLife } from './ornament';
import { ClosingBand, RrLink, SectionHead, useKronor } from './shared';
import { useGsapScope, usePinnedScene } from './motion/useGsapScope';
import { PIN_QUERY } from './motion/prefers';
import { ClosingTunnel, FoundryToBanquet, GenieDoors } from './fx';

function Hero() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const ref = usePinnedScene<HTMLElement>(
    (tl, root) => {
      const q = (s: string) => root.querySelectorAll(s);
      tl.fromTo(q('.rr-painting-dark'), { '--light': '34%' }, { '--light': '128%', duration: 1 }, 0)
        .fromTo(
          q('.rr-still-peel path'),
          { strokeDasharray: 1, strokeDashoffset: 1 },
          { strokeDashoffset: 0, duration: 0.7, ease: 'power1.inOut' },
          0.15,
        )
        .fromTo(
          q('.rr-still-pearl'),
          { opacity: 0.25, scale: 0.6, transformOrigin: '50% 50%' },
          { opacity: 1, scale: 1, duration: 0.4, stagger: 0.04, ease: 'back.out(2)' },
          0.3,
        )
        .fromTo(q('.rr-still-fly'), { x: -40, y: -60 }, { x: 0, y: 0, duration: 0.5 }, 0.45);
    },
    '+=110%',
  );

  return (
    <section className="rr-hero" ref={ref} aria-labelledby="rr-hero-title">
      <div className="rr-wrap rr-hero-inner">
        <div className="rr-hero-text">
          <Cartouche>{t('home.kicker', { defaultValue: 'Göteborg · since 2021' })}</Cartouche>
          <h1 className="rr-hero-title" id="rr-hero-title">
            <span className="rr-hero-line">Rebar</span>{' '}
            <span className="rr-hero-line">
              <span className="rr-amp">&amp;</span> Rutabaga
            </span>
          </h1>
          <p className="rr-lede">
            {t('home.lede', {
              defaultValue:
                'Nine courses, every one of them a sphere, served on blackened steel in a rebar foundry that closed in 1998. Twenty-four bulbs at nine per cent. One candle per table.',
            })}
          </p>
          <ul className="rr-hero-meta">
            <li>{t('hero.stars', { defaultValue: 'Two stars' })}</li>
            <li>{t('hero.nights', { defaultValue: 'Wed – Sat' })}</li>
            <li>{kr(MENU_PRICE_SEK)}</li>
          </ul>
          <div className="rr-actions">
            <Link to="/rebar-rutabaga/menu" className="rr-btn rr-btn-gilt">
              {t('home.ctaMenu', { defaultValue: 'Read the menu' })}
            </Link>
            <Link to="/rebar-rutabaga/reservations" className="rr-btn rr-btn-line">
              {t('home.ctaBook', { defaultValue: 'Reserve a table' })}
            </Link>
          </div>
        </div>
        <Frame as="figure" className="rr-painting">
          <div className="rr-painting-canvas">
            <StillLife />
            <div className="rr-painting-dark" aria-hidden="true" />
          </div>
          <figcaption className="rr-painting-label">
            <em>{t('home.paintingTitle', { defaultValue: 'Pronkstilleven with lemon, oyster and nine pearls' })}</em>
            <span>{t('home.paintingMedium', { defaultValue: 'Tallow, pewter and calcium on velvet, Verkstadsgatan 4' })}</span>
          </figcaption>
        </Frame>
      </div>
    </section>
  );
}

function Premise() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rr-section" aria-labelledby="rr-premise">
      <div className="rr-wrap rr-split">
        <div className="rr-sticky">
          <Rosette />
          <h2 id="rr-premise" className="rr-title" style={{ marginBlockStart: 20 }} data-rr-rise="">
            {t('premise.title', { defaultValue: 'The hall bent steel for thirty-five years. Now it bends liquids.' })}
          </h2>
        </div>
        <div>
          <p className="rr-body rr-dropcap" style={{ fontSize: '1.2rem' }}>
            {t('premise.body', {
              defaultValue:
                'When we took the foundry over, everyone told us to warm it up — something on the walls, carpet, a smaller light. We took the walls back to lime plaster instead, kept the board-formed concrete with the patches where the rebar cages sat, and hung twenty-four bulbs at nine per cent. Then we built a menu that could survive in here. Every course is set into a sphere: bound with alginate, dropped into a calcium bath, and held until it is bitten. It is the same trade as the one this building was built for — something liquid, given a shape it keeps until it is put under load.',
            })}
          </p>
          <p className="rr-body" style={{ marginBlockStart: '1.2em' }} data-rr-rise="">
            {t('home.premise2', {
              defaultValue:
                'The Dutch painted their banquets so the lemon was always half peeled and the glass half drunk: a feast caught at the moment before it is gone. We serve it that way. Each sphere holds for about four minutes at the table before the skin starts to give, so the plate arrives, you are told what it is in one sentence, and then it is yours.',
            })}
          </p>
          <div className="rr-actions">
            <Link to="/rebar-rutabaga/house" className="rr-btn rr-btn-line">
              {t('home.premiseCta', { defaultValue: 'The story of the house' })}
            </Link>
          </div>
        </div>
      </div>
    </section>
  );
}

function CourseTrack() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const ref = useGsapScope<HTMLElement>(({ gsap, root }) => {
    const track = root.querySelector<HTMLElement>('.rr-track');
    if (!track) return;
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      track.dataset.pinned = 'true';
      const distance = () => Math.max(0, track.scrollWidth - track.clientWidth);
      gsap.to(track, {
        x: () => (document.documentElement.dir === 'rtl' ? distance() : -distance()),
        ease: 'none',
        scrollTrigger: {
          trigger: root,
          start: 'top top',
          end: () => `+=${distance()}`,
          pin: true,
          scrub: 0.6,
          invalidateOnRefresh: true,
          anticipatePin: 1,
        },
      });
      return () => {
        delete track.dataset.pinned;
      };
    });
    return () => mm.revert();
  });

  return (
    <section className="rr-track-section" ref={ref} aria-labelledby="rr-courses">
      <div className="rr-wrap rr-track-head">
        <SectionHead
          id="rr-courses"
          kicker={t('home.coursesKicker', { defaultValue: 'The bill of fare' })}
          title={t('home.coursesTitle', { defaultValue: 'Nine spheres, from two millimetres to thirty-eight.' })}
          lede={t('home.coursesLede', {
            defaultValue:
              'Each course is drawn at the size it arrives. The smallest is a birch-sap pearl you take three hundred of on one spoon; the largest is a single ravioli of 400-day rutabaga that holds until it reaches 62 °C.',
          })}
        />
      </div>
      <ol className="rr-track">
        {COURSES.map((c) => {
          const text = courseText(c.id, t);
          return (
            <li key={c.id} className="rr-track-card">
              <RrLink to={`/rebar-rutabaga/menu/${c.id}`} className="rr-panel-link" style={{ height: '100%' }}>
                <Frame>
                  <span className="rr-course-no" aria-hidden="true">
                    {c.no}
                  </span>
                  <Pearl course={c.id} className="rr-track-pearl" style={{ width: `${48 + c.diameterMm * 1.9}px` }} />
                  <h3 className="rr-heading">{text.name}</h3>
                  <p className="rr-track-specs">
                    <span>{t('site.course.mm', { defaultValue: '{{mm}} mm', mm: c.diameterMm })}</span>
                    <span>{t('site.course.temp', { defaultValue: '{{temp}} °C', temp: c.tempC })}</span>
                  </p>
                </Frame>
              </RrLink>
            </li>
          );
        })}
      </ol>
    </section>
  );
}

function Figures() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const figures = [
    ['1963', t('home.fig1963', { defaultValue: 'The year the hall was poured. The floor is the original slab.' })],
    ['9 %', t('home.figLight', { defaultValue: 'Twenty-four tungsten bulbs, dimmed to nine per cent of forty watts.' })],
    ['22', t('home.figCovers', { defaultValue: 'Covers a seating, and never one more. There is no bar to wait at.' })],
    ['400', t('home.figDays', { defaultValue: 'Days the signature rutabaga spends in salt before it is a sphere.' })],
  ] as const;
  return (
    <section className="rr-section rr-section-tight" aria-labelledby="rr-figures">
      <div className="rr-wrap">
        <h2 id="rr-figures" className="rr-label" style={{ marginBlockEnd: 18 }}>
          {t('home.figuresTitle', { defaultValue: 'The house in four figures' })}
        </h2>
        <div className="rr-figures">
          {figures.map(([n, l]) => (
            <div key={n} className="rr-figure" data-rr-rise="">
              <span className="rr-figure-n">{n}</span>
              <span className="rr-figure-l">{l}</span>
            </div>
          ))}
        </div>
      </div>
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
    <section className="rr-section" aria-labelledby="rr-doors">
      <div className="rr-wrap">
        <SectionHead id="rr-doors" kicker={t('home.doorsKicker', { defaultValue: 'Through the house' })} title={t('home.doorsTitle', { defaultValue: 'Three doors off the hall.' })} />
        <GenieDoors>
        <div className="rr-grid rr-grid-3">
          {doors.map((d) => (
            <Link key={d.to} to={d.to} className="rr-panel-link" data-rr-rise="">
              <Frame className="rr-panel" style={{ height: '100%' }}>
                <h3 className="rr-heading">{d.title}</h3>
                <p className="rr-body">{d.body}</p>
                <span className="rr-more">{t('home.doorMore', { defaultValue: 'Go in' })}</span>
              </Frame>
            </Link>
          ))}
        </div>
        </GenieDoors>
      </div>
    </section>
  );
}

export function HomePage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <>
      <Hero />
      <div className="rr-wrap">
        <PeelRule />
      </div>
      <Premise />
      <FoundryToBanquet />
      <CourseTrack />
      <Figures />
      <Doors />
      <ClosingTunnel>
      <ClosingBand
        line={t('home.closingLine', { defaultValue: 'Two seatings a night. Twenty-two chairs. The candle is already lit.' })}
        body={t('home.closingBody', {
          defaultValue: 'Bookings open on the first of each month at 09:00 CET, for the month after next.',
        })}
      />
      </ClosingTunnel>
    </>
  );
}
