/**
 * Reservations: the book itself. One open month ruled into nights and seatings with the seats as tally marks
 * (BookingLedger.tsx), and in the margin the facts of a booking and the five house rules.
 * The book is one lilac card laid on the steel; the margin sits outside it. Besley for the dates. The form is a working one over `/api/services/rebar-reservations`.
 */
import { useTranslation } from 'react-i18next';
import { JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/prices';
import { policyText } from './copy';
import { BookingLedger } from './BookingLedger';
import { useKronor } from './shared';

/** House rules, in the order they are worth reading. Words are in `copy.ts`. */
const POLICY_IDS = ['allergies', 'lateness', 'children', 'photographs', 'floor'] as const;

export function ReservationsPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();

  const facts: [string, string][] = [
    [t('book.nights', { defaultValue: 'Nights' }), t('book.nightsValue', { defaultValue: 'Wednesday – Saturday' })],
    [t('book.seatings', { defaultValue: 'Seatings' }), '17:30 · 20:45'],
    [t('book.atTable', { defaultValue: 'At table' }), t('book.atTableValue', { defaultValue: '2 h 50 min' })],
    [t('book.wine', { defaultValue: 'Wine pairing' }), kr(WINE_PAIRING_SEK)],
    [t('book.juice', { defaultValue: 'Juice pairing' }), kr(JUICE_PAIRING_SEK)],
    [t('book.telephone', { defaultValue: 'Telephone' }), '+46 31 18 14 63'],
  ];

  return (
    <div className="rp-page rp-site rp-p-res">
      <header className="rp-res-head">
        <div className="rp-rule" aria-hidden="true" />
        <div className="rp-res-titles">
          <p className="rp-kicker">{t('book.eyebrow', { defaultValue: 'Reservations' })}</p>
          <h1 className="rp-res-title">{t('book.pageTitle', { defaultValue: 'Take a table.' })}</h1>
          <p className="rp-res-lede">{t('book.opens', { defaultValue: 'Bookings open on the first of each month at 09:00 CET, for the month after next.' })}</p>
        </div>
        <p className="rp-price">
          <span className="rp-price-n">
            <bdi>{kr(MENU_PRICE_SEK)}</bdi>
          </span>
          <span className="rp-kicker">{t('book.perGuest', { defaultValue: 'Per guest · nine courses' })}</span>
        </p>
      </header>

      <div className="rp-res-body">
        <section className="rp-res-main rp-card" aria-labelledby="rp-book">
          <h2 id="rp-book" className="rp-sr">
            {t('book.cta', { defaultValue: 'Request a table' })}
          </h2>
          <BookingLedger />
        </section>

        <aside className="rp-margin">
          <dl className="rp-mfacts">
            {facts.map(([label, value]) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>
                  <bdi>{value}</bdi>
                </dd>
              </div>
            ))}
          </dl>
          <p>
            {t('book.large', { defaultValue: 'For more than six, or to take the whole room, write to us:' })}{' '}
            <a href="mailto:bord@rebarochrutabaga.se" className="rp-mail">
              bord@rebarochrutabaga.se
            </a>
          </p>
          <p>
            {t('book.signedIn', {
              defaultValue:
                'You do not need an account to book. If you are signed in to RMH Studios, the table also appears in your notifications with a calendar file, and you can release it here.',
            })}
          </p>
        </aside>
        <section aria-labelledby="rp-rules" className="rp-rules">
          <h2 id="rp-rules" className="rp-kicker">
            {t('book.rulesTitle', { defaultValue: 'Five rules, briefly.' })}
          </h2>
          <ol>
            {POLICY_IDS.map((id) => {
              const p = policyText(id, t);
              return (
                <li key={id}>
                  <h3>{p.title}</h3>
                  <p>{p.body}</p>
                </li>
              );
            })}
          </ol>
        </section>
      </div>
    </div>
  );
}
