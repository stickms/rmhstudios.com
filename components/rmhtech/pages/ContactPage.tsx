/**
 * Contact and access, composed from the page kit (kit.tsx): a centred launch line, then the request as two tiles, the
 * five fields in a white tile and, beside it on the stage, a preview of the message the fields will write. Submitting
 * opens the reader's mail app with the message composed (nothing is sent from the page and no request leaves it). The
 * direct addresses close the page as large ruled rows on the stage, for anyone without a mail app.
 */
import { useState } from 'react';
import type { FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { AiPage } from '../Shell';
import { Band, Hero, RowInner, Rows, SectionHead } from '../kit';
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
      <Band ground="paper" width="wide" className="ct-open" labelledBy="ai-h1">
        <Hero
          eyebrow={t('contact.eyebrow', { defaultValue: 'Early access' })}
          title={t('contact.hero.title', { defaultValue: 'Request access' })}
          turn={t('contact.hero.turn', { defaultValue: 'to the Emulator.' })}
          lede={t('contact.hero.line', {
            defaultValue:
              'Early access to the Emulator is open to labs and companies that run spiking-network or compartmental simulations. Tell us what you would simulate first.',
          })}
        />
      </Band>

      <Band ground="paper" width="wide" className="ct-band" tight>
        <div className="ai-tiles ct-grid">
          <section className="ai-tile ct-slip" data-span="7" aria-labelledby="form-h" data-rise="">
            <h2 className="ct-h2" id="form-h">
              {t('contact.form.title', { defaultValue: 'Your request' })}
            </h2>
            <form className="ct-form" onSubmit={onSubmit}>
              {FIELDS.map((f) => (
                <label key={f} className="ct-field">
                  <span className="ct-field-label">{labels[f]}</span>
                  {f === 'use' || f === 'data' ? (
                    /* ui-handrolled-ok: the keynote scheme's field; the site Textarea follows the site theme */
                    <textarea
                      name={f}
                      rows={f === 'use' ? 4 : 2}
                      dir="auto"
                      value={values[f]}
                      required={f === 'use'}
                      onChange={(e) => setValues((v) => ({ ...v, [f]: e.target.value }))}
                    />
                  ) : (
                    /* ui-handrolled-ok: the keynote scheme's field; the site Input follows the site theme */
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
              {/* ui-handrolled-ok: the keynote scheme's blue pill; the site Button follows the site theme */}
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

          <aside
            className="ai-tile ct-env"
            data-span="5"
            data-tone="stage"
            data-rise=""
            aria-labelledby="ct-env-h"
          >
            <div className="ct-envelope" data-sent={opened ? '' : undefined}>
              <p id="ct-env-h" className="ct-env-label">
                {t('contact.env.label', { defaultValue: 'Preview of the message' })}
              </p>
              <div className="ct-env-head">
                <p className="ct-env-to" dir="ltr">
                  {ACCESS_EMAIL}
                </p>
                {opened ? (
                  <span className="ct-stamp">{t('contact.env.stamp', { defaultValue: 'Sent to your mail app' })}</span>
                ) : null}
              </div>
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
            </div>
          </aside>
        </div>
      </Band>

      <Band ground="screen" width="base" className="ct-direct" labelledBy="direct-h">
        <SectionHead id="direct-h" title={t('contact.direct.title', { defaultValue: 'Or write directly' })} />
        <Rows>
          <li data-rise="">
            <a className="ai-row" href={`mailto:${ACCESS_EMAIL}`}>
              <RowInner
                title={t('contact.direct.access', { defaultValue: 'Access and partnerships' })}
                meta={<span dir="ltr">{ACCESS_EMAIL}</span>}
              />
            </a>
          </li>
          <li data-rise="">
            <a className="ai-row" href={`mailto:${CAREERS_EMAIL}?subject=Careers%20%E2%80%94%20Adaptive%20Intelligence`}>
              <RowInner
                title={t('contact.direct.careers', { defaultValue: 'Careers' })}
                meta={<span dir="ltr">{CAREERS_EMAIL}</span>}
              />
            </a>
          </li>
          <li data-rise="">
            <a className="ai-row" href={`mailto:${ACCESS_EMAIL}?subject=Adaptive%20Intelligence%20correction`}>
              <RowInner
                title={t('contact.direct.safety', { defaultValue: 'Claims and corrections' })}
                meta={<span dir="ltr">{ACCESS_EMAIL}</span>}
              />
            </a>
          </li>
        </Rows>
      </Band>
    </AiPage>
  );
}
