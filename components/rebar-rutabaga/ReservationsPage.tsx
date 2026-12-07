/**
 * Reservations: the price as a headline, the book itself (a working form over
 * `/api/services/rebar-reservations`), the facts of a booking, and the house
 * rules. Nothing on this page pins: it is a form, and a form holds still.
 */
import { useTranslation } from 'react-i18next';
import { ArrowUpRight } from 'lucide-react';
import { JUICE_PAIRING_SEK, MENU_PRICE_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/prices';
import { policyText } from './copy';
import { BookingForm } from './BookingForm';
import { Frame } from './ornament';
import { PageHead, SectionHead, useKronor } from './shared';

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
    <>
      <PageHead
        kicker={t('book.eyebrow', { defaultValue: 'Reservations' })}
        title={t('book.pageTitle', { defaultValue: 'Take a table.' })}
        lede={t('book.opens', { defaultValue: 'Bookings open on the first of each month at 09:00 CET, for the month after next.' })}
        aside={
          <div style={{ textAlign: 'center' }}>
            <p className="rr-price">{kr(MENU_PRICE_SEK)}</p>
            <p className="rr-small" style={{ marginBlockStart: 8 }}>
              {t('book.perGuest', { defaultValue: 'Per guest · nine courses' })}
            </p>
          </div>
        }
      />

      <section className="rr-section rr-section-tight" aria-labelledby="rr-book">
        <div className="rr-wrap rr-split rr-split-flip">
          <Frame>
            <h2 id="rr-book" className="rr-title" style={{ marginBlockEnd: 18 }}>
              {t('book.cta', { defaultValue: 'Request a table' })}
            </h2>
            <BookingForm />
            <p className="rr-body" style={{ marginBlockStart: 28 }}>
              {t('book.large', { defaultValue: 'For more than six, or to take the whole room, write to us:' })}{' '}
              <a href="mailto:bord@rebarochrutabaga.se" className="rr-link" style={{ color: 'var(--rr-gilt-hi)' }}>
                bord@rebarochrutabaga.se
                <ArrowUpRight aria-hidden="true" style={{ width: 14, height: 14, marginInlineStart: 4, verticalAlign: 'middle' }} />
              </a>
            </p>
          </Frame>
          <div>
            <dl className="rr-facts">
              {facts.map(([label, value]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{value}</dd>
                </div>
              ))}
            </dl>
            <p className="rr-body" style={{ marginBlockStart: 22 }}>
              {t('book.signedIn', {
                defaultValue:
                  'You do not need an account to book. If you are signed in to RMH Studios, the table also appears in your notifications with a calendar file, and you can release it here.',
              })}
            </p>
          </div>
        </div>
      </section>

      <section className="rr-section" aria-labelledby="rr-rules">
        <div className="rr-wrap">
          <SectionHead id="rr-rules" kicker={t('book.house', { defaultValue: 'The house' })} title={t('book.rulesTitle', { defaultValue: 'Five rules, briefly.' })} />
          <div className="rr-grid rr-grid-3">
            {POLICY_IDS.map((id) => {
              const p = policyText(id, t);
              return (
                <div key={id} className="rr-panel" data-rr-rise="" style={{ borderBlockStart: '1px solid var(--rr-gilt-deep)', paddingBlockStart: 18 }}>
                  <h3 className="rr-heading">{p.title}</h3>
                  <p className="rr-body">{p.body}</p>
                </div>
              );
            })}
          </div>
        </div>
      </section>
    </>
  );
}
