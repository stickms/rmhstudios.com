/**
 * /rmh-fashion/appointments — "The salon clocks". Three analogue clocks, one per salon, each set to that salon's own
 * wall time, with the next opening written on the card beneath it; the week's hours as a table under them; and the
 * fitting book as a paper form that takes the salon you choose.
 *
 * The salons and the booking are fiction, and the page says so: the form validates and confirms in the page and
 * sends nothing anywhere (no request, no storage). `?salon=` preselects a salon.
 *
 * Server HTML is complete without script or Intl: the clocks stand at their salon's opening time and the cards say
 * the hours in words. After mount the hands sweep to the real time, the cards say open or closed, and the minute is
 * re-read twice a minute (not at all while the tab is hidden). Open or closed is always a glyph and a word.
 */
import { useEffect, useState } from 'react';
import type { FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { SALON_HOURS, SALON_IDS, opensOnDate, salonClock, salonStatus, type SalonId } from '@/lib/fashion/salons';

const KINDS = ['fitting', 'measure', 'walkthrough'] as const;
type Kind = (typeof KINDS)[number];

const pad = (n: number) => String(n).padStart(2, '0');
const hhmm = (minutes: number) => `${pad(Math.floor(minutes / 60))}:${pad(minutes % 60)}`;

function useSalons() {
  const { t } = useTranslation('c-rmhfashion');
  return [
    {
      id: 'galerie' as const,
      name: t('salon.galerie.name', { defaultValue: 'Salon de la Galerie' }),
      city: t('salon.galerie.city', { defaultValue: 'Paris' }),
      body: t('salon.galerie.body', {
        defaultValue:
          'Seven mirrored arches around one fitting platform, so you see a look from every side at once. The Galerie des Glaces collection is kept here in cloth.',
      }),
      hours: t('salon.galerie.hours', { defaultValue: 'Tuesday to Saturday, 10:00–19:00' }),
    },
    {
      id: 'trianon' as const,
      name: t('salon.trianon.name', { defaultValue: 'Salon du Trianon' }),
      city: t('salon.trianon.city', { defaultValue: 'Göteborg' }),
      body: t('salon.trianon.body', {
        defaultValue:
          'A low, light room over a garden, with the whole dye book hung as cloth swatches. The place for made-to-measure: we take the three numbers and cut from them.',
      }),
      hours: t('salon.trianon.hours', { defaultValue: 'Wednesday to Sunday, 11:00–18:00' }),
    },
    {
      id: 'orangerie' as const,
      name: t('salon.orangerie.name', { defaultValue: 'Salon de l’Orangerie' }),
      city: t('salon.orangerie.city', { defaultValue: 'London' }),
      body: t('salon.orangerie.body', {
        defaultValue:
          'A glasshouse kept at twenty degrees all winter, for trying the heaviest pieces in the house. Studio walkthroughs run here every hour on the hour.',
      }),
      hours: t('salon.orangerie.hours', { defaultValue: 'Monday to Saturday, 09:00–20:00' }),
    },
  ];
}

/** A weekday name in the page's language: 1 Jan 2023 was a Sunday. */
function dayName(lng: string, day: number, width: 'long' | 'short') {
  try {
    return new Intl.DateTimeFormat(lng, { weekday: width, timeZone: 'UTC' }).format(
      new Date(Date.UTC(2023, 0, 1 + day)),
    );
  } catch {
    return String(day);
  }
}

/* ── the clock ────────────────────────────────────────────────────────────── */

/** An analogue face: sixty ticks, four numerals, an hour and a minute hand. `minutes` is minutes since midnight. */
function Dial({ minutes }: { minutes: number }) {
  const hour = ((minutes / 60) % 12) * 30;
  const minute = (minutes % 60) * 6;
  const ticks = Array.from({ length: 60 }, (_, i) => {
    const long = i % 5 === 0;
    const a = (i * 6 * Math.PI) / 180;
    const r1 = 88;
    const r2 = long ? 76 : 83;
    return (
      <line
        key={i}
        x1={(100 + Math.sin(a) * r1).toFixed(2)}
        y1={(100 - Math.cos(a) * r1).toFixed(2)}
        x2={(100 + Math.sin(a) * r2).toFixed(2)}
        y2={(100 - Math.cos(a) * r2).toFixed(2)}
        strokeWidth={long ? 3 : 1.2}
      />
    );
  });
  return (
    <svg className="ap-dial" viewBox="0 0 200 200" aria-hidden="true" focusable="false">
      <circle cx="100" cy="100" r="97" className="ap-dial-rim" />
      <circle cx="100" cy="100" r="92" className="ap-dial-face" />
      <g className="ap-dial-ticks" strokeLinecap="butt">
        {ticks}
      </g>
      {[
        [12, 100, 62],
        [3, 142, 107],
        [6, 100, 152],
        [9, 58, 107],
      ].map(([n, x, y]) => (
        <text key={n} x={x} y={y} textAnchor="middle" className="ap-dial-num">
          {n}
        </text>
      ))}
      <g className="ap-hand ap-hand-h" style={{ transform: `rotate(${hour}deg)` }}>
        <path d="M100 118V58" strokeWidth="6.5" strokeLinecap="round" />
      </g>
      <g className="ap-hand ap-hand-m" style={{ transform: `rotate(${minute}deg)` }}>
        <path d="M100 122V28" strokeWidth="4" strokeLinecap="round" />
      </g>
      <circle cx="100" cy="100" r="6" className="ap-dial-pin" />
    </svg>
  );
}

/* ── the page ─────────────────────────────────────────────────────────────── */

export default function AppointmentsPage({ salon }: { salon?: SalonId }) {
  const { t, i18n } = useTranslation('c-rmhfashion');
  const lng = i18n.language || 'en';
  const salons = useSalons();
  const [chosen, setChosen] = useState<SalonId>(salon ?? 'galerie');
  const [now, setNow] = useState<Date | null>(null);
  const [today, setToday] = useState<string | undefined>();
  const [dateError, setDateError] = useState(false);
  const [sent, setSent] = useState<null | { name: string; salon: string; kind: Kind; date: string }>(null);

  // `?salon=` can change while the page stays mounted (a link to another salon).
  useEffect(() => {
    if (salon) setChosen(salon);
  }, [salon]);

  // Read the real time after mount, then again twice a minute, but not while the tab is hidden.
  useEffect(() => {
    const read = () => setNow(new Date());
    read();
    let id: ReturnType<typeof setInterval> | undefined;
    const start = () => {
      if (id === undefined) id = setInterval(read, 30_000);
    };
    const stop = () => {
      if (id !== undefined) clearInterval(id);
      id = undefined;
    };
    const onVis = () => {
      if (document.hidden) stop();
      else {
        read();
        start();
      }
    };
    if (!document.hidden) start();
    document.addEventListener('visibilitychange', onVis);
    return () => {
      stop();
      document.removeEventListener('visibilitychange', onVis);
    };
  }, []);

  useEffect(() => {
    const d = new Date();
    setToday(`${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`);
  }, []);

  const kindLabel = (k: Kind) =>
    k === 'fitting'
      ? t('book.kind-fitting', { defaultValue: 'A fitting of a collection look' })
      : k === 'measure'
        ? t('book.kind-measure', { defaultValue: 'A made-to-measure consultation' })
        : t('book.kind-walkthrough', { defaultValue: 'A walkthrough of the 3D studio' });

  const onSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = e.currentTarget;
    if (!form.reportValidity()) return;
    const data = new FormData(form);
    const salonId = String(data.get('salon') ?? '');
    const date = String(data.get('date') ?? '');
    if (SALON_IDS.includes(salonId as SalonId) && !opensOnDate(salonId as SalonId, date)) {
      setDateError(true);
      (form.elements.namedItem('date') as HTMLInputElement | null)?.focus();
      return;
    }
    setDateError(false);
    setSent({
      name: String(data.get('name') ?? ''),
      salon: salons.find((s) => s.id === salonId)?.name ?? salonId,
      kind: (KINDS as readonly string[]).includes(String(data.get('kind'))) ? (data.get('kind') as Kind) : 'fitting',
      date,
    });
  };

  const dayOrder = [1, 2, 3, 4, 5, 6, 0];

  return (
    <div className="ap">
      <header className="ap-head fx-wrap">
        <p className="fx-mono ap-kicker">{t('footer.appointments', { defaultValue: 'Salons and appointments' })}</p>
        <h1 className="ap-title">{t('book.heading', { defaultValue: 'Fittings by appointment.' })}</h1>
        <p className="ap-lede">
          {t('book.lede', {
            defaultValue:
              'Three salons, each with a fitting room, the dye book in cloth and a studio screen. Ask for a fitting, a made-to-measure consultation or a walkthrough of the studio.',
          })}
        </p>
      </header>

      <section className="ap-clocks fx-wrap" aria-labelledby="rmhf-salons">
        <h2 id="rmhf-salons" className="ap-h2">
          {t('book.salons-title', { defaultValue: 'The salons' })}
        </h2>
        <ul className="ap-clock-list">
          {salons.map((s) => {
            const h = SALON_HOURS[s.id];
            const st = now ? salonStatus(s.id, now) : null;
            const wall = now ? salonClock(s.id, now).minutes : h.open * 60;
            const on = chosen === s.id;
            let state: string = s.hours;
            if (st) {
              state = st.open
                ? t('book.clock.open', { defaultValue: '● Open now, closes {{time}}', time: hhmm(st.closesAt * 60) })
                : st.daysAhead === 0
                  ? t('book.clock.opens-today', {
                      defaultValue: '○ Closed, opens today at {{time}}',
                      time: hhmm(st.opensAt * 60),
                    })
                  : t('book.clock.closed', {
                      defaultValue: '○ Closed, opens {{day}} at {{time}}',
                      day: dayName(lng, st.opensDay, 'long'),
                      time: hhmm(st.opensAt * 60),
                    });
            }
            return (
              <li
                key={s.id}
                className="ap-clock"
                data-on={on ? 'true' : undefined}
                data-open={st ? String(st.open) : undefined}
              >
                <div className="ap-clock-face">
                  <Dial minutes={wall} />
                </div>
                <div className="ap-card">
                  <p className="fx-mono ap-city">
                    {s.city}
                    {now ? (
                      <time className="ap-local" dateTime={hhmm(wall)}>
                        {hhmm(wall)}
                      </time>
                    ) : null}
                  </p>
                  <h3 className="ap-name">{s.name}</h3>
                  <p className="ap-state" role="status">
                    {state}
                  </p>
                  {st ? <p className="ap-hours">{s.hours}</p> : null}
                  <p className="ap-body">{s.body}</p>
                  <button type="button" className="ap-choose" aria-pressed={on} onClick={() => setChosen(s.id)}>
                    {on
                      ? t('book.clock.chosen', { defaultValue: '✓ Chosen for the form below' })
                      : t('book.clock.choose', { defaultValue: 'Book at this salon' })}
                  </button>
                </div>
              </li>
            );
          })}
        </ul>
      </section>

      <section className="ap-week fx-wrap" aria-labelledby="rmhf-week">
        <h2 id="rmhf-week" className="ap-h2">
          {t('book.week-title', { defaultValue: 'The week at a glance' })}
        </h2>
        <table className="ap-table">
          <caption className="ap-cap">
            {t('book.week-caption', { defaultValue: 'Opening hours, 24-hour clock, each on its own salon’s time.' })}
          </caption>
          <thead>
            <tr>
              <th scope="col">
                <span className="ap-vh">{t('book.week-day', { defaultValue: 'Day' })}</span>
              </th>
              {salons.map((s) => (
                <th key={s.id} scope="col" data-on={chosen === s.id ? 'true' : undefined}>
                  {chosen === s.id ? <span aria-hidden="true">✓ </span> : null}
                  {s.city}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {dayOrder.map((d) => (
              <tr key={d} data-today={now && salonClock('orangerie', now).day === d ? 'true' : undefined}>
                <th scope="row">{dayName(lng, d, 'long')}</th>
                {salons.map((s) => {
                  const h = SALON_HOURS[s.id];
                  const open = h.days.includes(d);
                  return (
                    <td
                      key={s.id}
                      data-on={chosen === s.id ? 'true' : undefined}
                      data-closed={open ? undefined : 'true'}
                    >
                      {open
                        ? t('book.week-hours', {
                            defaultValue: '{{open}}–{{close}}',
                            open: pad(h.open),
                            close: pad(h.close),
                          })
                        : t('book.week-closed', { defaultValue: 'Closed' })}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section className="ap-book fx-wrap" aria-labelledby="rmhf-book">
        <div className="ap-book-intro">
          <h2 id="rmhf-book" className="ap-h2">
            {t('book.form-title', { defaultValue: 'Request an appointment' })}
          </h2>
          <p className="ap-body">
            {t('book.form-note', {
              defaultValue:
                'The salons are fictional, and so is this book: the form checks what you enter and confirms on this page, and sends nothing anywhere.',
            })}
          </p>
        </div>
        <div className="ap-paper">
          {sent ? (
            <div className="ap-done" role="status">
              <p className="fx-mono ap-kicker">{t('book.done-script', { defaultValue: 'Merci' })}</p>
              <h3 className="ap-name">
                {t('book.done-title', {
                  defaultValue: 'Your request is written in the book, {{name}}.',
                  name: sent.name,
                })}
              </h3>
              <p className="ap-body">
                {t('book.done-body', {
                  defaultValue:
                    '{{kind}} at the {{salon}} on {{date}}. Nothing was sent: this booking exists only on this page.',
                  kind: kindLabel(sent.kind),
                  salon: sent.salon,
                  date: sent.date,
                })}
              </p>
              <button type="button" className="ap-btn ap-btn-line" onClick={() => setSent(null)}>
                {t('book.again', { defaultValue: 'Make another request' })}
              </button>
            </div>
          ) : (
            <form className="ap-form" onSubmit={onSubmit} noValidate>
              <label className="ap-field">
                <span>{t('book.name', { defaultValue: 'Your name' })}</span>
                <input name="name" required autoComplete="name" />
              </label>
              <label className="ap-field">
                <span>{t('book.email', { defaultValue: 'Email' })}</span>
                <input name="email" type="email" required autoComplete="email" />
              </label>
              <label className="ap-field">
                <span>{t('book.salon', { defaultValue: 'Salon' })}</span>
                <select
                  name="salon"
                  value={chosen}
                  onChange={(e) => {
                    setChosen(e.target.value as SalonId);
                    setDateError(false);
                  }}
                >
                  {salons.map((s) => (
                    <option key={s.id} value={s.id}>
                      {t('book.salon-option', { defaultValue: '{{name}}, {{city}}', name: s.name, city: s.city })}
                    </option>
                  ))}
                </select>
              </label>
              <fieldset className="ap-field ap-set">
                <legend>{t('book.kind', { defaultValue: 'What it is for' })}</legend>
                {KINDS.map((k, i) => (
                  <label key={k} className="ap-choice">
                    <input type="radio" name="kind" value={k} defaultChecked={i === 0} />
                    <span>{kindLabel(k)}</span>
                  </label>
                ))}
              </fieldset>
              <label className="ap-field">
                <span>{t('book.date', { defaultValue: 'Preferred date' })}</span>
                <input
                  name="date"
                  type="date"
                  required
                  min={today}
                  aria-invalid={dateError || undefined}
                  aria-describedby={dateError ? 'rmhf-date-err' : undefined}
                  onChange={() => setDateError(false)}
                />
              </label>
              {dateError ? (
                <p id="rmhf-date-err" className="ap-err" role="alert">
                  {t('book.date-closed', {
                    defaultValue: '✕ That salon is closed that day. Its open days are in the table above.',
                  })}
                </p>
              ) : null}
              <label className="ap-field">
                <span>{t('book.notes', { defaultValue: 'Anything we should know (optional)' })}</span>
                <textarea name="notes" rows={3} />
              </label>
              <button type="submit" className="ap-btn">
                {t('book.submit', { defaultValue: 'Write it in the book' })}
              </button>
            </form>
          )}
        </div>
      </section>
    </div>
  );
}
