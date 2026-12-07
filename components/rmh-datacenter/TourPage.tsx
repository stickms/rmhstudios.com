/**
 * /rmh-datacenter/tour — the walk from the front door to the NOC, as eight doors.
 *
 * Each door is one station of the tour the campuses run on weekday mornings: a screen-printed still (found photographs, each
 * printed offline into the page's two inks) beside an ink panel with the room's text. A rectilinear plan at the inline-start edge lights the room you are
 * at, a badge at the top-end is stamped with its number, and a pair of door leaves slides open once as each door comes
 * into view (door 2, the mantrap, opens two in turn: the one behind closes before the one in front opens).
 *
 * The page is complete without any of that: server HTML has every door open, reduced motion drops the leaves and the
 * snap, and without script the plan is simply a plan. With a door's heading focused (tab to it, or choose a port on
 * the plan), Arrow Down / Page Down go to the next door, Arrow Up / Page Up to the one before, Home / End to the ends,
 * and focus moves to that door's heading.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { CSSProperties, KeyboardEvent, MouseEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { DcLink } from './chrome';

type DoorId = 'lobby' | 'mantrap' | 'hall' | 'cage' | 'meetme' | 'electrical' | 'plant' | 'noc';

interface Door {
  id: DoorId;
  name: string;
  room: string;
  body: string;
  photo: { src: string; alt: string };
}

/** The plan, 200 x 600: each room's box and the port that stands for it. */
const ROOMS: { id: DoorId; box: [number, number, number, number]; port: [number, number] }[] = [
  { id: 'lobby', box: [24, 14, 152, 52], port: [100, 40] },
  { id: 'mantrap', box: [84, 66, 32, 44], port: [100, 88] },
  { id: 'hall', box: [16, 110, 168, 190], port: [150, 140] },
  { id: 'cage', box: [30, 150, 70, 60], port: [65, 180] },
  { id: 'meetme', box: [112, 232, 58, 56], port: [141, 260] },
  { id: 'electrical', box: [16, 320, 104, 54], port: [68, 347] },
  { id: 'plant', box: [16, 394, 168, 96], port: [150, 442] },
  { id: 'noc', box: [56, 512, 88, 62], port: [100, 543] },
];

/** The two leaves of every door and, for the mantrap, a second pair that opens after the first. */
function Leaves({ second }: { second?: boolean }) {
  return (
    <>
      <i className="tr-leaf tr-leaf-a" />
      <i className="tr-leaf tr-leaf-b" />
      {second ? (
        <>
          <i className="tr-leaf tr-leaf-a tr-leaf-2" />
          <i className="tr-leaf tr-leaf-b tr-leaf-2" />
        </>
      ) : null}
    </>
  );
}

export default function TourPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const doors: Door[] = [
    {
      id: 'lobby',
      name: t('tour-1-name-2', { defaultValue: 'Lobby' }),
      room: t('tour-1-room', { defaultValue: 'Perimeter and lobby · L1, L2' }),
      body: t('tour-1-body', {
        defaultValue:
          'You arrive through a vehicle trap and an anti-ram fence to a staffed desk. Your name is on a ticket raised at least 24 hours ago, and the photo ID you bring has to match it. Nobody is on the floor without one.',
      }),
      photo: {
        src: '/rmh-datacenter/tour-lobby.webp',
        alt: t('tour-1-photo', { defaultValue: 'A standing lobby desk with a brass lamp, beneath two glazed notice boards on a stone wall, printed in two tones.' }),
      },
    },
    {
      id: 'mantrap',
      name: t('tour-2-name-2', { defaultValue: 'Mantrap' }),
      room: t('tour-2-room', { defaultValue: 'Interlock · L3' }),
      body: t('tour-2-body', {
        defaultValue:
          'A single-occupancy interlock that weighs you and reads your badge. The door behind closes before the one in front opens, so tailgating is not against the rules; it is impossible.',
      }),
      photo: {
        src: '/rmh-datacenter/tour-mantrap.webp',
        alt: t('tour-2-photo', { defaultValue: 'A caged revolving turnstile and a keypad door in a white corridor, printed in two tones.' }),
      },
    },
    {
      id: 'hall',
      name: t('tour-3-name-2', { defaultValue: 'Data hall' }),
      room: t('tour-3-room', { defaultValue: 'Cold aisle, hot aisle · L4' }),
      body: t('tour-3-body-2', {
        defaultValue:
          'Ninety-six metres of cabinets at Ashburn, cold aisle in front and a contained hot aisle behind. Biometric at the hall door; cameras on every aisle, kept 90 days.',
      }),
      photo: {
        src: '/rmh-datacenter/tour-hall.webp',
        alt: t('tour-3-photo', { defaultValue: 'A row of perforated-door cabinets receding down an aisle, printed in two tones.' }),
      },
    },
    {
      id: 'cage',
      name: t('tour-4-name-2', { defaultValue: 'Your cage' }),
      room: t('tour-4-room', { defaultValue: 'Cage and cabinet · L5' }),
      body: t('tour-4-body', {
        defaultValue:
          'Biometric again at the cage, an electronic lock on every cabinet and a log of each opening you can export. The A and B busway taps are labelled at the top of the rack, metered per outlet.',
      }),
      photo: {
        src: '/rmh-datacenter/tour-cage.webp',
        alt: t('tour-4-photo', { defaultValue: 'A wire-mesh cage beside a row of locked cabinets, with a crash cart parked in front, printed in two tones.' }),
      },
    },
    {
      id: 'meetme',
      name: t('tour-5-name-2', { defaultValue: 'Meet-me room' }),
      room: t('tour-5-room', { defaultValue: 'Carriers and cross-connects' }),
      body: t('tour-5-body', {
        defaultValue:
          'Fourteen carriers at Ashburn, eighteen at Frankfurt, entering through two diverse conduits. A cross-connect from your cage to any of them is a one-time fee and a patch documented with both ends named.',
      }),
      photo: {
        src: '/rmh-datacenter/tour-meetme.webp',
        alt: t('tour-5-photo', { defaultValue: 'Racks of switches and routers with bundles of patch cables looking up the rack, printed in two tones.' }),
      },
    },
    {
      id: 'electrical',
      name: t('tour-6-name-2', { defaultValue: 'Electrical rooms' }),
      room: t('tour-6-room', { defaultValue: 'Switchgear and UPS' }),
      body: t('tour-6-body', {
        defaultValue:
          'Two of everything, in two rooms with a fire wall between them: switchgear, then two lithium-ion UPS trains, each holding the hall for eight minutes. Either room can be shut for work while the hall runs on the other.',
      }),
      photo: {
        src: '/rmh-datacenter/tour-electrical.webp',
        alt: t('tour-6-photo', { defaultValue: 'A curved switchboard of round dials and breaker switches above an operator’s desk, printed in two tones.' }),
      },
    },
    {
      id: 'plant',
      name: t('tour-7-name-2', { defaultValue: 'Plant yard and roof' }),
      room: t('tour-7-room', { defaultValue: 'Plant yard and roof deck' }),
      body: t('tour-7-body', {
        defaultValue:
          'The generator yard, with 72 hours of fuel and two contracted resupply routes, then up to the roof deck where the dry coolers and chillers reject the heat — or, at Frankfurt, the exchangers that sell it.',
      }),
      photo: {
        src: '/rmh-datacenter/tour-plant.webp',
        alt: t('tour-7-photo', { defaultValue: 'A diesel generator set with its radiator and exhaust pipework in a plant room, printed in two tones.' }),
      },
    },
    {
      id: 'noc',
      name: t('tour-8-name-2', { defaultValue: 'NOC' }),
      room: t('tour-8-room', { defaultValue: 'Network operations centre' }),
      body: t('tour-8-body', {
        defaultValue:
          'Where it ends: the room that watches all six campuses. Every outlet’s draw at one-minute resolution, every inlet temperature, every border router. A P1 raised here is acknowledged in fifteen minutes by a named person.',
      }),
      photo: {
        src: '/rmh-datacenter/tour-noc.webp',
        alt: t('tour-8-photo', { defaultValue: 'A curved control-room wall of chart recorders and indicator panels around a central console, printed in two tones.' }),
      },
    },
  ];

  const [cur, setCur] = useState(0);
  // Doors below the fold stand shut until they arrive (state, not attributes set by hand, so hydration stays clean).
  const [armed, setArmed] = useState<number[]>([]);
  const [opened, setOpened] = useState<number[]>([]);
  const root = useRef<HTMLDivElement>(null);
  const heads = useRef<(HTMLHeadingElement | null)[]>([]);

  // Which door is across the middle of the screen, and the one-time opening of each leaf pair as it arrives.
  useEffect(() => {
    const el = root.current;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const sections = Array.from(el.querySelectorAll<HTMLElement>('.tr-door'));
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const vh = window.innerHeight;
    if (!reduced) {
      setArmed(sections.filter((s) => s.getBoundingClientRect().top > vh * 0.6).map((s) => Number(s.dataset.i)));
    }
    const mid = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) setCur(Number((e.target as HTMLElement).dataset.i));
      },
      { rootMargin: '-45% 0px -45% 0px' },
    );
    const open = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (e.isIntersecting) {
            const n = Number((e.target as HTMLElement).dataset.i);
            setOpened((o) => (o.includes(n) ? o : [...o, n]));
            open.unobserve(e.target);
          }
        }
      },
      { threshold: 0.3 },
    );
    sections.forEach((s) => {
      mid.observe(s);
      open.observe(s);
    });
    return () => {
      mid.disconnect();
      open.disconnect();
    };
  }, []);

  const goto = useCallback((i: number, focus = true) => {
    const n = Math.max(0, Math.min(doors.length - 1, i));
    const h = heads.current[n];
    const sec = document.getElementById(`tour-door-${n + 1}`);
    const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    sec?.scrollIntoView({ behavior: reduced ? 'auto' : 'smooth', block: 'start' });
    if (focus) h?.focus({ preventScroll: true });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the door count is fixed
  }, []);

  const onKey = (e: KeyboardEvent<HTMLElement>) => {
    const i = heads.current.findIndex((h) => h === e.target);
    if (i < 0 || e.altKey || e.ctrlKey || e.metaKey) return;
    const next: Record<string, number> = {
      ArrowDown: i + 1,
      PageDown: i + 1,
      ArrowUp: i - 1,
      PageUp: i - 1,
      Home: 0,
      End: doors.length - 1,
    };
    if (e.key in next) {
      e.preventDefault();
      goto(next[e.key]!);
    }
  };

  const onPort = (i: number) => (e: MouseEvent) => {
    e.preventDefault();
    goto(i);
  };

  const now = doors[cur]!;

  return (
    <div className="tr-page" ref={root} data-cur={cur + 1}>
      <header className="tr-head">
        <p className="tr-kicker">{t('nav-tour', { defaultValue: 'Hall tour' })}</p>
        <h1 className="tr-h1">{t('tour-title-2', { defaultValue: 'From the front door to the NOC, in eight doors.' })}</h1>
        <p className="tr-lede">
          {t('tour-lede-2', {
            defaultValue:
              'The tour every campus runs on weekday mornings, escorted by the engineer who runs that floor. Scroll to walk it; the plan beside you keeps your place. The figures are Ashburn’s unless a door says otherwise.',
          })}
        </p>
      </header>

      <div className="tr-walk">
        <aside className="tr-plan" aria-label={t('tour-plan-label', { defaultValue: 'Plan of the hall, with the eight stations' })}>
          <p className="tr-now" role="status" aria-live="polite">
            <span className="tr-now-n">
              {t('tour-now', { defaultValue: 'Door {{n}} of {{total}}', n: cur + 1, total: doors.length })}
            </span>
            <span className="tr-now-name">{now.name}</span>
          </p>
          <ol className="tr-strip">
            {doors.map((d, i) => (
              <li key={d.id}>
                <a
                  href={`#tour-door-${i + 1}`}
                  onClick={onPort(i)}
                  aria-current={i === cur ? 'step' : undefined}
                  aria-label={t('tour-port', { defaultValue: 'Door {{n}}: {{name}}', n: i + 1, name: d.name })}
                >
                  {i + 1}
                </a>
              </li>
            ))}
          </ol>
          <svg className="tr-plan-svg" viewBox="0 0 200 600">
            <path className="tr-route" d={ROOMS.map((r, i) => `${i ? 'L' : 'M'}${r.port[0]} ${r.port[1]}`).join('')} />
            {ROOMS.map((r, i) => (
              <rect
                key={r.id}
                className={`tr-room${i === cur ? ' is-lit' : ''}`}
                x={r.box[0]}
                y={r.box[1]}
                width={r.box[2]}
                height={r.box[3]}
              />
            ))}
            {[0, 1, 2, 3, 4].map((k) => (
              <path key={k} className="tr-rows" d={`M${28} ${192 + k * 22}H${100 - 8}M${112} ${192 + k * 22}H${176}`} />
            ))}
            <path className="tr-rows" d="M68 320V374" />
            {ROOMS.map((r, i) => (
              <a
                key={r.id}
                href={`#tour-door-${i + 1}`}
                onClick={onPort(i)}
                aria-label={t('tour-port', { defaultValue: 'Door {{n}}: {{name}}', n: i + 1, name: doors[i]!.name })}
                aria-current={i === cur ? 'step' : undefined}
                className={`tr-port${i === cur ? ' is-lit' : ''}`}
              >
                <circle className="tr-hit" cx={r.port[0]} cy={r.port[1]} r="22" />
                <circle className="tr-dot" cx={r.port[0]} cy={r.port[1]} r="13" />
                <text x={r.port[0]} y={r.port[1] + 5} textAnchor="middle">
                  {i + 1}
                </text>
              </a>
            ))}
          </svg>
        </aside>

        <div
          className="tr-doors"
          role="group"
          aria-label={t('tour-doors-label', { defaultValue: 'The eight doors of the tour' })}
          onKeyDown={onKey}
        >
          {doors.map((d, i) => (
            <section
              key={d.id}
              id={`tour-door-${i + 1}`}
              className="tr-door"
              data-i={i}
              data-armed={armed.includes(i) ? '' : undefined}
              data-open={opened.includes(i) ? '' : undefined}
              aria-labelledby={`tour-h-${i + 1}`}
              style={{ '--i': i } as CSSProperties}
            >
              <div className="tr-media">
                <img src={d.photo.src} alt={d.photo.alt} width={1000} height={625} loading={i === 0 ? undefined : 'lazy'} decoding="async" suppressHydrationWarning />
                <Leaves second={d.id === 'mantrap'} />
              </div>
              <div className="tr-card">
                <p className="tr-tag">
                  {t('tour-door-of', { defaultValue: 'Door {{n}} of {{total}}', n: i + 1, total: doors.length })}
                  <span> · {d.room}</span>
                </p>
                <h2
                  id={`tour-h-${i + 1}`}
                  className="tr-h2"
                  tabIndex={-1}
                  ref={(el) => {
                    heads.current[i] = el;
                  }}
                >
                  {d.name}
                </h2>
                <p className="tr-body">{d.body}</p>
              </div>
            </section>
          ))}

          <section className="tr-end" aria-labelledby="tour-end-h">
            <h2 id="tour-end-h" className="tr-end-h">
              {t('fac-cta-heading', { defaultValue: 'Walk the hall before you sign for it' })}
            </h2>
            <p className="tr-end-p">
              {t('con-response-tour', {
                defaultValue:
                  'Site tours run on weekday mornings and are escorted by the engineer who runs that floor. Bring photo ID that matches the name on the request.',
              })}
            </p>
            <div className="tr-end-links">
              <DcLink to="/rmh-datacenter/contact" intent="Site tour" className="tr-btn">
                {t('book-a-tour', { defaultValue: 'Book a tour' })}
              </DcLink>
              <DcLink to="/rmh-datacenter/facilities" className="tr-link">
                {t('all-six-campuses', { defaultValue: 'All six campuses' })}
              </DcLink>
            </div>
            <p className="tr-credit">
              {t('tour-credit-2', {
                defaultValue:
                  'The stills are found photographs, printed here in two tones: the hall, the cage and the meet-me room by Brett Sayles and Sergei Starostin (Pexels); the generator by Mikael Häggström (CC0); the lobby desk by Carol M. Highsmith, the turnstile, the switchboard and the control room from the Historic American Engineering Record (Library of Congress).',
              })}
            </p>
          </section>
        </div>
      </div>

      <div className="tr-badge" aria-hidden="true" key={cur}>
        <span>{t('tour-badge', { defaultValue: 'ACCESS' })}</span>
        <b>{String(cur + 1).padStart(2, '0')}</b>
        <span>{`/ ${String(doors.length).padStart(2, '0')}`}</span>
      </div>
    </div>
  );
}

