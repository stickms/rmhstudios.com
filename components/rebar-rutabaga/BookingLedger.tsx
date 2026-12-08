/**
 * The reservation book: the open month ruled into nights and seatings, 22 seats each, and you write your name on a
 * line. Taken seats are tally marks (four strokes and a diagonal make five), free seats are blank ruled space, and the
 * number left is printed too. Choosing a cell draws a pen underline across its night and opens the entry in place.
 *
 * Behaviour is the booking flow's, unchanged: it loads the open month's nights with seats left, keeps the chosen
 * seating valid as the party changes, posts the booking and reads a refusal's `reason` (`already-booked`, `full`),
 * lists a signed-in guest's own tables with a release, and sends a party above `MAX_PARTY_SIZE` to the email address.
 */
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { COVERS_PER_SEATING, MAX_PARTY_SIZE, nextWindow, serviceDatesIn, tallyGroups, untilParts } from '@/lib/rebar-rutabaga/booking';
import { api } from '@/lib/contract/client';
import { errorField } from '@/lib/http';
import { bookRebarTableApi, cancelRebarTableApi, getRebarAvailabilityApi } from '@/lib/rebar-rutabaga/booking.contract';
import type { Availability, BookingResult } from '@/lib/rebar-rutabaga/booking.server';

/** Taken seats as tally marks: gates of five (four strokes struck through) and the loose strokes after them. */
export function Tally({ taken }: { taken: number }) {
  const { gates, strokes } = tallyGroups(taken);
  const marks: string[] = [];
  let x = 4;
  for (let g = 0; g < gates; g++) {
    for (let s = 0; s < 4; s++) marks.push(`M${x + s * 5} 3v16`);
    marks.push(`M${x - 3} 16L${x + 19} 6`);
    x += 32;
  }
  for (let s = 0; s < strokes; s++) marks.push(`M${x + s * 5} 3v16`);
  return (
    <svg className="rp-tally" viewBox="0 0 168 22" aria-hidden="true" preserveAspectRatio="xMinYMid meet">
      <path d="M0 20.5H168" stroke="var(--rr-card-edge)" strokeWidth="1" fill="none" />
      <path d={marks.join('')} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  );
}

interface Pick {
  date: string;
  seating: string;
}

export function BookingLedger() {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const lang = i18n.language || 'en';

  const [availability, setAvailability] = useState<Availability | null>(null);
  const [mine, setMine] = useState<BookingResult[]>([]);
  const [guests, setGuests] = useState(2);
  const [pick, setPick] = useState<Pick | null>(null);
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [note, setNote] = useState('');
  const [sending, setSending] = useState(false);
  const [booked, setBooked] = useState<BookingResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [cancelling, setCancelling] = useState<string | null>(null);
  const [now, setNow] = useState<Date | null>(null);

  useEffect(() => setNow(new Date()), []);

  useEffect(() => {
    if (availability) return;
    api(getRebarAvailabilityApi)
      .then((d) => {
        setAvailability(d.availability);
        setMine(d.mine);
      })
      .catch(() => {
        // Refused or unreachable, the guest is told so and given the email: never a permanent "Opening the book".
        setError(t('book.formError', { defaultValue: 'The book is not answering. Try the email below.' }));
      });
  }, [availability, t]);

  // A seating that fitted two may not fit six.
  useEffect(() => {
    if (!pick || !availability) return;
    const left = availability.nights.find((n) => n.date === pick.date)?.seatings.find((s) => s.seating === pick.seating)?.seatsLeft ?? 0;
    if (left < guests) setPick(null);
  }, [guests, pick, availability]);

  const longDate = useCallback(
    (iso: string) => new Date(`${iso}T12:00:00Z`).toLocaleDateString(lang, { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' }),
    [lang],
  );
  const shortDate = useCallback(
    (iso: string) => ({
      day: new Date(`${iso}T12:00:00Z`).toLocaleDateString(lang, { day: 'numeric', timeZone: 'UTC' }),
      weekday: new Date(`${iso}T12:00:00Z`).toLocaleDateString(lang, { weekday: 'short', timeZone: 'UTC' }),
    }),
    [lang],
  );
  const monthName = (ym: string) => new Date(`${ym}-01T12:00:00Z`).toLocaleDateString(lang, { month: 'long', year: 'numeric', timeZone: 'UTC' });

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!pick) return;
    setSending(true);
    setError(null);
    try {
      const body = await api(bookRebarTableApi, { body: { serviceDate: pick.date, seating: pick.seating, partySize: guests, name, email, note: note || undefined } });
      setBooked(body);
    } catch (err) {
      const reason = errorField<{ reason?: string }>(err, 'detail')?.reason;
      setError(
        reason === 'already-booked'
          ? t('book.formDuplicate', { defaultValue: 'That email already holds a table for this service.' })
          : reason === 'full'
            ? t('book.formFull', { defaultValue: 'That seating filled while you were reading. Try the other one.' })
            : t('book.formError', { defaultValue: 'The book is not answering. Try the email below.' }),
      );
    } finally {
      setSending(false);
    }
  }

  async function cancel(id: string) {
    setCancelling(id);
    try {
      const res = await api(cancelRebarTableApi, { body: { id } });
      if (res.cancelled) setMine((m) => m.filter((b) => b.id !== id));
    } catch {
      setError(t('book.cancelError', { defaultValue: 'That table could not be released. Call us and we will do it by hand.' }));
    } finally {
      setCancelling(null);
    }
  }

  const window_ = nextWindow(now ?? new Date());
  const until = now ? untilParts(now, window_.opensAt) : null;
  const opensText = window_.opensAt.toLocaleDateString(lang, { day: 'numeric', month: 'long', timeZone: 'Europe/Stockholm' });

  const tables =
    mine.length > 0 ? (
      <section className="rp-mine" aria-labelledby="rp-mine">
        <h3 id="rp-mine" className="rp-kicker">
          {t('book.mineTitle', { defaultValue: 'Your tables' })}
        </h3>
        <ul>
          {mine.map((b) => (
            <li key={b.id}>
              <span className="rp-stamp">{t('book.stamp', { defaultValue: 'Booked' })}</span>
              <span className="rp-mine-line">
                {t('book.formDoneLine', { defaultValue: '{{party}} guests, {{date}}, {{seating}}', party: b.partySize, date: longDate(b.serviceDate), seating: b.seating })}
              </span>
              <button type="button" className="rp-btn" disabled={cancelling === b.id} onClick={() => void cancel(b.id)}>
                {cancelling === b.id ? t('book.cancelling', { defaultValue: 'Releasing…' }) : t('book.cancel', { defaultValue: 'Release this table' })}
              </button>
            </li>
          ))}
        </ul>
      </section>
    ) : null;

  if (booked) {
    return (
      <div className="rp-done" role="status">
        <p className="rp-kicker">{t('book.formDone', { defaultValue: 'The table is yours' })}</p>
        <p className="rp-done-line">
          {t('book.formDoneLine', { defaultValue: '{{party}} guests, {{date}}, {{seating}}', party: booked.partySize, date: longDate(booked.serviceDate), seating: booked.seating })}
        </p>
        <p>{t('book.formDoneNote', { defaultValue: 'A confirmation is on its way. Tell us about allergies when you arrive, or reply to it.' })}</p>
        {tables}
      </div>
    );
  }

  const nextNights = serviceDatesIn(window_.month);

  return (
    <div className="rp-book">
      <div className="rp-instrument">
        <p className="rp-window" aria-live="polite">
          {until
            ? t('book.nextWindow', { defaultValue: 'Next window opens in {{days}} d {{hours}} h', days: until.days, hours: until.hours })
            : t('book.nextWindowOn', { defaultValue: 'Next window opens on {{date}} at 09:00 CET', date: opensText })}
        </p>
        <p className="rp-kicker" aria-live="polite">
          {availability
            ? t('book.formMonth', { defaultValue: 'Now taking {{month}}', month: monthName(availability.month) })
            : error
              ? null
              : t('book.formLoading', { defaultValue: 'Opening the book…' })}
        </p>
        <label className="rp-guests">
          <span>{t('book.formGuests', { defaultValue: 'Guests' })}</span>
          <select value={guests} onChange={(e) => setGuests(Number(e.target.value))} required>
            {Array.from({ length: MAX_PARTY_SIZE }, (_, i) => i + 1).map((n) => (
              <option key={n} value={n}>
                {n}
              </option>
            ))}
          </select>
        </label>
      </div>

      <div className="rp-sheet-book">
        {availability?.nights.length ? (
          <div className="rp-cols" aria-hidden="true">
            <span>{t('book.colNight', { defaultValue: 'Night' })}</span>
            <span>17:30</span>
            <span>20:45</span>
          </div>
        ) : null}
        <ol className="rp-nights">
          {(availability?.nights ?? []).map((n) => {
            const d = shortDate(n.date);
            const open = pick?.date === n.date;
            return (
              <li key={n.date} className="rp-night" data-open={open ? 'true' : 'false'}>
                <div className="rp-night-main">
                  <p className="rp-date">
                    <span className="rp-date-n">{d.day}</span>
                    <span className="rp-date-w">{d.weekday}</span>
                  </p>
                  {n.seatings.map((s) => {
                    const taken = COVERS_PER_SEATING - s.seatsLeft;
                    const full = s.seatsLeft === 0;
                    const tooFew = !full && s.seatsLeft < guests;
                    const chosen = open && pick?.seating === s.seating;
                    return (
                      <button
                        key={s.seating}
                        type="button"
                        className="rp-cell"
                        data-full={full ? 'true' : 'false'}
                        aria-pressed={chosen}
                        disabled={full || tooFew}
                        aria-label={
                          full
                            ? t('book.cellFull', { defaultValue: '{{date}}, {{seating}}: full', date: longDate(n.date), seating: s.seating })
                            : t('book.cellLabel', { defaultValue: '{{date}}, {{seating}}: {{n}} seats left', date: longDate(n.date), seating: s.seating, n: s.seatsLeft })
                        }
                        onClick={() => {
                          setError(null);
                          setPick({ date: n.date, seating: s.seating });
                        }}
                      >
                        <span className="rp-cell-time" aria-hidden="true">
                          {s.seating}
                        </span>
                        <Tally taken={taken} />
                        <span className="rp-cell-left" aria-hidden="true">
                          {full ? <s>{t('book.full', { defaultValue: 'Full' })}</s> : t('book.left', { defaultValue: '{{n}} left', n: s.seatsLeft })}
                        </span>
                      </button>
                    );
                  })}
                  {open ? (
                    <svg className="rp-pen" viewBox="0 0 200 6" preserveAspectRatio="none" aria-hidden="true">
                      <path d="M0 3C30 1 60 5 100 3S170 1 200 3" fill="none" stroke="var(--p-accent)" strokeWidth="2" pathLength={1} />
                    </svg>
                  ) : null}
                </div>
                {open && pick ? (
                  <form className="rp-entry" onSubmit={submit}>
                    <p className="rp-entry-title">
                      {t('book.entryTitle', { defaultValue: '{{date}}, {{seating}}, {{party}} at table', date: longDate(pick.date), seating: pick.seating, party: guests })}
                    </p>
                    <label className="rp-field">
                      <span>{t('book.formName', { defaultValue: 'Name' })}</span>
                      <input value={name} onChange={(e) => setName(e.target.value)} required maxLength={80} autoComplete="name" />
                    </label>
                    <label className="rp-field">
                      <span>{t('book.formEmail', { defaultValue: 'Email' })}</span>
                      <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} required maxLength={160} autoComplete="email" />
                    </label>
                    <label className="rp-field rp-field-wide">
                      <span>{t('book.formNote', { defaultValue: 'Allergies, or anything the kitchen should know' })}</span>
                      <input value={note} onChange={(e) => setNote(e.target.value)} maxLength={500} />
                    </label>
                    {error ? (
                      <p role="alert" className="rp-alert">
                        <span aria-hidden="true">✕ </span>
                        {error}
                      </p>
                    ) : null}
                    <div className="rp-entry-actions">
                      <button type="submit" className="rp-btn rp-btn-solid" disabled={sending}>
                        {sending ? t('book.formSending', { defaultValue: 'Writing you in…' }) : t('book.formSubmit', { defaultValue: 'Take the table' })}
                      </button>
                      <button type="button" className="rp-textlink rp-linkbtn" onClick={() => setPick(null)}>
                        {t('book.entryCancel', { defaultValue: 'Rub it out' })}
                      </button>
                    </div>
                  </form>
                ) : null}
              </li>
            );
          })}
        </ol>
        {availability && availability.nights.every((n) => n.seatings.every((s) => s.seatsLeft < guests)) ? (
          <p className="rp-note">{t('book.formNightFull', { defaultValue: 'Fully booked — try another night.' })}</p>
        ) : null}
        {error && !pick ? (
          <p role="alert" className="rp-alert">
            <span aria-hidden="true">✕ </span>
            {error}
          </p>
        ) : null}
        <p className="rp-tally-key">{t('book.tallyKey', { defaultValue: 'Every stroke is a seat taken. A struck gate is five. Twenty-two seats a seating.' })}</p>
      </div>

      {tables}

      <section className="rp-next" aria-labelledby="rp-next">
        <h3 id="rp-next" className="rp-kicker">
          {t('book.nextTitle', { defaultValue: 'The window after: {{month}}', month: monthName(window_.month) })}
        </h3>
        <p className="rp-closed-line">{t('book.opensOn', { defaultValue: 'Opens {{date}}, 09:00', date: opensText })}</p>
        <ul className="rp-chips">
          {nextNights.map((date) => {
            const d = shortDate(date);
            return (
              <li key={date}>
                <span className="rp-date-n">{d.day}</span> <span className="rp-date-w">{d.weekday}</span>
              </li>
            );
          })}
        </ul>
      </section>
    </div>
  );
}
