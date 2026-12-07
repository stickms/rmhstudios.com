/**
 * The book: the form that takes a table against `/api/services/rebar-reservations`
 * (W1), restyled for the banquet site. The behaviour is unchanged: it loads the
 * open month's nights with seats left, keeps the chosen seating valid as the
 * night and party change, posts the booking, and reads a refusal's `reason`
 * (`already-booked`, `full`). Above `MAX_PARTY_SIZE` the guest is sent to the
 * email address, which was always the right path for a large party.
 *
 * New here: a signed-in guest's own tables (the `mine` list the endpoint has
 * always returned) are shown under the form, each with a cancel.
 *
 * It does not use `components/ui/`: the site's own controls carry the main
 * site's `--site-*` material, and this is a different house.
 */
import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { MAX_PARTY_SIZE } from '@/lib/rebar-rutabaga/booking';
import { api } from '@/lib/contract/client';
import { HttpError, errorField } from '@/lib/http';
import { bookRebarTableApi, cancelRebarTableApi, getRebarAvailabilityApi } from '@/lib/rebar-rutabaga/booking.contract';
import type { Availability, BookingResult } from '@/lib/rebar-rutabaga/booking.server';
import { PeelRule } from './ornament';

export function BookingForm() {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');

  const [availability, setAvailability] = useState<Availability | null>(null);
  const [mine, setMine] = useState<BookingResult[]>([]);
  const [date, setDate] = useState('');
  const [seating, setSeating] = useState<string>('');
  const [partySize, setPartySize] = useState(2);
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const [note, setNote] = useState('');
  const [sending, setSending] = useState(false);
  const [booked, setBooked] = useState<BookingResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [cancelling, setCancelling] = useState<string | null>(null);

  useEffect(() => {
    if (availability) return;
    api(getRebarAvailabilityApi)
      .then((d) => {
        setAvailability(d.availability);
        setMine(d.mine);
        const first = d.availability.nights[0];
        if (first) setDate(first.date);
      })
      .catch((e: unknown) => {
        // A refusal leaves the form without a calendar and without a message, as before.
        if (e instanceof HttpError) return;
        setError(t('book.formError', { defaultValue: 'The book is not answering. Try the email below.' }));
      });
  }, [availability, t]);

  const night = availability?.nights.find((n) => n.date === date) ?? null;

  // Keep the chosen seating valid as the night changes: a seating that was
  // available on Thursday may be full on Friday.
  useEffect(() => {
    if (!night) return;
    const usable = night.seatings.filter((s) => s.seatsLeft >= partySize);
    if (!usable.some((s) => s.seating === seating)) setSeating(usable[0]?.seating ?? '');
  }, [night, partySize, seating]);

  const longDate = useCallback(
    (iso: string) =>
      new Date(`${iso}T12:00:00Z`).toLocaleDateString(i18n.language, { weekday: 'long', day: 'numeric', month: 'long' }),
    [i18n.language],
  );

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setSending(true);
    setError(null);
    try {
      const body = await api(bookRebarTableApi, {
        body: { serviceDate: date, seating, partySize, name, email, note: note || undefined },
      });
      setBooked(body);
    } catch (e) {
      const reason = errorField<{ reason?: string }>(e, 'detail')?.reason;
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

  const tables =
    mine.length > 0 ? (
      <div className="rr-mine">
        <h3 className="rr-label">{t('book.mineTitle', { defaultValue: 'Your tables' })}</h3>
        {mine.map((b) => (
          <div key={b.id} className="rr-mine-row">
            <span>
              {t('book.formDoneLine', {
                defaultValue: '{{party}} guests, {{date}}, {{seating}}',
                party: b.partySize,
                date: longDate(b.serviceDate),
                seating: b.seating,
              })}
            </span>
            <button type="button" className="rr-btn rr-btn-line" disabled={cancelling === b.id} onClick={() => void cancel(b.id)}>
              {cancelling === b.id
                ? t('book.cancelling', { defaultValue: 'Releasing…' })
                : t('book.cancel', { defaultValue: 'Release this table' })}
            </button>
          </div>
        ))}
      </div>
    ) : null;

  if (booked) {
    return (
      <div className="rr-done" role="status">
        <p className="rr-label">{t('book.formDone', { defaultValue: 'The table is yours' })}</p>
        <p className="rr-title">
          {t('book.formDoneLine', {
            defaultValue: '{{party}} guests, {{date}}, {{seating}}',
            party: booked.partySize,
            date: longDate(booked.serviceDate),
            seating: booked.seating,
          })}
        </p>
        <p className="rr-body">
          {t('book.formDoneNote', {
            defaultValue: 'A confirmation is on its way. Tell us about allergies when you arrive, or reply to it.',
          })}
        </p>
        {tables}
      </div>
    );
  }

  const usableSeatings = night?.seatings.filter((s) => s.seatsLeft >= partySize) ?? [];

  return (
    <>
      <form onSubmit={submit} className="rr-form">
        <p className="rr-label" aria-live="polite">
          {availability
            ? t('book.formMonth', {
                defaultValue: 'Now taking {{month}}',
                month: new Date(`${availability.month}-01T12:00:00Z`).toLocaleDateString(i18n.language, { month: 'long', year: 'numeric' }),
              })
            : t('book.formLoading', { defaultValue: 'Opening the book…' })}
        </p>
        <PeelRule className="rr-form-rule" />

        <div className="rr-form-grid">
          <label className="rr-field">
            <span>{t('book.formDate', { defaultValue: 'Night' })}</span>
            <select value={date} onChange={(e) => setDate(e.target.value)} className="rr-input" required>
              {(availability?.nights ?? []).map((n) => (
                <option key={n.date} value={n.date}>
                  {longDate(n.date)}
                </option>
              ))}
            </select>
          </label>

          <label className="rr-field">
            <span>{t('book.formGuests', { defaultValue: 'Guests' })}</span>
            <select value={partySize} onChange={(e) => setPartySize(Number(e.target.value))} className="rr-input" required>
              {Array.from({ length: MAX_PARTY_SIZE }, (_, i) => i + 1).map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </select>
          </label>

          <fieldset className="rr-fieldset rr-form-wide">
            <legend>{t('book.formSeating', { defaultValue: 'Seating' })}</legend>
            <div className="rr-seatings">
              {(night?.seatings ?? []).map((s) => {
                const full = s.seatsLeft < partySize;
                return (
                  <label key={s.seating} className="rr-seat" data-full={full ? 'true' : 'false'}>
                    <input
                      type="radio"
                      name="seating"
                      value={s.seating}
                      checked={seating === s.seating}
                      onChange={() => setSeating(s.seating)}
                      disabled={full}
                    />
                    {s.seating}
                  </label>
                );
              })}
              {night && usableSeatings.length === 0 && (
                <span className="rr-small">{t('book.formNightFull', { defaultValue: 'Fully booked — try another night.' })}</span>
              )}
            </div>
          </fieldset>

          <label className="rr-field">
            <span>{t('book.formName', { defaultValue: 'Name' })}</span>
            <input value={name} onChange={(e) => setName(e.target.value)} className="rr-input" required maxLength={80} autoComplete="name" />
          </label>

          <label className="rr-field">
            <span>{t('book.formEmail', { defaultValue: 'Email' })}</span>
            <input
              type="email"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              className="rr-input"
              required
              maxLength={160}
              autoComplete="email"
            />
          </label>

          <label className="rr-field rr-form-wide">
            <span>{t('book.formNote', { defaultValue: 'Allergies, or anything the kitchen should know' })}</span>
            <input value={note} onChange={(e) => setNote(e.target.value)} className="rr-input" maxLength={500} />
          </label>
        </div>

        {error && (
          <p role="alert" className="rr-alert">
            {error}
          </p>
        )}

        <div>
          <button type="submit" className="rr-btn rr-btn-gilt" disabled={sending || !seating || !date}>
            {sending ? t('book.formSending', { defaultValue: 'Writing you in…' }) : t('book.formSubmit', { defaultValue: 'Take the table' })}
          </button>
        </div>
      </form>
      {tables}
    </>
  );
}
