/**
 * Contact and access. The request is a call slip: five lines to fill in. Beside it an envelope shows, through its
 * glassine window, the first lines of the message the slip will write. Submitting opens the reader's mail app with the
 * message composed (nothing is sent from the page and no request leaves it). Direct addresses sit below for anyone
 * without a mail app.
 */
import { useState } from 'react';
import type { FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { SpikeRule } from '../SpikeRule';
import { ACCESS_EMAIL, CAREERS_EMAIL } from '../shared';
import './contact.css';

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

  const lines = FIELDS.filter((f) => values[f].trim()).map((f) => `${labels[f]}: ${values[f].trim()}`);

  return (
    <AiPage id="contact" ground="paper" className="ct">
      <div className="ct-stage">
        <header className="ct-head">
          <p className="ct-kicker">{t('contact.kicker', { defaultValue: 'Call slip' })}</p>
          <h1 className="ct-title">{t('contact.hero.title', { defaultValue: 'Request access' })}</h1>
          <SpikeRule />
          <p className="ct-lede">
            {t('contact.hero.line', {
              defaultValue:
                'Early access to the Emulator is open to labs and companies that run spiking-network or compartmental simulations. Tell us what you would simulate first.',
            })}
          </p>
        </header>

        <section className="ct-slip" aria-labelledby="form-h">
          <h2 className="ct-h2" id="form-h">
            {t('contact.form.title', { defaultValue: 'Your request' })}
          </h2>
          <form className="ct-form" onSubmit={onSubmit}>
            {FIELDS.map((f, i) => (
              <label key={f} className="ct-field">
                <span className="ct-field-label">
                  <span className="ct-field-n" aria-hidden="true">
                    {i + 1}
                  </span>
                  {labels[f]}
                </span>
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
            <p className="ct-small">
              {t('contact.form.note', {
                defaultValue: 'Sending opens your mail app with the message written out. Nothing is sent from this page.',
              })}
            </p>
            <button type="submit" className="ct-submit ai-btn">
              {t('contact.form.submit', { defaultValue: 'Write the email' })}
            </button>
            {opened ? (
              <p className="ct-done" role="status">
                {t('contact.form.done', {
                  defaultValue:
                    'Your mail app should have opened with the message ready. If it did not, write to us directly at',
                })}{' '}
                <a className="ct-link" href={`mailto:${ACCESS_EMAIL}`}>
                  {ACCESS_EMAIL}
                </a>
                .
              </p>
            ) : null}
          </form>
        </section>

        <aside className="ct-env" aria-label={t('contact.env.label', { defaultValue: 'Preview of the message' })}>
          <div className="ct-envelope" data-sent={opened ? '' : undefined}>
            <p className="ct-env-to" dir="ltr">
              {ACCESS_EMAIL}
            </p>
            <div className="ct-window" aria-live="off">
              <p className="ct-win-subject">{subject}</p>
              {lines.length ? (
                lines.slice(0, 4).map((l) => (
                  <p key={l} className="ct-win-line" dir="auto">
                    {l}
                  </p>
                ))
              ) : (
                <p className="ct-win-line ct-win-empty">
                  {t('contact.env.empty', { defaultValue: 'The message appears here as you write.' })}
                </p>
              )}
            </div>
            {opened ? (
              <span className="ct-stamp">{t('contact.env.stamp', { defaultValue: 'Sent to your mail app' })}</span>
            ) : null}
          </div>
        </aside>

        <section className="ct-direct" aria-labelledby="direct-h">
          <h2 className="ct-h2" id="direct-h">
            {t('contact.direct.title', { defaultValue: 'Or write directly' })}
          </h2>
          <dl className="ct-facts">
            <div>
              <dt>{t('contact.direct.access', { defaultValue: 'Access and partnerships' })}</dt>
              <dd>
                <a className="ct-link" href={`mailto:${ACCESS_EMAIL}`}>
                  {ACCESS_EMAIL}
                </a>
              </dd>
            </div>
            <div>
              <dt>{t('contact.direct.careers', { defaultValue: 'Careers' })}</dt>
              <dd>
                <a
                  className="ct-link"
                  href={`mailto:${CAREERS_EMAIL}?subject=Careers%20%E2%80%94%20Adaptive%20Intelligence`}
                >
                  {CAREERS_EMAIL}
                </a>
              </dd>
            </div>
            <div>
              <dt>{t('contact.direct.safety', { defaultValue: 'Claims and corrections' })}</dt>
              <dd>
                <a className="ct-link" href={`mailto:${ACCESS_EMAIL}?subject=Adaptive%20Intelligence%20correction`}>
                  {ACCESS_EMAIL}
                </a>
              </dd>
            </div>
          </dl>
        </section>
      </div>
    </AiPage>
  );
}
