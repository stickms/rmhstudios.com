/**
 * Visit: an engraved plan of the block that draws itself in, then everything a
 * guest asks before arriving (doors, getting here, access, what to wear) and
 * when the house is closed.
 */
import { useTranslation } from 'react-i18next';
import { Frame } from './ornament';
import { ClosingBand, PageHead, SectionHead } from './shared';

function Plan() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <svg className="rr-plan-svg" viewBox="0 0 800 520" role="img" aria-label={t('visit.planAlt', { defaultValue: 'Plan of the block: the foundry hall on Verkstadsgatan, the weighbridge apron and entrance on the street side, four parking spaces on the apron, the pattern shop at the north end.' })} data-rr-draw="">
      <g fill="none" stroke="url(#rr-gilt)" strokeLinecap="round" strokeLinejoin="round">
        {/* streets */}
        <path d="M0 420H800M0 470H800" strokeWidth="1.2" pathLength={1} />
        <path d="M640 0V420M690 0V420" strokeWidth="1.2" pathLength={1} />
        {/* the hall */}
        <path d="M120 120H560V330H120Z" strokeWidth="2.4" pathLength={1} />
        <path d="M120 150H560M120 300H560" strokeWidth="0.8" opacity="0.6" pathLength={1} />
        {/* pattern shop */}
        <path d="M120 60H300V120H120Z" strokeWidth="1.6" pathLength={1} />
        {/* weighbridge apron and the entrance */}
        <path d="M240 330V410H440V330" strokeWidth="1.4" pathLength={1} />
        <path d="M290 350H390V395H290Z" strokeWidth="1" pathLength={1} />
        <path d="M340 450V418M330 428L340 418L350 428" strokeWidth="1.6" pathLength={1} />
        {/* parking */}
        <path d="M450 345V405M480 345V405M510 345V405M540 345V405M570 345V405" strokeWidth="0.8" pathLength={1} />
      </g>
      <g fill="var(--rr-linen-soft)" fontSize="16" fontStyle="italic">
        <text x="340" y="232" textAnchor="middle" fill="var(--rr-linen)" fontSize="22">
          {t('visit.planHall', { defaultValue: 'Foundry hall' })}
        </text>
        <text x="210" y="96" textAnchor="middle">
          {t('visit.planPatterns', { defaultValue: 'Pattern shop' })}
        </text>
        <text x="340" y="378" textAnchor="middle">
          {t('visit.planBridge', { defaultValue: 'Weighbridge' })}
        </text>
        <text x="510" y="336" textAnchor="middle" fontSize="13">
          P
        </text>
        <text x="400" y="452">
          Verkstadsgatan
        </text>
        <text x="665" y="200" textAnchor="middle" transform="rotate(-90 665 200)">
          {t('visit.planCross', { defaultValue: 'side street' })}
        </text>
      </g>
      <circle cx="340" cy="418" r="5" fill="var(--rr-lemon)" />
    </svg>
  );
}

export function VisitPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const facts = [
    [t('visit.address', { defaultValue: 'Address' }), t('site.footer.street', { defaultValue: 'Verkstadsgatan 4, 417 07 Göteborg, Sverige' })],
    [t('visit.doors', { defaultValue: 'Doors open' }), t('visit.doorsValue', { defaultValue: '17:15 and 20:30, Wednesday to Saturday' })],
    [t('visit.taxi', { defaultValue: 'From Centralstationen' }), t('visit.taxiValue', { defaultValue: 'About 14 minutes by taxi' })],
    [t('visit.parking', { defaultValue: 'Parking' }), t('visit.parkingValue', { defaultValue: 'Four spaces on the apron, first come' })],
    [t('visit.phone', { defaultValue: 'Telephone' }), '+46 31 18 14 63'],
  ] as const;
  const notes = [
    {
      title: t('visit.accessTitle', { defaultValue: 'Access' }),
      body: t('visit.accessBody', {
        defaultValue: 'Step-free from the street across the weighbridge, a level concrete floor throughout, and an accessible toilet off the hall. Chairs without arms and a lower table can be set; say so when you book.',
      }),
    },
    {
      title: t('visit.dressTitle', { defaultValue: 'What to wear' }),
      body: t('visit.dressBody', {
        defaultValue: 'Whatever you like. The hall is kept at nineteen degrees and the tables are steel, so bring a layer; coats are taken at the door.',
      }),
    },
    {
      title: t('visit.lightTitle', { defaultValue: 'The light' }),
      body: t('visit.lightBody', {
        defaultValue: 'It is dark in here on purpose: nine per cent and a candle. If you need more light to read or to eat, ask for a lamp; we keep two, and nobody minds.',
      }),
    },
    {
      title: t('visit.closedTitle', { defaultValue: 'When we are closed' }),
      body: t('visit.closedBody', {
        defaultValue: 'Sundays to Tuesdays (Tuesdays are for private dining), all of July, the week of midsummer, and from 22 December to 7 January.',
      }),
    },
  ];
  return (
    <>
      <PageHead
        kicker={t('visit.kicker', { defaultValue: 'Visit' })}
        title={t('visit.title', { defaultValue: 'Verkstadsgatan 4. The door by the weighbridge.' })}
        lede={t('visit.lede', {
          defaultValue: 'A low brick hall with a corrugated roof and no sign larger than a dinner plate. If you can see a lorry scale set into the pavement, you are here.',
        })}
      />
      <section className="rr-section rr-section-tight" aria-labelledby="rr-plan">
        <div className="rr-wrap rr-split rr-split-flip">
          <Frame as="figure" className="rr-plate">
            <Plan />
            <figcaption>{t('visit.planCaption', { defaultValue: 'The block, not to scale. North is up.' })}</figcaption>
          </Frame>
          <div>
            <SectionHead id="rr-plan" kicker={t('visit.findKicker', { defaultValue: 'Finding us' })} title={t('visit.findTitle', { defaultValue: 'Getting here' })} />
            <dl className="rr-facts">
              {facts.map(([k, v]) => (
                <div key={k}>
                  <dt>{k}</dt>
                  <dd>{v}</dd>
                </div>
              ))}
            </dl>
          </div>
        </div>
      </section>
      <section className="rr-section" aria-labelledby="rr-notes">
        <div className="rr-wrap">
          <SectionHead id="rr-notes" kicker={t('visit.notesKicker', { defaultValue: 'Before you come' })} title={t('visit.notesTitle', { defaultValue: 'What the room asks of you, and what it offers.' })} />
          <div className="rr-grid rr-grid-2">
            {notes.map((n) => (
              <div key={n.title} className="rr-panel" data-rr-rise="" style={{ borderBlockStart: '1px solid var(--rr-gilt-deep)', paddingBlockStart: 18 }}>
                <h3 className="rr-heading">{n.title}</h3>
                <p className="rr-body">{n.body}</p>
              </div>
            ))}
          </div>
        </div>
      </section>
      <ClosingBand line={t('visit.closingLine', { defaultValue: 'Doors at quarter past five. The bath is already cold.' })} />
    </>
  );
}
