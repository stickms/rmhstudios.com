/**
 * Private dining: the table from above. Tell it how many and it lays itself: a blackened steel table 5.4 m long with a charger, a
 * plate and a glass at every place and a candle between every two guests, or the whole hall with six tables. The letter
 * beside it carries the two rooms (they are the control), the four steps by email and the way to write.
 *
 * The drawing, the total and the deposit follow the choice; the mailto link is built from it. All of it is in the server
 * HTML at its default (the pattern shop, eight guests).
 */
import { useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { DEPOSIT_SEK, DINING, HALL_TABLES, SHOP_TABLE, SVG_H, SVG_W, candlesFor, clampGuests, depositSek, placesFor, totalSek } from '@/lib/rebar-rutabaga/dining';
import type { DiningMode } from '@/lib/rebar-rutabaga/dining';
import { useKronor } from './shared';

const MAIL = 'bord@rebarochrutabaga.se';
const MAX_PLACES = 22;
const MAX_CANDLES = 6;
/** The shop table fills its plate: the viewBox is cut to the table, its places and the ruler, so the label is legible. */
const SHOP_VIEW = '30 100 660 236';

function Tablescape({ mode, guests }: { mode: DiningMode; guests: number }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  const places = placesFor(mode, guests);
  const candles = candlesFor(mode, guests);
  const scale = mode === 'patterns' ? 1.15 : 0.62;
  return (
    <svg
      className="rp-scape"
      viewBox={mode === 'patterns' ? SHOP_VIEW : `0 0 ${SVG_W} ${SVG_H}`}
      data-mode={mode}
      role="img"
      aria-label={
        mode === 'patterns'
          ? t('private.scapeLabelShop', { defaultValue: 'The pattern shop seen from above: one steel table, {{n}} places and {{c}} candles.', n: guests, c: candles.length })
          : t('private.scapeLabelHall', { defaultValue: 'The hall seen from above: six steel tables, {{n}} places and six candles.', n: guests })
      }
    >
      {/* the tables */}
      <g className="rp-tables" data-on={mode === 'patterns' ? 'true' : 'false'}>
        <rect x={SHOP_TABLE.x} y={SHOP_TABLE.y} width={SHOP_TABLE.w} height={SHOP_TABLE.h} />
      </g>
      <g className="rp-tables" data-on={mode === 'hall' ? 'true' : 'false'}>
        {HALL_TABLES.map((tb, i) => (
          <rect key={i} x={tb.x} y={tb.y} width={tb.w} height={tb.h} />
        ))}
      </g>
      {/* ruler under the long table: 1 m = 118 units */}
      <g className="rp-ruler" data-on={mode === 'patterns' ? 'true' : 'false'} aria-hidden="true">
        <path d={`M${SHOP_TABLE.x} ${SHOP_TABLE.y + SHOP_TABLE.h + 34}H${SHOP_TABLE.x + SHOP_TABLE.w}M${SHOP_TABLE.x} ${SHOP_TABLE.y + SHOP_TABLE.h + 28}v12M${SHOP_TABLE.x + SHOP_TABLE.w} ${SHOP_TABLE.y + SHOP_TABLE.h + 28}v12`} />
        <text x={SVG_W / 2} y={SHOP_TABLE.y + SHOP_TABLE.h + 58} textAnchor="middle">
          {t('private.scapeLength', { defaultValue: '5.4 m' })}
        </text>
      </g>
      {/* the places */}
      {Array.from({ length: MAX_PLACES }, (_, i) => {
        const p = places[i];
        if (!p) return null;
        return (
          <g key={i} className="rp-place" style={{ transform: `translate(${p.x}px, ${p.y}px) scale(${scale})`, '--i': i } as CSSProperties}>
            <g className="rp-place-in">
              <circle r="17.7" className="rp-charger" />
              <circle r="11.5" className="rp-dish" />
              <circle cx="38" cy={p.side * 3} r="5.5" className="rp-glass" />
              <path d="M-28 -15V15M28 -17V17" className="rp-cutlery" />
            </g>
          </g>
        );
      })}
      {/* the candles */}
      {Array.from({ length: MAX_CANDLES + 0 }, (_, j) => {
        const c = candles[j];
        if (!c) return null;
        return (
          <g key={j} className="rp-candle" style={{ transform: `translate(${c.x}px, ${c.y}px)`, '--i': j } as CSSProperties}>
            <circle r="4.6" className="rp-flame" />
            <circle r="9" className="rp-halo" />
          </g>
        );
      })}
    </svg>
  );
}

export function PrivateDiningPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const [mode, setMode] = useState<DiningMode>('patterns');
  const [guests, setGuests] = useState(8);

  const lim = DINING[mode];
  const choose = (m: DiningMode) => {
    setMode(m);
    setGuests((g) => clampGuests(m, m === 'hall' ? Math.max(g, 14) : Math.min(g, 10)));
  };
  const step = (d: number) => setGuests((g) => clampGuests(mode, g + d));

  const modeName = mode === 'patterns' ? t('private.optPatterns', { defaultValue: 'The pattern shop' }) : t('private.optHall', { defaultValue: 'The whole hall' });
  const rule =
    mode === 'patterns'
      ? t('private.ruleShop', { defaultValue: 'No room fee. Any service night, Wednesday to Saturday.' })
      : t('private.ruleHall', { defaultValue: 'Minimum fourteen. Tuesdays only, from 19:00.' });
  const mailto = `mailto:${MAIL}?subject=${encodeURIComponent(t('private.mailSubject', { defaultValue: 'Private dining: {{mode}}, {{n}} guests', mode: modeName, n: guests }))}&body=${encodeURIComponent(
    t('private.mailBody', { defaultValue: 'Room: {{mode}}\nGuests: {{n}}\nDate: \nAllergies: \n', mode: modeName, n: guests }),
  )}`;

  const options: { id: DiningMode; title: string; body: string; facts: [string, string][] }[] = [
    {
      id: 'patterns',
      title: t('private.optPatterns', { defaultValue: 'The pattern shop' }),
      body: t('private.optPatternsBody', {
        defaultValue: 'A room of your own off the hall, among the foundry’s 212 bending templates, with its own door to the bath. Either seating, Wednesday to Saturday.',
      }),
      facts: [
        [t('private.guests', { defaultValue: 'Guests' }), t('private.patternsGuests', { defaultValue: '6 to 10' })],
        [t('private.price', { defaultValue: 'Price' }), t('private.patternsPrice', { defaultValue: '{{price}} a guest, no room fee', price: kr(totalSek(1)) })],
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
        [t('private.price', { defaultValue: 'Price' }), t('private.hallPrice', { defaultValue: '{{price}} a guest, minimum fourteen', price: kr(totalSek(1)) })],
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
    <div className="rp-page rp-site rp-p-private">
      <div className="rp-split">
        <section className="rp-table-side" aria-label={t('private.tableLabel', { defaultValue: 'The table, laid for your number' })}>
          <Tablescape mode={mode} guests={guests} />
          <div className="rp-stepper" role="group" aria-label={t('private.stepperLabel', { defaultValue: 'Number of guests' })}>
            <button type="button" className="rp-step-btn" onClick={() => step(-1)} disabled={guests <= lim.min} aria-label={t('private.fewer', { defaultValue: 'One guest fewer' })}>
              −
            </button>
            <p className="rp-count">
              <b>
                <bdi>{guests}</bdi>
              </b>
              <span>{t('private.guestsWord', { defaultValue: 'guests' })}</span>
            </p>
            <button type="button" className="rp-step-btn" onClick={() => step(1)} disabled={guests >= lim.max} aria-label={t('private.more', { defaultValue: 'One guest more' })}>
              +
            </button>
          </div>
          <div className="rp-outputs" aria-live="polite" aria-atomic="true">
            <p className="rp-total">
              <span className="rp-out-k">{t('private.totalLabel', { defaultValue: 'Nine courses for {{n}}', n: guests })}</span>
              <bdi>{kr(totalSek(guests))}</bdi>
            </p>
            <p className="rp-out-row">
              <span>{t('private.depositLabel', { defaultValue: 'Deposit to confirm' })}</span>
              <bdi>{kr(depositSek(guests))}</bdi>
            </p>
            <p className="rp-out-row">
              <span>{t('private.ruleLabel', { defaultValue: 'The rule' })}</span>
              <span>{rule}</span>
            </p>
            <p className="rp-out-small">{t('private.perGuest', { defaultValue: '{{price}} a guest, {{dep}} of it as deposit.', price: kr(totalSek(1)), dep: kr(DEPOSIT_SEK) })}</p>
          </div>
        </section>

        <article className="rp-letter rp-card">
          <p className="rp-letterhead">{t('private.letterhead', { defaultValue: 'Rebar & Rutabaga · Verkstadsgatan 4 · Göteborg' })}</p>
          <p className="rp-kicker">{t('private.kicker', { defaultValue: 'Private dining' })}</p>
          <h1 className="rp-h1">{t('private.title', { defaultValue: 'A room to yourselves.' })}</h1>
          <p className="rp-lede">
            {t('private.lede', {
              defaultValue: 'The same nine courses, the same bath, the same candle, with the door closed. Ten in the pattern shop on any service night, or twenty-two in the hall on a Tuesday.',
            })}
          </p>

          <fieldset className="rp-opts">
            <legend className="rp-kicker">{t('private.optTitle', { defaultValue: 'Choose the room.' })}</legend>
            {options.map((o) => (
              <label key={o.id} className="rp-opt" data-on={mode === o.id ? 'true' : 'false'}>
                <input type="radio" name="rp-room" value={o.id} checked={mode === o.id} onChange={() => choose(o.id)} />
                <span className="rp-opt-head">
                  <span className="rp-opt-mark" aria-hidden="true" />
                  <span className="rp-opt-title">{o.title}</span>
                  <span className="rp-opt-on" aria-hidden="true">
                    {mode === o.id ? t('private.laid', { defaultValue: 'Laid on the table' }) : ''}
                  </span>
                </span>
                <span className="rp-opt-body">{o.body}</span>
                <span className="rp-opt-facts">
                  {o.facts.map(([k, v]) => (
                    <span key={k}>
                      <span className="rp-fk">{k}</span> {v}
                    </span>
                  ))}
                </span>
              </label>
            ))}
          </fieldset>

          <section aria-labelledby="rp-ask" className="rp-ask">
            <p className="rp-kicker">{t('private.askKicker', { defaultValue: 'How to ask' })}</p>
            <h2 id="rp-ask" className="rp-h2">
              {t('private.askTitle', { defaultValue: 'Four steps, by email.' })}
            </h2>
            <ol className="rp-steps">
              {steps.map((s, i) => (
                <li key={i}>
                  <span className="rp-step-n" aria-hidden="true">
                    {['I', 'II', 'III', 'IV'][i]}
                  </span>
                  <p>{s}</p>
                </li>
              ))}
            </ol>
          </section>

          <footer className="rp-sign">
            <p className="rp-closing">{t('private.closingLine', { defaultValue: 'Tell us the date. We will lay the table.' })}</p>
            <a href={mailto} className="rp-btn rp-btn-solid">
              {t('private.write', { defaultValue: 'Write to the house' })}
            </a>
            <p className="rp-sign-small">{t('private.writeNote', { defaultValue: 'The message opens with your room and number already in it.' })}</p>
          </footer>
        </article>
      </div>
    </div>
  );
}
