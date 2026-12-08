/**
 * Visit: a sign on the weighbridge. A board of rectangular panels in the site's two materials (lilac card and steel
 * plate, four-pixel steel gutters), one oversized address, a live status sign worked out in Stockholm time, a
 * you-are-here street diagram with arrows marching to the door, and four pictogram panels for the questions guests ask
 * first.
 *
 * Server HTML is the whole board with the standing hours on the sign. Scripts only replace the sign's words with the
 * live status (once a minute) and run the arrows while the diagram is on screen, for twelve seconds at a time, never
 * under reduced motion and never in a hidden tab.
 */
import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { clockText, statusAt } from '@/lib/rebar-rutabaga/hours';
import type { Status, Ymd } from '@/lib/rebar-rutabaga/hours';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { RrLink } from './shared';
import { prefersReducedMotion } from './motion/prefers';

/** The words on the sign for a status. Text first: the state is never only a colour. */
function signText(
  s: Status | null,
  t: TFunction<'c-rebar-rutabaga'>,
  dayName: (d: Ymd) => string,
): { main: string; sub: string } {
  if (!s) {
    return {
      main: t('visit.signStanding', { defaultValue: 'Doors {{a}} and {{b}}', a: '17:15', b: '20:30' }),
      sub: t('visit.signStandingSub', { defaultValue: 'Wednesday to Saturday' }),
    };
  }
  switch (s.kind) {
    case 'before':
      return {
        main: t('visit.signBefore', { defaultValue: 'Doors {{time}} tonight', time: clockText(s.doors) }),
        sub: t('visit.signBeforeSub', { defaultValue: 'Open today' }),
      };
    case 'doors':
      return {
        main: t('visit.signDoors', { defaultValue: 'Doors open now' }),
        sub: t('visit.signDoorsSub', { defaultValue: 'Seating at {{time}}', time: clockText(s.start) }),
      };
    case 'seating':
      return s.next === null
        ? {
            main: t('visit.signOpenLast', { defaultValue: 'Open now' }),
            sub: t('visit.signOpenLastSub', { defaultValue: 'Second seating under way' }),
          }
        : {
            main: t('visit.signOpen', { defaultValue: 'Open now' }),
            sub: t('visit.signOpenSub', { defaultValue: 'Second seating {{time}}', time: clockText(s.next) }),
          };
    case 'done':
      return {
        main: t('visit.signDone', { defaultValue: 'Closed for tonight' }),
        sub: t('visit.signNext', {
          defaultValue: 'Next doors {{day}} {{time}}',
          day: dayName(s.next),
          time: clockText(s.doors),
        }),
      };
    case 'private':
      return {
        main: t('visit.signPrivate', { defaultValue: 'Closed today: Tuesdays are private dining' }),
        sub: t('visit.signNext', {
          defaultValue: 'Next doors {{day}} {{time}}',
          day: dayName(s.next),
          time: clockText(s.doors),
        }),
      };
    case 'closed': {
      const why =
        s.reason === 'july'
          ? t('visit.signJuly', { defaultValue: 'Closed for July' })
          : s.reason === 'midsummer'
            ? t('visit.signMidsummer', { defaultValue: 'Closed for midsummer' })
            : s.reason === 'winter'
              ? t('visit.signWinter', { defaultValue: 'Closed until 8 January' })
              : t('visit.signShut', { defaultValue: 'Closed today' });
      return {
        main: why,
        sub: t('visit.signNext', {
          defaultValue: 'Next doors {{day}} {{time}}',
          day: dayName(s.next),
          time: clockText(s.doors),
        }),
      };
    }
  }
}

/** The address, large; below 520px it breaks as Verkstads-gatan so the line fits. */
function BigAddress({ text }: { text: string }) {
  const m = /^(.*?)(gatan)(.*)$/i.exec(text);
  return (
    <h1 className="rv-address" dir="ltr">
      <span className="rv-sr">{text}</span>
      <span aria-hidden="true">
        {m ? (
          <>
            <span className="rv-a1">
              {m[1]}
              <span className="rv-hy">-</span>
            </span>
            <span className="rv-a2">
              {m[2]}
              {m[3]}
            </span>
          </>
        ) : (
          text
        )}
      </span>
    </h1>
  );
}

/** A 24-unit pictogram: three-pixel strokes, round ends, aria-hidden; the panel carries the words. */
function Pictogram({ kind }: { kind: 'access' | 'coat' | 'lamp' | 'calendar' }) {
  const d: Record<typeof kind, ReactNode> = {
    access: (
      <>
        <path d="M3 20h18" />
        <path d="M5 20V11l7-6 7 6v9" />
        <path d="M9 20v-6h6v6" />
      </>
    ),
    coat: (
      <>
        <path d="M9 3 4 6l1 14h5V9" />
        <path d="M15 3l5 3-1 14h-5V9" />
        <path d="M9 3c1 2 5 2 6 0" />
      </>
    ),
    lamp: (
      <>
        <path d="M9 18h6M10 21h4" />
        <path d="M8 14a6 6 0 1 1 8 0c-1 1-1 2-1 4H9c0-2 0-3-1-4z" />
      </>
    ),
    calendar: (
      <>
        <path d="M4 6h16v14H4z" />
        <path d="M4 11h16M8 3v5M16 3v5" />
        <path d="M8 15l3 3M11 15l-3 3" />
      </>
    ),
  };
  return (
    <svg
      className="rv-pic"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
    >
      {d[kind]}
    </svg>
  );
}

const CHEVRON_X = Array.from({ length: 22 }, (_, i) => 90 + i * 36);
const CHEVRON_Y = Array.from({ length: 4 }, (_, i) => 400 - i * 36);

function Street({ marching }: { marching: boolean }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <svg
      className="rv-street"
      data-march={marching ? 'true' : 'false'}
      viewBox="100 40 610 460"
      role="img"
      aria-label={t('visit.planAlt', {
        defaultValue:
          'Plan of the block: the foundry hall on Verkstadsgatan, the weighbridge apron and entrance on the street side, four parking spaces on the apron, the pattern shop at the north end.',
      })}
    >
      <defs>
        <clipPath id="rv-leg-h">
          <rect x="400" y="428" width="270" height="34" />
        </clipPath>
        <clipPath id="rv-leg-v">
          <rect x="396" y="338" width="32" height="90" />
        </clipPath>
        <pattern id="rv-hatch" width="12" height="12" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <path d="M0 0V12" />
        </pattern>
      </defs>
      {/* the roads, as dark bands cut into the plate */}
      <rect className="rv-road" x="0" y="420" width="800" height="60" />
      <rect className="rv-road" x="640" y="0" width="60" height="420" />
      <path className="rv-centre" d="M0 450H800M670 0V420" />
      {/* the block */}
      <rect className="rv-block" x="120" y="120" width="440" height="210" />
      <rect className="rv-block" x="120" y="52" width="270" height="68" />
      <rect className="rv-hazard" x="200" y="330" width="240" height="90" />
      <path className="rv-apron" d="M200 330v90h240V330" />
      <path className="rv-door" d="M394 330h36" />
      <path className="rv-bays" d="M470 340v46M500 340v46M530 340v46M560 340v46M590 340v46" />
      <g className="rv-lab">
        <text x="340" y="232" textAnchor="middle" className="rv-lab-l">
          {t('visit.planHall', { defaultValue: 'Foundry hall' })}
        </text>
        <text x="255" y="96" textAnchor="middle">
          {t('visit.planPatterns', { defaultValue: 'Pattern shop' })}
        </text>
        <text x="203" y="372" className="rv-lab-b">
          {t('visit.planBridge', { defaultValue: 'Weighbridge' })}
        </text>
        <text x="530" y="414" textAnchor="middle">
          P
        </text>
        <text x="112" y="472" className="rv-lab-road">
          {t('visit.planStreet', { defaultValue: 'Verkstadsgatan' })}
        </text>
        <text
          x="688"
          y="210"
          textAnchor="middle"
          transform="rotate(-90 688 210)"
          className="rv-lab-road"
          dominantBaseline="middle"
        >
          {t('visit.planCross', { defaultValue: 'side street' })}
        </text>
      </g>
      {/* the route, from the side street to the door: chevrons marching */}
      <g clipPath="url(#rv-leg-h)">
        <g className="rv-march rv-march-h">
          {CHEVRON_X.map((x) => (
            <path key={x} className="rv-chev" d={`M${x} 436l-12 14 12 14`} />
          ))}
        </g>
      </g>
      <g clipPath="url(#rv-leg-v)">
        <g className="rv-march rv-march-v">
          {CHEVRON_Y.map((y) => (
            <path key={y} className="rv-chev" d={`M396 ${y}l16 -12 16 12`} />
          ))}
        </g>
      </g>
      <circle className="rv-here" cx="412" cy="330" r="9" />
    </svg>
  );
}

export function VisitPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const lf = useLocaleFormat();
  const [status, setStatus] = useState<Status | null>(null);
  const [marching, setMarching] = useState(false);
  const street = useRef<HTMLDivElement>(null);

  // The sign: the status now, again each minute. Nothing is shown until the client has the time, so server and client
  // agree on first paint.
  useEffect(() => {
    const tick = () => setStatus(statusAt(new Date()));
    tick();
    const id = window.setInterval(tick, 60_000);
    return () => window.clearInterval(id);
  }, []);

  // The arrows march while the diagram is on screen and the tab is visible, for twelve seconds, then rest.
  useEffect(() => {
    const el = street.current;
    if (!el || prefersReducedMotion() || typeof IntersectionObserver === 'undefined') return;
    let visible = false;
    let stop = 0;
    const set = () => {
      window.clearTimeout(stop);
      const on = visible && !document.hidden;
      setMarching(on);
      if (on) stop = window.setTimeout(() => setMarching(false), 12_000);
    };
    const io = new IntersectionObserver((e) => {
      visible = e[0]?.isIntersecting ?? false;
      set();
    });
    io.observe(el);
    document.addEventListener('visibilitychange', set);
    return () => {
      io.disconnect();
      document.removeEventListener('visibilitychange', set);
      window.clearTimeout(stop);
    };
  }, []);

  const dayName = (d: Ymd) => lf.date(new Date(Date.UTC(d.y, d.m - 1, d.d, 12)), { weekday: 'long', timeZone: 'UTC' });
  const sign = signText(status, t, dayName);
  const lit = status?.kind === 'doors' || status?.kind === 'seating';
  const facts: [string, string][] = [
    [
      t('visit.taxi', { defaultValue: 'From Centralstationen' }),
      t('visit.taxiValue', { defaultValue: 'About 14 minutes by taxi' }),
    ],
    [
      t('visit.parking', { defaultValue: 'Parking' }),
      t('visit.parkingValue', { defaultValue: 'Four spaces on the apron, first come' }),
    ],
    [t('visit.phone', { defaultValue: 'Telephone' }), '+46 31 18 14 63'],
  ];
  const addressLine = t('site.footer.street', { defaultValue: 'Verkstadsgatan 4, 417 07 Göteborg, Sverige' });

  return (
    <div className="rp-page rp-site rp-p-visit rv">
      <div className="rv-board">
        <section className="rv-sign" aria-label={t('visit.signLabel', { defaultValue: 'Are we open' })}>
          <p className="rv-sign-k">
            <span className="rv-lamp" data-lit={lit ? 'true' : 'false'} aria-hidden="true" />
            {t('visit.signKicker', { defaultValue: 'The sign' })}
          </p>
          <p className="rv-sign-main" role="status" dir="auto">
            {sign.main}
          </p>
          <p className="rv-sign-sub" dir="auto">
            {sign.sub}
          </p>
        </section>

        <section className="rv-hours rp-card" aria-labelledby="rv-hours-h">
          <h2 id="rv-hours-h" className="rv-k">
            {t('visit.doors', { defaultValue: 'Doors open' })}
          </h2>
          <p className="rv-hours-t" dir="ltr">
            <bdi>17:15</bdi>
            <span className="rv-sr"> / </span>
            <bdi>20:30</bdi>
          </p>
          <p className="rv-hours-s">{t('visit.doorsDays', { defaultValue: 'Wednesday to Saturday' })}</p>
        </section>

        <header className="rv-head rp-card">
          <p className="rv-k">{t('visit.kicker', { defaultValue: 'Visit' })}</p>
          <BigAddress text={t('visit.addressBig', { defaultValue: 'Verkstadsgatan 4' })} />
          <p className="rv-town" dir="auto">
            {addressLine.replace(/^[^,]+,\s*/, '')}
          </p>
          <p className="rv-title">
            {t('visit.title', { defaultValue: 'Verkstadsgatan 4. The door by the weighbridge.' })}
          </p>
          <p className="rv-lede">
            {t('visit.lede', {
              defaultValue:
                'A low brick hall with a corrugated roof and no sign larger than a dinner plate. If you can see a lorry scale set into the pavement, you are here.',
            })}
          </p>
        </header>

        <section className="rv-map" aria-labelledby="rv-map-h">
          <h2 id="rv-map-h" className="rv-k">
            {t('visit.findTitle', { defaultValue: 'Getting here' })}
          </h2>
          <div className="rv-map-fig" ref={street}>
            <Street marching={marching} />
          </div>
          <p className="rv-cap">
            {t('visit.routeCaption', {
              defaultValue:
                'Turn in from the side street, keep to the apron side of Verkstadsgatan, and the door is at the weighbridge. The block, not to scale; north is up.',
            })}
          </p>
        </section>

        <dl className="rv-facts">
          {facts.map(([k, v], i) => (
            <div key={k} className={i % 2 ? 'rv-fact rp-card' : 'rv-fact'}>
              <dt>{k}</dt>
              <dd dir="auto">{v}</dd>
            </div>
          ))}
        </dl>

        <section className="rv-p rv-p-access rp-card" aria-labelledby="rv-access">
          <Pictogram kind="access" />
          <h2 id="rv-access" className="rv-ph">
            {t('visit.accessTitle', { defaultValue: 'Access' })}
          </h2>
          <p>
            {t('visit.accessBody', {
              defaultValue:
                'Step-free from the street across the weighbridge, a level concrete floor throughout, and an accessible toilet off the hall. Chairs without arms and a lower table can be set; say so when you book.',
            })}
          </p>
        </section>
        <section className="rv-p rv-p-coat" aria-labelledby="rv-coat">
          <Pictogram kind="coat" />
          <h2 id="rv-coat" className="rv-ph">
            {t('visit.dressTitle', { defaultValue: 'What to wear' })}
          </h2>
          <p>
            {t('visit.dressBody', {
              defaultValue:
                'Whatever you like. The hall is kept at nineteen degrees and the tables are steel, so bring a layer; coats are taken at the door.',
            })}
          </p>
        </section>
        <section className="rv-p rv-p-lamp" aria-labelledby="rv-lamp">
          <Pictogram kind="lamp" />
          <h2 id="rv-lamp" className="rv-ph">
            {t('visit.lightTitle', { defaultValue: 'The light' })}
          </h2>
          <p>
            {t('visit.lightBody', {
              defaultValue:
                'It is dark in here on purpose: nine per cent and a candle. If you need more light to read or to eat, ask for a lamp; we keep two, and nobody minds.',
            })}
          </p>
        </section>
        <section className="rv-p rv-p-cal rp-card" aria-labelledby="rv-cal">
          <Pictogram kind="calendar" />
          <h2 id="rv-cal" className="rv-ph">
            {t('visit.closedTitle', { defaultValue: 'When we are closed' })}
          </h2>
          <p>
            {t('visit.closedBody', {
              defaultValue:
                'Sundays to Tuesdays (Tuesdays are for private dining), all of July, the week of midsummer, and from 22 December to 7 January.',
            })}
          </p>
        </section>

        <footer className="rv-close">
          <p className="rv-close-l">
            {t('visit.closingLine', { defaultValue: 'Doors at quarter past five. The bath is already cold.' })}
          </p>
          <RrLink to="/rebar-rutabaga/reservations" className="rp-btn rp-btn-solid">
            {t('site.closing.reserve', { defaultValue: 'Take a table' })}
          </RrLink>
        </footer>
      </div>
    </div>
  );
}
