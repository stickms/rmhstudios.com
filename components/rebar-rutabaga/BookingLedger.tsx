/**
 * The reservation book: the open month ruled into nights and seatings, 22 seats each, and you write your name on a
 * line. Taken seats are tally marks (four strokes and a diagonal make five), free seats are blank space, and the
 * number left is printed too. Choosing a cell draws a pen underline across its night and opens the entry in place.
 *
 * Behaviour is the booking flow's, unchanged: it loads the open month's nights with seats left, keeps the chosen
 * seating valid as the party changes, posts the booking and reads a refusal's `reason` (`already-booked`, `full`),
 * lists a signed-in guest's own tables with a release, and sends a party above `MAX_PARTY_SIZE` to the email address.
 *
 * Presentation is the maximalist carnival ledger (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * "Reservations"): every night is a torn ticket on a paper scan, tilted a little and overlapping its neighbour, with
 * its moon (`nightMoon`, drawn lumpy) and its Swedish name day (`nameDay`, Svenska Akademien). The chosen night lies
 * flat on the calm cream field and throws a handful of cut-out confetti, never under Still. Tally strokes are jittered
 * by hand; the controls are the native ones, restyled, so the form's semantics are what they were.
 */
import { useCallback, useEffect, useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { COVERS_PER_SEATING, MAX_PARTY_SIZE, nextWindow, serviceDatesIn, tallyGroups, untilParts } from '@/lib/rebar-rutabaga/booking';
import { api } from '@/lib/contract/client';
import { errorField } from '@/lib/http';
import { motionStill } from '@/lib/appearance/prefs';
import { bookRebarTableApi, cancelRebarTableApi, getRebarAvailabilityApi } from '@/lib/rebar-rutabaga/booking.contract';
import type { Availability, BookingResult } from '@/lib/rebar-rutabaga/booking.server';
import { jitterPolygonCss, rng, splatCss, starburstCss, wobbleLine } from '@/lib/rebar-rutabaga/organic';
import { moonShape, nightMoon } from '@/lib/rebar-rutabaga/reservations-almanac';
import { nameDay } from '@/lib/rebar-rutabaga/reservations-namnsdag';
import { moonName } from './reservations-copy';

const r1 = (n: number) => Math.round(n * 10) / 10;

/** One hand stroke from (x1, y1) to (x2, y2): a few straight steps, each nudged off the line. */
function stroke(seed: number, x1: number, y1: number, x2: number, y2: number, steps = 3, amp = 0.9): string {
  const r = rng(seed);
  let d = `M${r1(x1 + (r() - 0.5) * amp)} ${r1(y1)}`;
  for (let i = 1; i <= steps; i++) {
    const f = i / steps;
    const off = i === steps ? (r() - 0.5) * amp : (r() - 0.5) * amp * 2;
    d += `L${r1(x1 + (x2 - x1) * f + off)} ${r1(y1 + (y2 - y1) * f + (r() - 0.5) * amp * 0.6)}`;
  }
  return d;
}

/** Taken seats as tally marks: gates of five (four strokes struck through) and the loose strokes after them. */
export function Tally({ taken, seed = 1 }: { taken: number; seed?: number }) {
  const { gates, strokes } = tallyGroups(taken);
  const marks: string[] = [];
  let x = 4;
  let k = seed * 97;
  for (let g = 0; g < gates; g++) {
    for (let s = 0; s < 4; s++) marks.push(stroke(k++, x + s * 5, 3, x + s * 5, 19));
    marks.push(stroke(k++, x - 3, 16, x + 19, 6, 4, 1.2));
    x += 32;
  }
  for (let s = 0; s < strokes; s++) marks.push(stroke(k++, x + s * 5, 3, x + s * 5, 19));
  return (
    <svg className="rs-tally" viewBox="0 0 168 22" aria-hidden="true" preserveAspectRatio="xMinYMid meet">
      <path d={stroke(seed * 13 + 5, 0, 20.5, 168, 20.5, 9, 1.1)} stroke="currentColor" strokeOpacity="0.45" strokeWidth="1" fill="none" />
      <path d={marks.join('')} fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

/** A night's moon: a lumpy dark disc with its lit part laid over it. */
export function Moon({ iso, seed, className }: { iso: string; seed: number; className?: string }) {
  const m = nightMoon(iso);
  const s = moonShape({ lit: m.lit, waxing: m.waxing, seed, r: 12 });
  return (
    <svg className={`rs-moon ${className ?? ''}`} viewBox="0 0 24 24" aria-hidden="true">
      <path d={s.disc} fill="var(--rs-ink)" />
      {s.light ? <path d={s.light} fill="var(--rs-gold)" /> : null}
    </svg>
  );
}

const CONFETTI = 16;

/** Cut-out confetti thrown from the chosen night: decorative, gone in about a second, never under Still. */
function Confetti({ seed }: { seed: number }) {
  const r = rng(seed);
  return (
    <span className="rs-confetti" aria-hidden="true">
      {Array.from({ length: CONFETTI }, (_, i) => {
        const a = (i / CONFETTI) * Math.PI * 2 + r() * 0.4;
        const dist = 70 + r() * 110;
        const style = {
          '--cx': `${r1(Math.cos(a) * dist)}px`,
          '--cy': `${r1(Math.sin(a) * dist - 40)}px`,
          '--cr': `${Math.round((r() - 0.5) * 720)}deg`,
          '--cs': r1(0.7 + r() * 0.8),
          clipPath: i % 2 ? splatCss({ seed: seed + i, fingers: 5 }) : starburstCss({ seed: seed + i, rays: 7, inner: 0.45 }),
        } as CSSProperties;
        return <span key={i} className={`rs-bit rs-bit-${i % 6}`} style={style} />;
      })}
    </span>
  );
}

/** The torn ink frame drawn under a control, so its edge reads at 3:1 without a ruled border. */
function Frame({ seed }: { seed: number }) {
  return <span aria-hidden="true" className="rs-frame" style={{ clipPath: jitterPolygonCss({ seed, tear: 2.2, perSide: 14 }) }} />;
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
  // Presentation only: which night just threw confetti.
  const [burst, setBurst] = useState<{ date: string; seed: number } | null>(null);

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

  useEffect(() => {
    if (!burst) return;
    const id = window.setTimeout(() => setBurst(null), 1400);
    return () => window.clearTimeout(id);
  }, [burst]);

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
      <section className="rs-mine" aria-labelledby="rp-mine">
        <span aria-hidden="true" className="rs-paper rs-paper-gold" style={{ clipPath: jitterPolygonCss({ seed: 611, tear: 2, perSide: 18 }) }} />
        <h3 id="rp-mine" className="rs-kick">
          {t('book.mineTitle', { defaultValue: 'Your tables' })}
        </h3>
        <ul>
          {mine.map((b, i) => (
            <li key={b.id}>
              <span className="rs-stamp" style={{ rotate: `${-6 + (i % 3) * 5}deg` }}>
                {t('book.stamp', { defaultValue: 'Booked' })}
              </span>
              <span className="rs-mine-line">
                {t('book.formDoneLine', { defaultValue: '{{party}} guests, {{date}}, {{seating}}', party: b.partySize, date: longDate(b.serviceDate), seating: b.seating })}
              </span>
              <button type="button" className="rs-btn" disabled={cancelling === b.id} onClick={() => void cancel(b.id)}>
                <Frame seed={700 + i} />
                <span className="rs-btn-face">
                  {cancelling === b.id ? t('book.cancelling', { defaultValue: 'Releasing…' }) : t('book.cancel', { defaultValue: 'Release this table' })}
                </span>
              </button>
            </li>
          ))}
        </ul>
      </section>
    ) : null;

  if (booked) {
    return (
      <div className="rs-done rs-calm" role="status">
        <span aria-hidden="true" className="rs-paper rs-paper-cream" style={{ clipPath: jitterPolygonCss({ seed: 601, tear: 1.6, perSide: 18 }) }} />
        <p className="rs-stamp rs-stamp-big">{t('book.formDone', { defaultValue: 'The table is yours' })}</p>
        <p className="rs-done-line">
          {t('book.formDoneLine', { defaultValue: '{{party}} guests, {{date}}, {{seating}}', party: booked.partySize, date: longDate(booked.serviceDate), seating: booked.seating })}
        </p>
        <p>{t('book.formDoneNote', { defaultValue: 'A confirmation is on its way. Tell us about allergies when you arrive, or reply to it.' })}</p>
        {tables}
      </div>
    );
  }

  const nextNights = serviceDatesIn(window_.month);

  return (
    <div className="rs-book-in">
      <div className="rs-instrument">
        <p className="rs-window" aria-live="polite">
          <span aria-hidden="true" className="rs-window-shape" style={{ clipPath: jitterPolygonCss({ seed: 31, tear: 2.4, perSide: 12 }) }} />
          <span className="rs-window-text">
            {until
              ? t('book.nextWindow', { defaultValue: 'Next window opens in {{days}} d {{hours}} h', days: until.days, hours: until.hours })
              : t('book.nextWindowOn', { defaultValue: 'Next window opens on {{date}} at 09:00 CET', date: opensText })}
          </span>
        </p>
        <p className="rs-month" aria-live="polite">
          {availability
            ? t('book.formMonth', { defaultValue: 'Now taking {{month}}', month: monthName(availability.month) })
            : error
              ? null
              : t('book.formLoading', { defaultValue: 'Opening the book…' })}
        </p>
        <label className="rs-guests">
          <span className="rs-label">{t('book.formGuests', { defaultValue: 'Guests' })}</span>
          <span className="rs-control">
            <Frame seed={41} />
            <select value={guests} onChange={(e) => setGuests(Number(e.target.value))} required>
              {Array.from({ length: MAX_PARTY_SIZE }, (_, i) => i + 1).map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </select>
          </span>
        </label>
      </div>

      <div className="rs-sheet">
        {availability?.nights.length ? (
          <div className="rs-cols" aria-hidden="true">
            <span>{t('book.colNight', { defaultValue: 'Night' })}</span>
            <span>17:30</span>
            <span>20:45</span>
          </div>
        ) : null}
        <ol className="rs-nights">
          {(availability?.nights ?? []).map((n, ni) => {
            const d = shortDate(n.date);
            const open = pick?.date === n.date;
            const moon = nightMoon(n.date);
            const nd = nameDay(n.date);
            const tilt = open ? 0 : ((ni * 37) % 7) - 3;
            return (
              <li
                key={n.date}
                className="rs-night"
                data-open={open ? 'true' : 'false'}
                data-paper={ni % 4}
                style={{ '--tilt': `${tilt * 0.45}deg`, '--nudge': `${((ni * 53) % 5) - 2}px` } as CSSProperties}
              >
                <span aria-hidden="true" className="rs-ticket" style={{ clipPath: jitterPolygonCss({ seed: 100 + ni, tear: 1.8, perSide: 22 }) }} />
                <div className="rs-night-main">
                  <p className="rs-date">
                    <span className="rs-date-n">{d.day}</span>
                    <span className="rs-date-w">{d.weekday}</span>
                  </p>
                  <p className="rs-night-alm">
                    <Moon iso={n.date} seed={300 + ni} />
                    <span className="rs-phase">{moonName(moon.phase, t)}</span>
                    {nd.names.length ? (
                      <span className="rs-names" lang="sv">
                        {nd.names.join(' · ')}
                      </span>
                    ) : null}
                    {nd.feast ? (
                      <span className="rs-feast" lang="sv">
                        {nd.feast}
                      </span>
                    ) : null}
                  </p>
                  {n.seatings.map((s, si) => {
                    const taken = COVERS_PER_SEATING - s.seatsLeft;
                    const full = s.seatsLeft === 0;
                    const tooFew = !full && s.seatsLeft < guests;
                    const chosen = open && pick?.seating === s.seating;
                    return (
                      <button
                        key={s.seating}
                        type="button"
                        className="rs-cell"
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
                          if (!motionStill()) setBurst({ date: n.date, seed: 900 + ni * 7 + si });
                        }}
                      >
                        <span aria-hidden="true" className="rs-cell-shape" style={{ clipPath: jitterPolygonCss({ seed: 200 + ni * 2 + si, tear: 2.4, perSide: 12 }) }} />
                        <span className="rs-cell-time" aria-hidden="true">
                          {s.seating}
                        </span>
                        <Tally taken={taken} seed={ni * 2 + si + 1} />
                        <span className="rs-cell-left" aria-hidden="true">
                          {full ? <s>{t('book.full', { defaultValue: 'Full' })}</s> : t('book.left', { defaultValue: '{{n}} left', n: s.seatsLeft })}
                        </span>
                      </button>
                    );
                  })}
                  {open ? (
                    <svg className="rs-pen" viewBox="0 0 200 6" preserveAspectRatio="none" aria-hidden="true">
                      <path d={wobbleLine({ seed: 77 + ni, x1: 0, y1: 3, x2: 200, y2: 3, amp: 1.6, step: 8 })} fill="none" stroke="var(--rs-scarlet)" strokeWidth="2" pathLength={1} />
                    </svg>
                  ) : null}
                  {burst && burst.date === n.date ? <Confetti key={burst.seed} seed={burst.seed} /> : null}
                </div>
                {open && pick ? (
                  <form className="rs-entry rs-calm" onSubmit={submit}>
                    <span aria-hidden="true" className="rs-paper rs-paper-cream" style={{ clipPath: jitterPolygonCss({ seed: 400 + ni, tear: 1.4, perSide: 20 }) }} />
                    <p className="rs-entry-title">
                      {t('book.entryTitle', { defaultValue: '{{date}}, {{seating}}, {{party}} at table', date: longDate(pick.date), seating: pick.seating, party: guests })}
                    </p>
                    <label className="rs-field">
                      <span className="rs-label">{t('book.formName', { defaultValue: 'Name' })}</span>
                      <span className="rs-control">
                        <Frame seed={51} />
                        <input value={name} onChange={(e) => setName(e.target.value)} required maxLength={80} autoComplete="name" />
                      </span>
                    </label>
                    <label className="rs-field">
                      <span className="rs-label">{t('book.formEmail', { defaultValue: 'Email' })}</span>
                      <span className="rs-control">
                        <Frame seed={52} />
                        <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} required maxLength={160} autoComplete="email" />
                      </span>
                    </label>
                    <label className="rs-field rs-field-wide">
                      <span className="rs-label">{t('book.formNote', { defaultValue: 'Allergies, or anything the kitchen should know' })}</span>
                      <span className="rs-control">
                        <Frame seed={53} />
                        <input value={note} onChange={(e) => setNote(e.target.value)} maxLength={500} />
                      </span>
                    </label>
                    {error ? (
                      <p role="alert" className="rs-alert">
                        <span aria-hidden="true">✕ </span>
                        {error}
                      </p>
                    ) : null}
                    <div className="rs-entry-actions">
                      <button type="submit" className="rs-btn rs-btn-solid" disabled={sending}>
                        <Frame seed={54} />
                        <span className="rs-btn-face">
                          {sending ? t('book.formSending', { defaultValue: 'Writing you in…' }) : t('book.formSubmit', { defaultValue: 'Take the table' })}
                        </span>
                      </button>
                      <button type="button" className="rs-linkbtn" onClick={() => setPick(null)}>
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
          <p className="rs-note">{t('book.formNightFull', { defaultValue: 'Fully booked — try another night.' })}</p>
        ) : null}
        {error && !pick ? (
          <p role="alert" className="rs-alert">
            <span aria-hidden="true">✕ </span>
            {error}
          </p>
        ) : null}
        <p className="rs-tally-key">
          <Tally taken={7} seed={42} />
          <span>{t('book.tallyKey', { defaultValue: 'Every stroke is a seat taken. A struck gate is five. Twenty-two seats a seating.' })}</span>
        </p>
      </div>

      {tables}

      <section className="rs-next" aria-labelledby="rp-next">
        <h3 id="rp-next" className="rs-next-title">
          {t('book.nextTitle', { defaultValue: 'The window after: {{month}}', month: monthName(window_.month) })}
        </h3>
        <p className="rs-closed-line">{t('book.opensOn', { defaultValue: 'Opens {{date}}, 09:00', date: opensText })}</p>
        <ul className="rs-chips">
          {nextNights.map((date, i) => {
            const d = shortDate(date);
            const nd = nameDay(date);
            return (
              <li key={date} style={{ '--tilt': `${((i * 41) % 9) - 4}deg` } as CSSProperties} data-paper={i % 4}>
                <span aria-hidden="true" className="rs-chip-shape" style={{ clipPath: jitterPolygonCss({ seed: 500 + i, tear: 3, perSide: 8 }) }} />
                <span className="rs-date-n">{d.day}</span> <span className="rs-date-w">{d.weekday}</span>
                {nd.names[0] ? (
                  <span className="rs-chip-name" lang="sv">
                    {nd.names[0]}
                  </span>
                ) : null}
              </li>
            );
          })}
        </ul>
      </section>
    </div>
  );
}
