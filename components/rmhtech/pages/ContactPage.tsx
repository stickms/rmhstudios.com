/**
 * Contact and access. The request form writes an email: submitting it opens the
 * reader's mail app with the message composed (nothing is sent from the page and
 * no request leaves it). Direct addresses sit beside it for anyone without a mail app.
 */
import { useState } from 'react';
import type { FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { ACCESS_EMAIL, CAREERS_EMAIL, PageHero, PlateHead } from '../shared';
import { Frame, PunchCard } from '../ornament/Specimens';
import { usePageMotion } from '../motion/usePageMotion';

const FIELDS = ['name', 'institution', 'role', 'data', 'use'] as const;
type Field = (typeof FIELDS)[number];

/** The `mailto:` URL the form opens, built from its fields. Exported for tests. */
export function accessMailto(values: Record<Field, string>, labels: Record<Field, string>, subject: string): string {
  const body = [
    'Hi Adaptive Intelligence team,',
    '',
    "I'd like early access to the Emulator.",
    '',
    ...FIELDS.map((f) => `${labels[f]}: ${values[f].trim()}`),
    '',
  ].join('\r\n');
  return `mailto:${ACCESS_EMAIL}?subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(body)}`;
}

export default function ContactPage() {
  const { t } = useTranslation('c-rmhtech');
  const ref = usePageMotion<HTMLDivElement>();
  const [values, setValues] = useState<Record<Field, string>>({
    name: '',
    institution: '',
    role: '',
    data: '',
    use: '',
  });
  const [opened, setOpened] = useState(false);
  const labels: Record<Field, string> = {
    name: t('contact.f.name', { defaultValue: 'Name' }),
    institution: t('contact.f.institution', { defaultValue: 'Institution or company' }),
    role: t('contact.f.role', { defaultValue: 'Role' }),
    data: t('contact.f.data', { defaultValue: 'The model you work with (type and rough size)' }),
    use: t('contact.f.use', { defaultValue: 'What you would simulate first' }),
  };
  const subject = t('contact.subject', { defaultValue: 'Request access — Adaptive Intelligence' });

  const onSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    window.location.href = accessMailto(values, labels, subject);
    setOpened(true);
  };

  return (
    <div ref={ref} className="k-page">
      <PageHero
        plate="XI"
        family="Epistola"
        title={t('contact.hero.title', { defaultValue: 'Request access' })}
        line={t('contact.hero.line', {
          defaultValue:
            'Early access to the Emulator is open to labs and companies that run spiking-network or compartmental simulations. Tell us what you would simulate first.',
        })}
        specimen={<PunchCard text="contact" className="k-phero-svg" />}
      />
      <section className="k-sec" aria-labelledby="form-h">
        <div className="k-wrap k-contact">
          <Frame className="k-form-frame">
            <h2 className="k-heading" id="form-h">
              {t('contact.form.title', { defaultValue: 'Your request' })}
            </h2>
            <form className="k-form" onSubmit={onSubmit}>
              {FIELDS.map((f) => (
                <label key={f} className="k-field">
                  <span className="k-field-label">{labels[f]}</span>
                  {f === 'use' || f === 'data' ? (
                    <textarea
                      name={f}
                      rows={f === 'use' ? 4 : 2}
                      dir="auto"
                      value={values[f]}
                      required={f === 'use'}
                      onChange={(e) => setValues((v) => ({ ...v, [f]: e.target.value }))}
                    />
                  ) : (
                    <input
                      name={f}
                      type="text"
                      dir="auto"
                      autoComplete={
                        f === 'name'
                          ? 'name'
                          : f === 'institution'
                            ? 'organization'
                            : f === 'role'
                              ? 'organization-title'
                              : 'off'
                      }
                      value={values[f]}
                      required={f === 'name'}
                      onChange={(e) => setValues((v) => ({ ...v, [f]: e.target.value }))}
                    />
                  )}
                </label>
              ))}
              <p className="k-small">
                {t('contact.form.note', {
                  defaultValue:
                    'Sending opens your mail app with the message written out. Nothing is sent from this page.',
                })}
              </p>
              <button type="submit" className="k-cta k-cta--lume">
                <span>{t('contact.form.submit', { defaultValue: 'Write the email' })}</span>
              </button>
              {opened ? (
                <p className="k-body k-form-done" role="status">
                  {t('contact.form.done', {
                    defaultValue:
                      'Your mail app should have opened with the message ready. If it did not, write to us directly at',
                  })}{' '}
                  <a className="k-link" href={`mailto:${ACCESS_EMAIL}`}>
                    {ACCESS_EMAIL}
                  </a>
                  .
                </p>
              ) : null}
            </form>
          </Frame>
          <div className="k-direct">
            <PlateHead
              id="direct-h"
              plate="I"
              family="Directum"
              title={t('contact.direct.title', { defaultValue: 'Or write directly' })}
            />
            <dl className="k-facts" data-stagger="">
              <div>
                <dt>{t('contact.direct.access', { defaultValue: 'Access and partnerships' })}</dt>
                <dd>
                  <a className="k-link" href={`mailto:${ACCESS_EMAIL}`}>
                    {ACCESS_EMAIL}
                  </a>
                </dd>
              </div>
              <div>
                <dt>{t('contact.direct.careers', { defaultValue: 'Careers' })}</dt>
                <dd>
                  <a
                    className="k-link"
                    href={`mailto:${CAREERS_EMAIL}?subject=Careers%20%E2%80%94%20Adaptive%20Intelligence`}
                  >
                    {CAREERS_EMAIL}
                  </a>
                </dd>
              </div>
              <div>
                <dt>{t('contact.direct.safety', { defaultValue: 'Claims and corrections' })}</dt>
                <dd>
                  <a className="k-link" href={`mailto:${ACCESS_EMAIL}?subject=Adaptive%20Intelligence%20correction`}>
                    {ACCESS_EMAIL}
                  </a>
                </dd>
              </div>
            </dl>
          </div>
        </div>
      </section>
    </div>
  );
}
