/**
 * RMH Capital — Contact. The three offices as framed plaques, then the inquiry
 * form on marble. `?type=` preselects the inquiry type (the footer and the
 * business pages link with it). The form sends nothing over the network: it
 * acknowledges the message and resets, as it always has.
 */
import { useState } from 'react';
import type { FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { Frame } from './ornament';
import { Page } from './motion/Page';
import { PageHero } from './shared';
import type { CapT } from './content/t';

export const INQUIRY_TYPES = [
  'Investment Banking',
  'Markets',
  'Corporate Banking',
  'Venture Capital',
  'Careers',
  'Media',
  'General Inquiry',
] as const;
export type InquiryType = (typeof INQUIRY_TYPES)[number];

export function isInquiryType(v: string | undefined): v is InquiryType {
  return v !== undefined && (INQUIRY_TYPES as readonly string[]).includes(v);
}

/** The label of an inquiry type; the value sent in `?type=` stays the English name. */
export function inquiryLabel(t: CapT, x: InquiryType): string {
  switch (x) {
    case 'Investment Banking':
      return t('inquiry-investment-banking', { ns: 'c-rmh-capital', defaultValue: 'Investment Banking' });
    case 'Markets':
      return t('inquiry-markets', { ns: 'c-rmh-capital', defaultValue: 'Markets' });
    case 'Corporate Banking':
      return t('inquiry-corporate-banking', { ns: 'c-rmh-capital', defaultValue: 'Corporate Banking' });
    case 'Venture Capital':
      return t('inquiry-venture-capital', { ns: 'c-rmh-capital', defaultValue: 'Venture Capital' });
    case 'Careers':
      return t('inquiry-careers', { ns: 'c-rmh-capital', defaultValue: 'Careers' });
    case 'Media':
      return t('inquiry-media', { ns: 'c-rmh-capital', defaultValue: 'Media' });
    case 'General Inquiry':
      return t('inquiry-general-inquiry', { ns: 'c-rmh-capital', defaultValue: 'General Inquiry' });
  }
}

export default function ContactPage({ initialType }: { initialType?: string }) {
  const { t } = useTranslation('c-rmh-capital');
  const [type, setType] = useState<InquiryType>(isInquiryType(initialType) ? initialType : 'Investment Banking');
  const [sent, setSent] = useState(false);

  const onSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    setSent(true);
    e.currentTarget.reset();
    setType('Investment Banking');
    document.getElementById('form-success')?.focus();
  };

  const offices = [
    {
      city: t('hb-office-ny', { defaultValue: 'New York' }),
      role: t('ny-desc', { defaultValue: 'Global headquarters' }),
      address: t('hb-office-ny-addr', { defaultValue: 'One Platform Plaza, New York, NY' }),
    },
    {
      city: t('hb-office-london', { defaultValue: 'London' }),
      role: t('london-desc', { defaultValue: 'EMEA' }),
      address: t('hb-office-london-addr', { defaultValue: 'Threadneedle Court, London EC2' }),
    },
    {
      city: t('hb-office-sg', { defaultValue: 'Singapore' }),
      role: t('singapore-desc', { defaultValue: 'APAC' }),
      address: t('hb-office-sg-addr', { defaultValue: 'Marina Financial Centre, Singapore' }),
    },
  ];

  return (
    <Page className="contact">
      <PageHero
        eyebrow={t('nav-contact', { defaultValue: 'Contact' })}
        title={t('reach-the-right-team', { defaultValue: 'Reach the right team.' })}
        lede={t('lede', {
          defaultValue:
            "Tell us what you're working on and we'll route your message to the people who can help. For anything time-sensitive, choose the matching inquiry type below.",
        })}
        emblem="key"
      />

      <section className="sala sala--porphyry">
        <div className="wrap">
          <h2 className="eyebrow">{t('offices', { defaultValue: 'Offices' })}</h2>
          <div className="plaques" data-rise-group="">
            {offices.map((o) => (
              <Frame key={o.city} className="plaque">
                <h3 className="t-heading">{o.city}</h3>
                <p className="plaque-role">{o.role}</p>
                <p>{o.address}</p>
              </Frame>
            ))}
          </div>
          <dl className="mail">
            <div>
              <dt>{t('general-inquiries', { defaultValue: 'General inquiries' })}</dt>
              <dd>
                <a href="mailto:hello@rmhcapital.example">hello@rmhcapital.example</a>
              </dd>
            </div>
            <div>
              <dt>{t('media', { defaultValue: 'Media' })}</dt>
              <dd>
                <a href="mailto:press@rmhcapital.example">press@rmhcapital.example</a>
              </dd>
            </div>
          </dl>
        </div>
      </section>

      <section className="sala sala--marble">
        <div className="wrap">
          <Frame tone="marble" className="form-frame">
            <h2 className="t-section">{t('send-a-message', { defaultValue: 'Send a message' })}</h2>
            <p id="form-success" className="form-success" role="status" tabIndex={-1} hidden={!sent}>
              {t('form-success', {
                defaultValue: 'Thank you — your message is on its way. The right team will be in touch shortly.',
              })}
            </p>
            <form className="form" id="inquiry-form" noValidate onSubmit={onSubmit}>
              <div className="field">
                <label htmlFor="inquiry-type">{t('inquiry-type', { defaultValue: 'Inquiry type' })}</label>
                <select
                  id="inquiry-type"
                  name="inquiry-type"
                  required
                  value={type}
                  onChange={(e) => setType(isInquiryType(e.target.value) ? e.target.value : 'General Inquiry')}
                >
                  {INQUIRY_TYPES.map((x) => (
                    <option key={x} value={x}>
                      {inquiryLabel(t, x)}
                    </option>
                  ))}
                </select>
              </div>
              <div className="field-row">
                <div className="field">
                  <label htmlFor="name">{t('full-name', { defaultValue: 'Full name' })}</label>
                  <input id="name" name="name" type="text" autoComplete="name" required dir="auto" />
                </div>
                <div className="field">
                  <label htmlFor="org">{t('company-org', { defaultValue: 'Company / organization' })}</label>
                  <input id="org" name="org" type="text" autoComplete="organization" dir="auto" />
                </div>
              </div>
              <div className="field-row">
                <div className="field">
                  <label htmlFor="email">{t('email', { defaultValue: 'Email' })}</label>
                  <input id="email" name="email" type="email" autoComplete="email" required />
                </div>
                <div className="field">
                  <label htmlFor="phone">
                    {t('phone', { defaultValue: 'Phone' })}{' '}
                    <span className="optional">({t('optional', { defaultValue: 'optional' })})</span>
                  </label>
                  <input id="phone" name="phone" type="tel" autoComplete="tel" />
                </div>
              </div>
              <div className="field">
                <label htmlFor="message">{t('how-can-we-help', { defaultValue: 'How can we help?' })}</label>
                <textarea
                  id="message"
                  name="message"
                  required
                  dir="auto"
                  placeholder={t('message-placeholder', {
                    defaultValue: "Share a few details about what you're working on.",
                  })}
                />
              </div>
              <button className="cta cta--gilt" type="submit">
                <span>{t('send-message', { defaultValue: 'Send message' })}</span>
              </button>
              <p className="form-note">
                {t('form-note', {
                  defaultValue:
                    'By submitting, you agree that RMH Capital may contact you about your inquiry. We never share your information. This form is for general contact and does not transmit confidential or material non-public information.',
                })}
              </p>
            </form>
          </Frame>
        </div>
      </section>
    </Page>
  );
}
