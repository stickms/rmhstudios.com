/**
 * /rmh-fashion/appointments — the three salons and the fitting book.
 *
 * The salons and the booking are fiction, and the page says so: the form validates and confirms in the page and
 * sends nothing anywhere (no request, no storage). `?salon=` preselects a salon.
 */
import { useState } from 'react';
import type { FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { PageHero } from './shared';
import { Bow, Cartouche, GiltFrame, Rosette } from './ornament';
import type { SalonId } from '@/lib/fashion/salons';
import { FashionPage } from './motion/FashionPage';

const KINDS = ['fitting', 'measure', 'walkthrough'] as const;
type Kind = (typeof KINDS)[number];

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

export default function AppointmentsPage({ salon }: { salon?: SalonId }) {
  const { t } = useTranslation('c-rmhfashion');
  const salons = useSalons();
  const [sent, setSent] = useState<null | { name: string; salon: string; kind: Kind; date: string }>(null);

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
    setSent({
      name: String(data.get('name') ?? ''),
      salon: salons.find((s) => s.id === salonId)?.name ?? salonId,
      kind: (KINDS as readonly string[]).includes(String(data.get('kind'))) ? (data.get('kind') as Kind) : 'fitting',
      date: String(data.get('date') ?? ''),
    });
  };

  return (
    <FashionPage>
      <PageHero
        kicker={t('footer.appointments', { defaultValue: 'Salons and appointments' })}
        title={t('book.title', { defaultValue: 'The fitting book' })}
        script={t('book.script', { defaultValue: 'Sur rendez-vous' })}
        lede={t('book.lede', {
          defaultValue:
            'Three salons, each with a fitting room, the dye book in cloth and a studio screen. Ask for a fitting, a made-to-measure consultation or a walkthrough of the studio.',
        })}
      />

      <section className="fsec" aria-labelledby="rmhf-salons">
        <div className="fwrap">
          <h2 id="rmhf-salons" className="f-title" data-rise>
            {t('book.salons-title', { defaultValue: 'The salons' })}
          </h2>
          <ul className="salons" data-rise="stagger">
            {salons.map((s, i) => (
              <li key={s.id}>
                <GiltFrame tone={(['mirror', 'celadon', 'silk'] as const)[i]} className="salon" as="article">
                  <Cartouche className="salon-city">{s.city}</Cartouche>
                  <h3 className="f-heading">{s.name}</h3>
                  <p className="f-body">{s.body}</p>
                  <p className="f-caption">{s.hours}</p>
                </GiltFrame>
              </li>
            ))}
          </ul>
        </div>
      </section>

      <Bow />

      <section className="fsec" aria-labelledby="rmhf-book">
        <div className="fwrap book-grid">
          <div className="book-intro">
            <Rosette className="book-rosette" />
            <h2 id="rmhf-book" className="f-title" data-rise>
              {t('book.form-title', { defaultValue: 'Request an appointment' })}
            </h2>
            <p className="f-body" data-rise>
              {t('book.form-note', {
                defaultValue:
                  'The salons are fictional, and so is this book: the form checks what you enter and confirms on this page, and sends nothing anywhere.',
              })}
            </p>
          </div>
          <GiltFrame tone="ivory" className="book-frame">
            {sent ? (
              <div className="book-done" role="status">
                <p className="f-script">{t('book.done-script', { defaultValue: 'Merci' })}</p>
                <h3 className="f-heading">
                  {t('book.done-title', { defaultValue: 'Your request is written in the book, {{name}}.', name: sent.name })}
                </h3>
                <p className="f-body">
                  {t('book.done-body', {
                    defaultValue: '{{kind}} at the {{salon}} on {{date}}. Nothing was sent: this booking exists only on this page.',
                    kind: kindLabel(sent.kind),
                    salon: sent.salon,
                    date: sent.date,
                  })}
                </p>
                <button type="button" className="fcta fcta-line" onClick={() => setSent(null)}>
                  <span>{t('book.again', { defaultValue: 'Make another request' })}</span>
                </button>
              </div>
            ) : (
              <form className="book-form" onSubmit={onSubmit} noValidate>
                <label className="field">
                  <span>{t('book.name', { defaultValue: 'Your name' })}</span>
                  <input name="name" required autoComplete="name" />
                </label>
                <label className="field">
                  <span>{t('book.email', { defaultValue: 'Email' })}</span>
                  <input name="email" type="email" required autoComplete="email" />
                </label>
                <label className="field">
                  <span>{t('book.salon', { defaultValue: 'Salon' })}</span>
                  <select name="salon" defaultValue={salon ?? 'galerie'}>
                    {salons.map((s) => (
                      <option key={s.id} value={s.id}>
                        {t('book.salon-option', { defaultValue: '{{name}}, {{city}}', name: s.name, city: s.city })}
                      </option>
                    ))}
                  </select>
                </label>
                <fieldset className="field field-set">
                  <legend>{t('book.kind', { defaultValue: 'What it is for' })}</legend>
                  {KINDS.map((k, i) => (
                    <label key={k} className="choice">
                      <input type="radio" name="kind" value={k} defaultChecked={i === 0} />
                      <span>{kindLabel(k)}</span>
                    </label>
                  ))}
                </fieldset>
                <label className="field">
                  <span>{t('book.date', { defaultValue: 'Preferred date' })}</span>
                  <input name="date" type="date" required />
                </label>
                <label className="field">
                  <span>{t('book.notes', { defaultValue: 'Anything we should know (optional)' })}</span>
                  <textarea name="notes" rows={3} />
                </label>
                <button type="submit" className="fcta fcta-gilt">
                  <span>{t('book.submit', { defaultValue: 'Write it in the book' })}</span>
                </button>
              </form>
            )}
          </GiltFrame>
        </div>
      </section>
    </FashionPage>
  );
}
