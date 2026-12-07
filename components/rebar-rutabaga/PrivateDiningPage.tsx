/**
 * Private dining: the long table laid place by place (a pinned scene: chargers,
 * glasses and candles arrive down the table as you scroll), the two ways to
 * have a room to yourselves, and how to ask for one.
 */
import { useTranslation } from 'react-i18next';
import { MENU_PRICE_SEK } from '@/lib/rebar-rutabaga/prices';
import { Frame } from './ornament';
import { ClosingBand, PageHead, SectionHead, useKronor } from './shared';
import { usePinnedScene } from './motion/useGsapScope';

const PLACES = Array.from({ length: 10 }, (_, i) => 80 + i * 104);

function LongTable() {
  return (
    <svg className="rr-table-svg" viewBox="0 0 1200 300" aria-hidden="true" focusable="false">
      <path d="M30 160H1170L1140 200H60Z" fill="url(#rr-wood)" stroke="url(#rr-gilt)" strokeWidth="1.4" />
      <path d="M90 200V290M1110 200V290" stroke="url(#rr-gilt)" strokeWidth="2" />
      {PLACES.map((x, i) => (
        <g key={x} className="rr-place">
          <ellipse cx={x} cy="172" rx="34" ry="8" fill="url(#rr-pewter)" />
          <ellipse cx={x} cy="170" rx="24" ry="5" fill="none" stroke="url(#rr-pewter-rim)" />
          <path d={`M${x + 34} 168V146C${x + 30} 132 ${x + 30} 122 ${x + 38} 118C${x + 46} 122 ${x + 46} 132 ${x + 42} 146V168`} fill="rgba(206,224,170,0.1)" stroke="rgba(230,240,210,0.5)" />
          {i % 2 === 0 ? (
            <g className="rr-place-candle">
              <rect x={x + 48} y="120" width="6" height="40" fill="#efe3c4" />
              <circle cx={x + 51} cy="112" r="16" fill="url(#rr-glow)" />
              <path d={`M${x + 51} 104C${x + 54} 110 ${x + 55} 113 ${x + 53} 117C${x + 52} 119 ${x + 50} 119 ${x + 49} 117C${x + 47} 113 ${x + 48} 110 ${x + 51} 104Z`} fill="url(#rr-flame)" />
            </g>
          ) : null}
        </g>
      ))}
    </svg>
  );
}

function Laying() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const ref = usePinnedScene<HTMLElement>((tl, root) => {
    tl.fromTo(root.querySelectorAll('.rr-place'), { opacity: 0, y: -30 }, { opacity: 1, y: 0, duration: 0.3, stagger: 0.07, ease: 'power2.out' }, 0).fromTo(
      root.querySelectorAll('.rr-place-candle'),
      { opacity: 0 },
      { opacity: 1, duration: 0.2, stagger: 0.08 },
      0.5,
    );
  }, '+=110%');
  return (
    <section className="rr-section" ref={ref} aria-labelledby="rr-laying" style={{ minHeight: '100svh', display: 'grid', alignContent: 'center' }}>
      <div className="rr-wrap">
        <SectionHead
          id="rr-laying"
          kicker={t('private.layKicker', { defaultValue: 'The pattern shop' })}
          title={t('private.layTitle', { defaultValue: 'One table, ten chargers, five candles.' })}
          lede={t('private.layLede', {
            defaultValue: 'The table is a single plate of blackened steel 5.4 metres long, cut from stock the foundry left behind. It is laid for exactly the number you book, never more.',
          })}
        />
        <Frame>
          <LongTable />
        </Frame>
      </div>
    </section>
  );
}

export function PrivateDiningPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const options = [
    {
      id: 'patterns',
      title: t('private.optPatterns', { defaultValue: 'The pattern shop' }),
      body: t('private.optPatternsBody', {
        defaultValue: 'A room of your own off the hall, among the foundry’s 212 bending templates, with its own door to the bath. Either seating, Wednesday to Saturday.',
      }),
      facts: [
        [t('private.guests', { defaultValue: 'Guests' }), t('private.patternsGuests', { defaultValue: '6 to 10' })],
        [t('private.price', { defaultValue: 'Price' }), t('private.patternsPrice', { defaultValue: '{{price}} a guest, no room fee', price: kr(MENU_PRICE_SEK) })],
        [t('private.when', { defaultValue: 'When' }), t('private.patternsWhen', { defaultValue: 'Wed–Sat, 17:30 or 20:45' })],
      ],
    },
    {
      id: 'hall',
      title: t('private.optHall', { defaultValue: 'The whole hall' }),
      body: t('private.optHallBody', {
        defaultValue: 'On Tuesdays the room is otherwise dark. Take all twenty-two chairs, one seating from 19:00, with the menu and the pairing the same as on every other night.',
      }),
      facts: [
        [t('private.guests', { defaultValue: 'Guests' }), t('private.hallGuests', { defaultValue: '14 to 22' })],
        [t('private.price', { defaultValue: 'Price' }), t('private.hallPrice', { defaultValue: '{{price}} a guest, minimum fourteen', price: kr(MENU_PRICE_SEK) })],
        [t('private.when', { defaultValue: 'When' }), t('private.hallWhen', { defaultValue: 'Tuesdays, from 19:00' })],
      ],
    },
  ];
  const steps = [
    t('private.step1', { defaultValue: 'Write to bord@rebarochrutabaga.se with a date, the number of guests and any allergies. Eight weeks’ notice is usual; less sometimes works.' }),
    t('private.step2', { defaultValue: 'We answer within two working days with the date held for a week.' }),
    t('private.step3', { defaultValue: 'A deposit of 500 kronor a guest confirms it, refundable up to fourteen days before.' }),
    t('private.step4', { defaultValue: 'Ten days before, we ask for the final number and the allergies again. The kitchen plans the bath from that list.' }),
  ];
  return (
    <>
      <PageHead
        kicker={t('private.kicker', { defaultValue: 'Private dining' })}
        title={t('private.title', { defaultValue: 'A room to yourselves.' })}
        lede={t('private.lede', {
          defaultValue: 'The same nine courses, the same bath, the same candle, with the door closed. Ten in the pattern shop on any service night, or twenty-two in the hall on a Tuesday.',
        })}
      />
      <Laying />
      <section className="rr-section" aria-labelledby="rr-options">
        <div className="rr-wrap">
          <SectionHead id="rr-options" kicker={t('private.optKicker', { defaultValue: 'Two ways' })} title={t('private.optTitle', { defaultValue: 'Choose the room.' })} />
          <div className="rr-grid rr-grid-2">
            {options.map((o) => (
              <Frame key={o.id} className="rr-panel" as="article">
                <h3 className="rr-heading">{o.title}</h3>
                <p className="rr-body">{o.body}</p>
                <dl className="rr-facts">
                  {o.facts.map(([k, v]) => (
                    <div key={k}>
                      <dt>{k}</dt>
                      <dd>{v}</dd>
                    </div>
                  ))}
                </dl>
              </Frame>
            ))}
          </div>
        </div>
      </section>
      <section className="rr-section rr-section-tight" aria-labelledby="rr-ask">
        <div className="rr-wrap rr-split">
          <SectionHead id="rr-ask" kicker={t('private.askKicker', { defaultValue: 'How to ask' })} title={t('private.askTitle', { defaultValue: 'Four steps, by email.' })} />
          <ol className="rr-steps">
            {steps.map((s, i) => (
              <li key={i} className="rr-step" data-rr-rise="">
                <span className="rr-step-n" aria-hidden="true">
                  {['I', 'II', 'III', 'IV'][i]}
                </span>
                <p className="rr-body">{s}</p>
              </li>
            ))}
          </ol>
        </div>
      </section>
      <ClosingBand line={t('private.closingLine', { defaultValue: 'Tell us the date. We will lay the table.' })}>
        <a href="mailto:bord@rebarochrutabaga.se" className="rr-btn rr-btn-gilt">
          {t('private.write', { defaultValue: 'Write to the house' })}
        </a>
      </ClosingBand>
    </>
  );
}
