/**
 * Contact: a pretend inquiry form on the dark system. Submitting shows a
 * confirmation and makes no network request. `?type=` preselects the inquiry.
 * The form renders in server HTML; labels are visible; controls are 44px on touch.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from '@tanstack/react-router';
import { PageHero, SectionRule } from './shared';
import { Rise } from './motion/Rise';
import { Still } from './motion/Still';

export const INQUIRY_TYPES = [
  'General',
  'Special Operations',
  'Intelligence',
  'Influence',
  'Protective Services',
  'Sovereign Solutions',
  'Selection',
  'Media',
] as const;

export function ContactPage({ initialType }: { initialType?: string }) {
  const { t } = useTranslation('c-rmh-pmc');
  const [type, setType] = useState<string>(
    initialType && (INQUIRY_TYPES as readonly string[]).includes(initialType) ? initialType : 'General',
  );
  const [sent, setSent] = useState(false);

  const onSubmit = (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    setSent(true);
    e.currentTarget.reset();
    setType('General');
  };

  return (
    <>
      <PageHero
        media="command"
        title={t('open-a-channel-heading', { defaultValue: 'Open a channel.' })}
        line={t('contact-lede', { defaultValue: 'Tell us what you need protected, secured or understood and we will route it to the desk that owns it. Every engagement begins with vetting. Nothing is taken on without it.' })}
      />

      <section className="wrap sec contact-body">
        <Rise className="contact-stations">
          <h2 className="t-heading">{t('stations-desig', { defaultValue: 'Stations' })}</h2>
          <dl className="contact-list">
            <div className="contact-row">
              <dt className="t-heading">{t('ops-center-title', { defaultValue: 'Operations Centre' })}</dt>
              <dd className="t-body">{t('ops-center-desc', { defaultValue: 'Undisclosed location. Manned 24/7. Standby liaison for active clients.' })}</dd>
            </div>
            <div className="contact-row">
              <dt className="t-heading">{t('reg-office-title', { defaultValue: 'Registered Office' })}</dt>
              <dd className="t-body">RMH PMC (Holdings) Ltd., Dubai International Financial Centre, United Arab Emirates</dd>
            </div>
            <div className="contact-row">
              <dt className="t-heading">{t('selection-recruiting-title', { defaultValue: 'Selection' })}</dt>
              <dd className="t-body">
                {t('selection-recruiting-desc', { defaultValue: 'By referral and direct application. Cleared candidates only.' })} select@rmhpmc.example
              </dd>
            </div>
            <div className="contact-row">
              <dt className="t-heading">{t('media-affairs-title', { defaultValue: 'Media & Public Affairs' })}</dt>
              <dd className="t-body">{t('media-affairs-desc', { defaultValue: 'On-record inquiries only. Statements are issued by the Department of Propaganda.' })} press@rmhpmc.example</dd>
            </div>
          </dl>
          <p className="t-small">{t('station-note', { defaultValue: 'Detailed station locations, callsigns and secure channels are shared after vetting.' })}</p>
        </Rise>

        <div className="contact-formwrap">
          <h2 className="t-heading">{t('open-channel-desig', { defaultValue: 'Open a channel' })}</h2>
          <p className={`contact-success t-heading${sent ? ' show' : ''}`} id="form-success" role="status" hidden={!sent}>
            {t('form-success-msg', { defaultValue: 'Channel opened. A member of our liaison staff will be in touch. We already know where you are.' })}
          </p>
          <form id="inquiry-form" className="contact-form" noValidate onSubmit={onSubmit}>
            <div className="field">
              <label htmlFor="inquiry-type">{t('inquiry-type-label', { defaultValue: 'Inquiry type' })}</label>
              <select id="inquiry-type" name="inquiry-type" required value={type} onChange={(e) => setType(e.target.value)}>
                {INQUIRY_TYPES.map((x) => (
                  <option key={x} value={x}>
                    {x}
                  </option>
                ))}
              </select>
            </div>
            <div className="field-row">
              <div className="field">
                <label htmlFor="name">{t('full-name-label', { defaultValue: 'Full name' })}</label>
                <input id="name" name="name" type="text" autoComplete="name" required />
              </div>
              <div className="field">
                <label htmlFor="org">{t('organization-label', { defaultValue: 'Organization' })}</label>
                <input id="org" name="org" type="text" autoComplete="organization" />
              </div>
            </div>
            <div className="field-row">
              <div className="field">
                <label htmlFor="email">{t('email-label', { defaultValue: 'Email' })}</label>
                <input id="email" name="email" type="email" autoComplete="email" required />
              </div>
              <div className="field">
                <label htmlFor="theater">{t('theater-label', { defaultValue: 'Country or theatre of operation' })}</label>
                <input id="theater" name="theater" type="text" autoComplete="country-name" required />
              </div>
            </div>
            <div className="field">
              <label htmlFor="message">{t('brief-us-label', { defaultValue: 'Brief us' })}</label>
              <textarea
                id="message"
                name="message"
                rows={6}
                required
                placeholder={t('message-placeholder', { defaultValue: "Outline the task, the environment and your timeline. Share only what you're comfortable sending unencrypted." })}
              />
            </div>
            <div>
              <button className="cta cta-ink" type="submit">
                {t('submit-btn', { defaultValue: 'Open channel' })}
              </button>
            </div>
            <p className="t-small">
              {t('form-disclaimer', { defaultValue: 'Submissions are screened before any reply. Do not transmit classified or operationally sensitive detail until a secure line is established. RMH PMC reserves the right to decline any inquiry without explanation.' })}
            </p>
            <p className="t-small">
              {t('form-existing-contact', { defaultValue: 'Already in contact with a desk? Continue through your assigned liaison.' })}{' '}
              <Link className="link-draw" to={'/rmh-pmc/capabilities' as '/rmh-pmc'}>
                {t('review-capabilities', { defaultValue: 'Review capabilities' })}
              </Link>
            </p>
          </form>
        </div>
      </section>

      <SectionRule />
      <section className="contact-still">
        <Still media="still-contact" ratio="21 / 9" />
      </section>
    </>
  );
}

export default ContactPage;
