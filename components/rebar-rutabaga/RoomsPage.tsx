/**
 * The rooms, walked in the order a guest meets them (a pinned scene on wide
 * screens: the page holds and the four rooms change in place, each framed as an
 * engraved plate), then the foundry hall's materials schedule as a real table.
 */
import { useTranslation } from 'react-i18next';
import type { ReactNode } from 'react';
import { materialText } from './copy';
import { Frame } from './ornament';
import { r1 } from './ornament-math';
import { ClosingBand, PageHead, RrLink, SectionHead } from './shared';
import { useGsapScope } from './motion/useGsapScope';
import { PIN_QUERY } from './motion/prefers';
import { NightFlight } from './fx';

/** The drawing references, in schedule order. The words are in `copy.ts`. */
const MATERIAL_REFS = ['M-01', 'M-02', 'M-03', 'M-04', 'M-05', 'M-06', 'M-07', 'M-08', 'M-09'] as const;

const G = { fill: 'none', stroke: 'url(#rr-gilt)', strokeLinecap: 'round' as const, strokeLinejoin: 'round' as const };

function PlateWeighbridge() {
  return (
    <svg className="rr-plate-svg" viewBox="0 0 600 400" aria-hidden="true" focusable="false">
      <g {...G} strokeWidth="1.6">
        <path d="M40 300H560M60 300L80 330H520L540 300" />
        <path d="M100 300V292H500V300" strokeWidth="1" />
        <circle cx="470" cy="150" r="70" />
        <circle cx="470" cy="150" r="58" strokeWidth="0.8" />
        <path d="M470 150L500 104" strokeWidth="2.2" />
        <path d="M470 220V292" />
        {Array.from({ length: 11 }, (_, i) => {
          const a = Math.PI * (0.8 + (i / 10) * 1.4);
          return <path key={i} d={`M${r1(470 + 50 * Math.cos(a))} ${r1(150 + 50 * Math.sin(a))}L${r1(470 + 58 * Math.cos(a))} ${r1(150 + 58 * Math.sin(a))}`} strokeWidth="1" />;
        })}
        <path d="M120 120H330V260H120Z" strokeWidth="1" />
        <path d="M160 260V180C160 160 290 160 290 180V260" strokeWidth="0.8" opacity="0.7" />
      </g>
      <rect x="436" y="128" width="68" height="40" fill="#14100c" stroke="url(#rr-gilt)" />
    </svg>
  );
}

function PlateHall() {
  return (
    <svg className="rr-plate-svg" viewBox="0 0 600 400" aria-hidden="true" focusable="false">
      <g {...G} strokeWidth="1.4">
        <path d="M20 90L300 30L580 90H20Z" />
        <path d="M20 130H580" strokeWidth="2" />
        <path d="M0 350H600" strokeWidth="2" />
        {[60, 220, 380, 540].map((x) => (
          <path key={x} d={`M${x} 90V350`} />
        ))}
      </g>
      {Array.from({ length: 12 }, (_, i) => 50 + i * 45).map((x) => (
        <g key={x}>
          <path d={`M${x} 90V180`} stroke="#5b4630" strokeWidth="0.8" />
          <circle cx={x} cy="186" r="4" fill="#ffcf7a" />
          <circle cx={x} cy="186" r="16" fill="url(#rr-glow)" />
        </g>
      ))}
      {[140, 300, 460].map((x) => (
        <g key={x} {...G} strokeWidth="1.6">
          <path d={`M${x - 50} 300H${x + 50}M${x - 42} 300V350M${x + 42} 300V350`} />
          <circle cx={x} cy="292" r="4" fill="url(#rr-flame)" stroke="none" />
        </g>
      ))}
    </svg>
  );
}

function PlateBath() {
  return (
    <svg className="rr-plate-svg" viewBox="0 0 600 400" aria-hidden="true" focusable="false">
      <g {...G} strokeWidth="1.4">
        <path d="M60 330H540" strokeWidth="2" />
        <path d="M90 330V170H510V330" />
      </g>
      <path d="M100 200H500V320H100Z" fill="rgba(120,170,190,0.18)" stroke="rgba(220,240,250,0.5)" />
      <path d="M100 200H500" stroke="rgba(220,240,250,0.7)" />
      {[[180, 260, 'rutabaga'], [260, 280, 'oyster'], [340, 250, 'cloudberry'], [420, 275, 'marrow']].map(([x, y, c]) => (
        <g key={c as string} style={{ ['--pearl' as string]: `var(--rebar-pearl-${c as string})` }}>
          <circle cx={x as number} cy={y as number} r="16" className="rr-pearl-body" />
          <circle cx={x as number} cy={y as number} r="16" fill="url(#rr-sheen)" />
        </g>
      ))}
      <text x="300" y="150" textAnchor="middle" fill="var(--rr-linen-soft)" fontSize="22" fontStyle="italic">
        CaCl₂ 0.5 % · 4 °C
      </text>
    </svg>
  );
}

function PlatePatterns() {
  const shapes = ['M0 0H60V40', 'M0 40V0H50L70 20', 'M0 0C30 0 30 40 60 40', 'M0 20H20V0H40V20H60', 'M0 40L30 0L60 40', 'M0 0V40H60V0'];
  return (
    <svg className="rr-plate-svg" viewBox="0 0 600 400" aria-hidden="true" focusable="false">
      <g {...G} strokeWidth="3">
        {shapes.map((d, i) => (
          <path key={i} d={d} transform={`translate(${70 + (i % 3) * 170} ${50 + Math.floor(i / 3) * 90})`} />
        ))}
      </g>
      <g {...G} strokeWidth="1.6">
        <path d="M60 300H540M80 300V350M520 300V350M0 350H600" />
        {[110, 190, 270, 350, 430, 510].map((x) => (
          <circle key={x} cx={x} cy="290" r="3.5" fill="url(#rr-flame)" stroke="none" />
        ))}
      </g>
    </svg>
  );
}

interface Room {
  id: string;
  plate: ReactNode;
  title: string;
  body: string;
  meta: string[];
}

function Rooms() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const rooms: Room[] = [
    {
      id: 'weighbridge',
      plate: <PlateWeighbridge />,
      title: t('rooms.bridgeTitle', { defaultValue: 'The weighbridge' }),
      body: t('rooms.bridgeBody', {
        defaultValue:
          'You come in where the lorries did, across a twenty-tonne platform scale that still reads to ten kilograms. Coats are taken here, and a glass of cold birch sap is poured while the table is finished. Fifteen minutes, standing; the bench along the wall is for anyone who would rather not.',
      }),
      meta: [t('rooms.bridgeMeta1', { defaultValue: '15 minutes' }), t('rooms.bridgeMeta2', { defaultValue: 'Step-free from the street' })],
    },
    {
      id: 'hall',
      plate: <PlateHall />,
      title: t('rooms.hallTitle', { defaultValue: 'The foundry hall' }),
      body: t('rooms.hallBody', {
        defaultValue:
          'Thirty-one metres by fourteen, under the original roof trusses and the crane rail. Six steel tables, twenty-two chairs, twenty-four bulbs at nine per cent, and one candle on each table, which is most of the light you will eat by. Felt baffles in the trusses mean you hear your own table and none of the others.',
      }),
      meta: [t('rooms.hallMeta1', { defaultValue: '22 covers' }), t('rooms.hallMeta2', { defaultValue: '31 × 14 m' })],
    },
    {
      id: 'bath',
      plate: <PlateBath />,
      title: t('rooms.bathTitle', { defaultValue: 'The bath' }),
      body: t('rooms.bathBody', {
        defaultValue:
          'Along the north wall, behind glass, the calcium bath is held at 4 °C and every course starts in it. The pass is beside it, 4.8 metres of heated stainless steel, and both can be seen from every chair. This was not the original plan; guests kept getting up to watch.',
      }),
      meta: [t('rooms.bathMeta1', { defaultValue: '4 °C' }), t('rooms.bathMeta2', { defaultValue: 'In view of every chair' })],
    },
    {
      id: 'patterns',
      plate: <PlatePatterns />,
      title: t('rooms.patternsTitle', { defaultValue: 'The pattern shop' }),
      body: t('rooms.patternsBody', {
        defaultValue:
          'The room where the foundry kept its bending templates, two hundred and twelve of them, still hung on the walls in the order they were last used. One steel table for up to ten, the same nine courses, its own candle and its own door to the bath.',
      }),
      meta: [t('rooms.patternsMeta1', { defaultValue: 'Up to 10 guests' }), t('rooms.patternsMeta2', { defaultValue: 'Private' })],
    },
  ];

  const ref = useGsapScope<HTMLDivElement>(({ gsap, root }) => {
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      root.dataset.pinned = 'true';
      const items = Array.from(root.querySelectorAll<HTMLElement>('.rr-room'));
      gsap.set(items.slice(1), { autoAlpha: 0 });
      const tl = gsap.timeline({
        defaults: { ease: 'none' },
        scrollTrigger: { trigger: root, start: 'top top', end: `+=${items.length * 80}%`, pin: true, scrub: 0.6, anticipatePin: 1 },
      });
      items.forEach((item, i) => {
        if (i === 0) return;
        const prev = items[i - 1]!;
        tl.to(prev, { autoAlpha: 0, y: -24, duration: 0.4 }, i - 0.5)
          .fromTo(item, { autoAlpha: 0, y: 24 }, { autoAlpha: 1, y: 0, duration: 0.4 }, i - 0.4)
          .fromTo(item.querySelector('.rr-frame'), { clipPath: 'inset(0 0 100% 0)' }, { clipPath: 'inset(0 0 0% 0)', duration: 0.5 }, i - 0.45);
      });
      tl.to({}, { duration: 0.3 });
      return () => {
        delete root.dataset.pinned;
      };
    });
    return () => mm.revert();
  });

  return (
    <section aria-labelledby="rr-rooms-title">
      <h2 id="rr-rooms-title" className="rr-skip-h">
        {t('rooms.listTitle', { defaultValue: 'The four rooms' })}
      </h2>
      <div className="rr-wrap rr-rooms" ref={ref}>
        {rooms.map((room, i) => (
          <article key={room.id} className="rr-room" aria-labelledby={`rr-room-${room.id}`}>
            <Frame as="figure" className="rr-plate">
              {room.plate}
            </Frame>
            <div>
              <p className="rr-label">{t('rooms.roomNo', { defaultValue: 'Room {{n}} of four', n: i + 1 })}</p>
              <h3 id={`rr-room-${room.id}`} className="rr-title" style={{ marginBlockStart: 10 }}>
                {room.title}
              </h3>
              <p className="rr-body" style={{ marginBlockStart: 16 }}>
                {room.body}
              </p>
              <p className="rr-room-meta">
                {room.meta.map((m) => (
                  <span key={m}>{m}</span>
                ))}
              </p>
              <div className="rr-room-dots" aria-hidden="true">
                {rooms.map((r, j) => (
                  <span key={r.id} data-on={j === i ? 'true' : 'false'} />
                ))}
              </div>
            </div>
          </article>
        ))}
      </div>
    </section>
  );
}

function Schedule() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rr-section" aria-labelledby="rr-room">
      <div className="rr-wrap rr-split">
        <div className="rr-sticky">
          <SectionHead
            id="rr-room"
            kicker={t('room.caption', { defaultValue: 'Materials schedule — foundry hall, rev. C' })}
            title={t('room.title', { defaultValue: 'The room, scheduled.' })}
            lede={t('room.lede', {
              defaultValue:
                'Everything in the hall was either here in 1963 or chosen to admit that it was not. Nothing is distressed and nothing pretends.',
            })}
          />
        </div>
        <div className="rr-table-wrap">
          <table className="rr-table">
            <caption className="rr-skip-h">{t('room.caption', { defaultValue: 'Materials schedule — foundry hall, rev. C' })}</caption>
            <thead>
              <tr>
                <th scope="col">{t('room.ref', { defaultValue: 'Ref' })}</th>
                <th scope="col">{t('room.element', { defaultValue: 'Element' })}</th>
                <th scope="col">{t('room.spec', { defaultValue: 'Specification' })}</th>
              </tr>
            </thead>
            <tbody>
              {MATERIAL_REFS.map((ref) => {
                const m = materialText(ref, t);
                return (
                  <tr key={ref}>
                    <td className="rr-cell-num">{ref}</td>
                    <td className="rr-cell-key">{m.element}</td>
                    <td>{m.spec}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </section>
  );
}

export function RoomsPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <>
      <PageHead
        kicker={t('rooms.kicker', { defaultValue: 'The rooms' })}
        title={t('rooms.title', { defaultValue: 'Four rooms, one candle each.' })}
        lede={t('rooms.lede', {
          defaultValue:
            'A weighbridge, a hall, a bath and a pattern shop: the order a lorry of steel once moved through the building, and the order you will.',
        })}
      />
      <Rooms />
      <NightFlight />
      <Schedule />
      <ClosingBand line={t('rooms.closingLine', { defaultValue: 'The pattern shop seats ten.' })}>
        <RrLink to="/rebar-rutabaga/private-dining" className="rr-btn rr-btn-gilt">
          {t('rooms.closingPrivate', { defaultValue: 'Private dining' })}
        </RrLink>
        <RrLink to="/rebar-rutabaga/reservations" className="rr-btn rr-btn-line">
          {t('site.closing.reserve', { defaultValue: 'Take a table' })}
        </RrLink>
      </ClosingBand>
    </>
  );
}
