/**
 * The house: the foundry hall drawn as an engraved section that changes trade
 * as you scroll (a pinned scene: the rebar cages leave, the steel tables and
 * the twenty-four bulbs arrive), the building's dates, and what was kept.
 */
import { useTranslation } from 'react-i18next';
import { Frame, Rosette } from './ornament';
import { ClosingBand, PageHead, SectionHead } from './shared';
import { usePinnedScene } from './motion/useGsapScope';

const COLUMNS = [80, 260, 440, 620, 800, 980, 1160];
const CAGES = [140, 200, 320, 380, 500, 560, 680, 740, 860, 920, 1040, 1100];
const TABLES = [150, 330, 510, 690, 870, 1050];
const BULBS = Array.from({ length: 24 }, (_, i) => 70 + i * 46.5);

/** The hall in section: trusses, crane rail, columns; then the cages give way to tables under the bulbs. */
function HallSection() {
  return (
    <svg className="rr-plate-svg" viewBox="0 0 1240 520" aria-hidden="true" focusable="false">
      <g fill="none" stroke="url(#rr-gilt)" strokeLinecap="round">
        {/* roof trusses */}
        <path d="M20 150L620 40L1220 150" strokeWidth="2" />
        <path d="M20 150H1220" strokeWidth="1.4" />
        {COLUMNS.slice(0, -1).map((x, i) => (
          <path key={x} d={`M${x} 150L${(x + COLUMNS[i + 1]!) / 2} ${150 - (110 * (1 - Math.abs((x + 90) - 620) / 600))}`} strokeWidth="0.8" opacity="0.7" />
        ))}
        {/* columns and crane rail at 6.2 m */}
        {COLUMNS.map((x) => (
          <path key={x} d={`M${x} 150V470`} strokeWidth="1.6" />
        ))}
        <path d="M20 214H1220" strokeWidth="2.4" />
        <path d="M20 222H1220" strokeWidth="0.8" opacity="0.6" />
        {/* floor slab */}
        <path d="M0 470H1240" strokeWidth="2.2" />
        <path d="M0 482H1240" strokeWidth="0.8" opacity="0.5" />
      </g>
      {/* then: rebar cages on the floor, a hook on the crane */}
      <g className="rr-hall-then" stroke="#a9afb1" strokeWidth="1.2" fill="none">
        {CAGES.map((x) => (
          <g key={x}>
            <rect x={x - 18} y="380" width="36" height="90" />
            <path d={`M${x - 18} 410H${x + 18}M${x - 18} 440H${x + 18}M${x} 380V470`} />
          </g>
        ))}
        <path d="M620 222V300M608 300C608 316 632 316 632 300" strokeWidth="2" />
      </g>
      {/* now: steel tables, chairs, and twenty-four bulbs at nine per cent */}
      <g className="rr-hall-now">
        {BULBS.map((x) => (
          <g key={x}>
            <path d={`M${x} 150V262`} stroke="#5b4630" strokeWidth="0.8" />
            <circle className="rr-hall-bulb" cx={x} cy="268" r="6" fill="#ffcf7a" />
            <circle cx={x} cy="268" r="22" fill="url(#rr-glow)" />
          </g>
        ))}
        {TABLES.map((x) => (
          <g key={x} stroke="url(#rr-gilt)" fill="none" strokeWidth="1.6">
            <path d={`M${x - 52} 420H${x + 52}M${x - 44} 420V470M${x + 44} 420V470`} />
            <path d={`M${x - 74} 470V436H${x - 60}M${x + 74} 470V436H${x + 60}`} strokeWidth="1" opacity="0.8" />
            <circle cx={x} cy="410" r="5" fill="url(#rr-flame)" stroke="none" />
          </g>
        ))}
      </g>
    </svg>
  );
}

function Engraving() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const ref = usePinnedScene<HTMLElement>((tl, root) => {
    const q = (s: string) => root.querySelectorAll(s);
    tl.fromTo(q('.rr-hall-then'), { opacity: 1 }, { opacity: 0, duration: 0.4 }, 0.1)
      .fromTo(q('.rr-hall-now'), { opacity: 0 }, { opacity: 1, duration: 0.4 }, 0.35)
      .fromTo(q('.rr-hall-bulb'), { opacity: 0.1 }, { opacity: 1, duration: 0.25, stagger: 0.01 }, 0.5)
      .fromTo(q('.rr-engrave-then'), { opacity: 1 }, { opacity: 0.25, duration: 0.3 }, 0.2)
      .fromTo(q('.rr-engrave-now'), { opacity: 0.25 }, { opacity: 1, duration: 0.3 }, 0.45);
  }, '+=120%');
  return (
    <section className="rr-section" ref={ref} aria-labelledby="rr-engrave" style={{ minHeight: '100svh', display: 'grid', alignContent: 'center' }}>
      <div className="rr-wrap">
        <SectionHead
          id="rr-engrave"
          kicker={t('house.engraveKicker', { defaultValue: 'Section A–A, foundry hall' })}
          title={t('house.engraveTitle', { defaultValue: 'Same roof. Different trade.' })}
        />
        <Frame as="figure" className="rr-plate">
          <HallSection />
          <figcaption className="rr-split rr-split-even" style={{ marginBlockStart: 22 }}>
            <p className="rr-body rr-engrave-then">
              {t('house.then', {
                defaultValue: '1963–1998: rebar cut, bent and tied into cages on the slab, lifted by the overhead crane onto lorries at the weighbridge. Up to forty tonnes of steel a day.',
              })}
            </p>
            <p className="rr-body rr-engrave-now">
              {t('house.now', {
                defaultValue: 'Since 2021: six blackened-steel tables of twelve-millimetre plate, twenty-two chairs of steam-bent ash, twenty-four bulbs and the crane rail, which carries nothing.',
              })}
            </p>
          </figcaption>
        </Frame>
      </div>
    </section>
  );
}

function Timeline() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const items = [
    ['1963', t('house.tl1963', { defaultValue: 'Göteborgs Armeringsverkstad pours the slab on Verkstadsgatan and hangs a ten-tonne crane on a rail 6.2 metres up.' })],
    ['1971', t('house.tl1971', { defaultValue: 'The busiest year: cages for the estates going up north of the river, two shifts, sixty men.' })],
    ['1998', t('house.tl1998', { defaultValue: 'The last cage leaves on a Friday. The hall stands empty for twenty-one years with the bending templates still on the wall.' })],
    ['2019', t('house.tl2019', { defaultValue: 'The kitchen takes the lease and spends fourteen months taking things out: paint, a mezzanine, a dropped ceiling, a carpet somebody laid in 2004.' })],
    ['2021', t('house.tl2021', { defaultValue: 'Opening night: nine courses, all of them spheres, for twenty-two people. The first rutabaga had been in salt since the lease was signed.' })],
    ['2023', t('house.tl2023', { defaultValue: 'The first star. The inspector’s only note was about the chairs.' })],
    ['2025', t('house.tl2025', { defaultValue: 'The second star. The chairs were not changed.' })],
  ] as const;
  return (
    <section className="rr-section" aria-labelledby="rr-timeline">
      <div className="rr-wrap rr-split">
        <div className="rr-sticky">
          <SectionHead
            id="rr-timeline"
            kicker={t('house.tlKicker', { defaultValue: 'Dates' })}
            title={t('house.tlTitle', { defaultValue: 'Sixty-three years on one slab.' })}
            lede={t('house.tlLede', { defaultValue: 'The floor you walk on was poured the year the foundry opened. Everything else has come and gone around it.' })}
          />
          <Rosette />
        </div>
        <ol className="rr-timeline">
          {items.map(([year, text]) => (
            <li key={year} className="rr-tl-item" data-rr-rise="">
              <span className="rr-tl-year">{year}</span>
              <p className="rr-body">{text}</p>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}

function Kept() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kept = [
    {
      title: t('house.keptFloor', { defaultValue: 'The slab' }),
      body: t('house.keptFloorBody', { defaultValue: 'Board-formed, patched where the cages stood, never polished. The last course is made to look like it.' }),
    },
    {
      title: t('house.keptRail', { defaultValue: 'The crane rail' }),
      body: t('house.keptRailBody', { defaultValue: 'Load-tested in 2020 and certified for ten tonnes. It carries the light cables and nothing else.' }),
    },
    {
      title: t('house.keptBridge', { defaultValue: 'The weighbridge' }),
      body: t('house.keptBridgeBody', { defaultValue: 'Still calibrated, still in the entrance. Every guest crosses it. We covered the display.' }),
    },
    {
      title: t('house.keptTemplates', { defaultValue: 'The templates' }),
      body: t('house.keptTemplatesBody', { defaultValue: 'Two hundred and twelve plywood bending patterns, one for every shape of bar the foundry made, hung in the private room.' }),
    },
  ];
  return (
    <section className="rr-section" aria-labelledby="rr-kept">
      <div className="rr-wrap">
        <SectionHead
          id="rr-kept"
          kicker={t('house.keptKicker', { defaultValue: 'Kept, not restored' })}
          title={t('house.keptTitle', { defaultValue: 'Nothing distressed, nothing pretending.' })}
        />
        <div className="rr-grid rr-grid-2">
          {kept.map((k) => (
            <Frame key={k.title} className="rr-panel">
              <h3 className="rr-heading">{k.title}</h3>
              <p className="rr-body">{k.body}</p>
            </Frame>
          ))}
        </div>
      </div>
    </section>
  );
}

export function HousePage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <>
      <PageHead
        kicker={t('house.kicker', { defaultValue: 'The house' })}
        title={t('house.title', { defaultValue: 'A foundry that kept its floor.' })}
        lede={t('house.lede', {
          defaultValue:
            'For thirty-five years the hall on Verkstadsgatan cut and bent reinforcing bar. It closed in 1998, stood empty for twenty-one years, and reopened in 2021 as a dining room for twenty-two, with the crane rail still overhead.',
        })}
      />
      <Engraving />
      <Timeline />
      <Kept />
      <ClosingBand line={t('house.closingLine', { defaultValue: 'Cross the weighbridge. Nobody will read the number.' })} />
    </>
  );
}
