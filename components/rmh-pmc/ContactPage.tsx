/**
 * Contact: a pretend inquiry form on the dark system. Submitting shows a
 * confirmation and makes no network request (`method="post"` so a submit before
 * hydration cannot put personal data in the URL). `?type=` preselects the inquiry.
 * The form renders in server HTML; labels are visible; controls are 44px on touch.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Link } from '@tanstack/react-router';
import { PageHero, SectionRule } from './shared';
import { Rise } from './motion/Rise';
import { Still } from './motion/Still';
import type { PmcT } from './media-alt';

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

/** Option values are stable English identifiers (`?type=` uses them); labels go through t() as literal keys. */
export function inquiryLabel(t: PmcT, type: (typeof INQUIRY_TYPES)[number]): string {
  switch (type) {
    case 'General':
      return t('inquiry-general', { defaultValue: 'General' });
    case 'Special Operations':
      return t('inquiry-special-operations', { defaultValue: 'Special Operations' });
    case 'Intelligence':
      return t('inquiry-intelligence', { defaultValue: 'Intelligence' });
    case 'Influence':
      return t('inquiry-influence', { defaultValue: 'Influence' });
    case 'Protective Services':
      return t('inquiry-protective-services', { defaultValue: 'Protective Services' });
    case 'Sovereign Solutions':
      return t('inquiry-sovereign-solutions', { defaultValue: 'Sovereign Solutions' });
    case 'Selection':
      return t('inquiry-selection', { defaultValue: 'Selection' });
    case 'Media':
      return t('inquiry-media', { defaultValue: 'Media' });
  }
}

/**
 * What submitting does: stop the browser, show the confirmation, reset the form.
 * Pure of React and the network, so it is tested directly. Nothing is sent.
 */
export function handleInquirySubmit(
  e: { preventDefault: () => void; currentTarget: { reset: () => void; reportValidity?: () => boolean } },
  set: { setSent: (v: boolean) => void; setType: (v: string) => void },
) {
  e.preventDefault();
  // An incomplete form shows the browser's own prompts and confirms nothing.
  if (e.currentTarget.reportValidity && !e.currentTarget.reportValidity()) return;
  set.setSent(true);
  e.currentTarget.reset();
  set.setType('General');
}

export function ContactPage({ initialType }: { initialType?: string }) {
  const { t } = useTranslation('c-rmh-pmc');
  const [type, setType] = useState<string>(
    initialType && (INQUIRY_TYPES as readonly string[]).includes(initialType) ? initialType : 'General',
  );
  const [sent, setSent] = useState(false);

  const statusRef = useRef<HTMLParagraphElement>(null);
  // Moving focus to the confirmation announces it and scrolls it into view, with no rAF.
  useEffect(() => {
    if (sent) statusRef.current?.focus();
  }, [sent]);
  const onSubmit = (e: React.FormEvent<HTMLFormElement>) => handleInquirySubmit(e, { setSent, setType });

  return (
    <>
      <PageHero
        media="pg-contact"
        title={t('open-a-channel-heading-v2', { defaultValue: 'Report for vetting.' })}
        line={t('contact-lede-v3', { defaultValue: 'Tell us what needs protecting, securing or understanding. The right desk takes it. Every engagement begins with vetting, and vetting is not a conversation. Bring ID. Stand up straight.' })}
      />

      <section className="wrap sec contact-body">
        <Rise className="contact-stations">
          <h2 className="t-heading">{t('stations-desig', { defaultValue: 'Stations' })}</h2>
          <dl className="contact-list">
            <div className="contact-row">
              <dt className="t-heading">{t('ops-center-title-v3', { defaultValue: 'Operations centre' })}</dt>
              <dd className="t-body">{t('ops-center-desc-v3', { defaultValue: 'Undisclosed location. Manned 24/7 by warriors who sleep in boots. Do not drop by.' })}</dd>
            </div>
            <div className="contact-row">
              <dt className="t-heading">{t('reg-office-title-v2', { defaultValue: 'Registered office' })}</dt>
              <dd className="t-body">
                {t('reg-office-address', { defaultValue: 'RMH PMC (Holdings) Ltd., Dubai International Financial Centre, United Arab Emirates' })}
              </dd>
            </div>
            <div className="contact-row">
              <dt className="t-heading">{t('selection-recruiting-title-v2', { defaultValue: 'Selection' })}</dt>
              <dd className="t-body">
                {t('selection-recruiting-desc-v4', { defaultValue: 'Referral or direct application. Tier-one service or an agency career. Cleared.' })}{' '}
                {t('selection-email', { defaultValue: 'select@rmhpmc.example' })}
              </dd>
            </div>
            <div className="contact-row">
              <dt className="t-heading">{t('media-affairs-title-v2', { defaultValue: 'Media and public affairs' })}</dt>
              <dd className="t-body">{t('media-affairs-desc-v3', { defaultValue: 'Questions are noted, not answered. Statements come from the Department of Propaganda, never wrong.' })}{' '}
                {t('press-email', { defaultValue: 'press@rmhpmc.example' })}</dd>
            </div>
          </dl>
          <p className="t-small">{t('station-note-v3', { defaultValue: 'Station locations, callsigns and secure channels follow vetting. Asking twice counts against you.' })}</p>
        </Rise>

        <div className="contact-formwrap">
          <p ref={statusRef} className={`contact-success t-heading${sent ? ' show' : ''}`} id="form-success" role="status" tabIndex={-1}>
            {sent ? t('form-success-msg-v3', { defaultValue: 'Channel opened. Your request is in the planning group chat. Someone added a plumber named Dave. We are handling Dave.' }) : null}
          </p>
          <form id="inquiry-form" className="contact-form" method="post" onSubmit={onSubmit}>
            <div className="field">
              <label htmlFor="inquiry-type">{t('inquiry-type-label', { defaultValue: 'Inquiry type' })}</label>
              <select id="inquiry-type" name="inquiry-type" required value={type} onChange={(e) => setType(e.target.value)}>
                {INQUIRY_TYPES.map((x) => (
                  <option key={x} value={x}>
                    {inquiryLabel(t, x)}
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
                <label htmlFor="theater">{t('theater-label-v2', { defaultValue: 'Country or theatre of operation' })}</label>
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
                placeholder={t('message-placeholder-v3', { defaultValue: 'State the task, the terrain and the deadline. Short sentences. No adjectives, no feelings, nothing you would not say to a drill instructor.' })}
              />
            </div>
            <div>
              <button className="cta cta-ink" type="submit">
                {t('submit-btn', { defaultValue: 'Open channel' })}
              </button>
            </div>
            <p className="t-small">
              {t('form-disclaimer-v3', { defaultValue: 'Submissions are screened by people who read fast and forgive nothing. Do not transmit classified or operationally sensitive detail until a secure line is established. RMH PMC may decline any inquiry without explanation, and usually does.' })}
            </p>
            <p className="t-small">
              {t('form-existing-contact-v3', { defaultValue: 'Already assigned a liaison? Speak to the liaison. Not to another desk. Not to a lawyer.' })}{' '}
              <Link className="link-draw" to="/rmh-pmc/capabilities">
                {t('review-capabilities', { defaultValue: 'Review capabilities' })}
              </Link>
            </p>
          </form>
        </div>
      </section>

      <SectionRule />
      <section className="contact-still">
        <Still media="pg-contact-band" />
      </section>
    </>
  );
}

export default ContactPage;
