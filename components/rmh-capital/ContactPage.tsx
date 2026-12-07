/**
 * RMH Capital, Contact. x is longitude, west to east: the three offices sit on the axis in that order, and the
 * width of each panel is the distance to the next office, to scale (half a rem to a degree; a ruler of ten-degree
 * ticks runs through all three). Their local time fills in after mount; the server prints the city and the time
 * zone's name only. Then the inquiry form. `?type=` preselects the inquiry type (the footer and the business pages
 * link with it, and a later `?type=` moves the select too). The form sends nothing over the network: it acknowledges
 * the message and resets, as it always has. It checks name, email and message first: each empty or malformed field
 * gets its own message in plain words, the first one takes focus, and a sent message moves focus to the thanks.
 */
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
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

/** Where each office sits on the axis: its longitude in whole degrees (west is negative), and its time zone. */
const OFFICE_AXIS = [
  { id: 'ny', lon: -74, span: 74, zone: 'America/New_York' },
  { id: 'london', lon: 0, span: 104, zone: 'Europe/London' },
  { id: 'sg', lon: 104, span: 56, zone: 'Asia/Singapore' },
] as const;

/** Ten-degree ticks across one panel's stretch of the axis. The unit of the drawing is a degree of longitude. */
function Ruler({ lon, span }: { lon: number; span: number }) {
  const ticks: number[] = [];
  for (let m = Math.ceil(lon / 10) * 10; m <= lon + span; m += 10) if (m >= lon) ticks.push(m - lon);
  return (
    <svg
      className="rc-contact-ruler"
      viewBox={`0 0 ${span} 12`}
      preserveAspectRatio="none"
      aria-hidden="true"
      focusable="false"
    >
      <path d={`M0 11.5H${span}`} className="rc-contact-ruler-base" />
      {ticks.map((x) => (
        <path key={x} d={`M${x} 3V11.5`} className="rc-contact-ruler-tick" />
      ))}
    </svg>
  );
}

/** The time in a zone, formatted for the reader's language; empty until the page has mounted. */
function useClocks() {
  const [now, setNow] = useState<number | null>(null);
  useEffect(() => {
    setNow(Date.now());
    const id = window.setInterval(() => setNow(Date.now()), 30_000);
    return () => window.clearInterval(id);
  }, []);
  return (zone: string): string => {
    if (now === null) return '';
    try {
      return new Intl.DateTimeFormat(document.documentElement.lang || undefined, { hour: 'numeric', minute: '2-digit', timeZone: zone }).format(
        now,
      );
    } catch {
      return '';
    }
  };
}

type FieldName = 'name' | 'email' | 'message';
type FieldErrors = Partial<Record<FieldName, 'missing' | 'invalid'>>;
const FIELD_ORDER: readonly FieldName[] = ['name', 'email', 'message'];

export default function ContactPage({ initialType }: { initialType?: string }) {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const [type, setType] = useState<InquiryType>(isInquiryType(initialType) ? initialType : 'Investment Banking');
  const [sent, setSent] = useState(false);
  const [errors, setErrors] = useState<FieldErrors>({});
  const clock = useClocks();
  const successRef = useRef<HTMLParagraphElement>(null);

  // A new `?type=` (the footer's "Media inquiries" from this very page) moves the select; the page stays mounted.
  useEffect(() => {
    if (isInquiryType(initialType)) setType(initialType);
  }, [initialType]);

  // Once the thanks is on the page, focus it and bring it to the screen: the form sits to its end, so it may be
  // off-screen. Pointer focus never scrolls the tape by itself, so this does it.
  useEffect(() => {
    if (!sent) return;
    const el = successRef.current;
    if (!el) return;
    el.focus({ preventScroll: true });
    el.scrollIntoView({ block: 'nearest', inline: 'center' });
  }, [sent]);

  const onSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const form = e.currentTarget;
    const field = (n: FieldName) => form.elements.namedItem(n) as HTMLInputElement | HTMLTextAreaElement;
    const next: FieldErrors = {};
    if (!field('name').value.trim()) next.name = 'missing';
    const email = field('email');
    if (!email.value.trim()) next.email = 'missing';
    else if (email.validity.typeMismatch) next.email = 'invalid';
    if (!field('message').value.trim()) next.message = 'missing';
    setErrors(next);
    const firstBad = FIELD_ORDER.find((n) => next[n]);
    if (firstBad) {
      setSent(false);
      field(firstBad).focus();
      return;
    }
    form.reset();
    setType('Investment Banking');
    setSent(true);
  };
  const clearError = (n: FieldName) => setErrors((cur) => (cur[n] ? { ...cur, [n]: undefined } : cur));
  const errorText = (n: FieldName): string | null => {
    const e = errors[n];
    if (!e) return null;
    if (n === 'name') return t('ax-contact-err-name', { defaultValue: 'Enter your full name.' });
    if (n === 'message') return t('ax-contact-err-message', { defaultValue: 'Tell us how we can help.' });
    return e === 'invalid'
      ? t('ax-contact-err-email-invalid', { defaultValue: 'Enter an email address like name@example.com.' })
      : t('ax-contact-err-email', { defaultValue: 'Enter your email address.' });
  };
  /** The attributes that tie a field to its message. */
  const fieldProps = (n: FieldName) => ({
    'aria-invalid': errors[n] ? (true as const) : undefined,
    'aria-describedby': errors[n] ? `${n}-error` : undefined,
    onChange: () => clearError(n),
  });
  const fieldError = (n: FieldName) => {
    const text = errorText(n);
    return text ? (
      <p id={`${n}-error`} className="rc-field-error rc-t-small">
        {text}
      </p>
    ) : null;
  };

  const offices = [
    {
      ...OFFICE_AXIS[0],
      city: t('hb-office-ny', { defaultValue: 'New York' }),
      role: t('ny-desc', { defaultValue: 'Global headquarters' }),
      address: t('hb-office-ny-addr', { defaultValue: 'One Platform Plaza, New York, NY' }),
      zoneName: t('ax-contact-tz-ny', { defaultValue: 'Eastern time' }),
    },
    {
      ...OFFICE_AXIS[1],
      city: t('hb-office-london', { defaultValue: 'London' }),
      role: t('london-desc', { defaultValue: 'EMEA' }),
      address: t('hb-office-london-addr', { defaultValue: 'Threadneedle Court, London EC2' }),
      zoneName: t('ax-contact-tz-london', { defaultValue: 'UK time' }),
    },
    {
      ...OFFICE_AXIS[2],
      city: t('hb-office-sg', { defaultValue: 'Singapore' }),
      role: t('singapore-desc', { defaultValue: 'APAC' }),
      address: t('hb-office-sg-addr', { defaultValue: 'Marina Financial Centre, Singapore' }),
      zoneName: t('ax-contact-tz-sg', { defaultValue: 'Singapore time' }),
    },
  ];
  /** The rail prints the nearest office to the marker: west of New York and London's midpoint, and so on. */
  const nearest = (x: number) => offices[x < -37 ? 0 : x < 52 ? 1 : 2]!.city;

  return (
    <Tape axis={{ label: axes.contact, readout: nearest }}>
      {/* 1. The lead */}
      <Panel
        className="rc-contact-lead"
        labelledBy="rc-contact-title"
        tick={t('ax-contact-tick-lead', { defaultValue: 'Overview' })}
      >
        <h1 id="rc-contact-title" className="rc-t-display rc-shift rc-contact-h1">
          {t('reach-the-right-team', { defaultValue: 'Reach the right team.' })}
        </h1>
        <div className="rc-contact-lead-foot rc-contact-end">
          <p className="rc-t-body rc-contact-lede">
            {t('ax-contact-lede', {
              defaultValue:
                "Tell us what you're working on and we'll route your message to the people who can help. For anything time-sensitive, choose the matching inquiry type on the form.",
            })}
          </p>
          <p className="rc-t-small rc-contact-axis-note">
            {t('ax-contact-axis-note', {
              defaultValue: 'The offices run west to east. The space between them is longitude, drawn to scale.',
            })}
          </p>
          <dl className="rc-contact-mail">
            <div>
              <dt className="rc-t-small">{t('general-inquiries', { defaultValue: 'General inquiries' })}</dt>
              <dd className="rc-t-head">
                <a className="rc-link" href="mailto:hello@rmhcapital.example">
                  hello@rmhcapital.example
                </a>
              </dd>
            </div>
            <div>
              <dt className="rc-t-small">{t('media', { defaultValue: 'Media' })}</dt>
              <dd className="rc-t-head">
                <a className="rc-link" href="mailto:press@rmhcapital.example">
                  press@rmhcapital.example
                </a>
              </dd>
            </div>
          </dl>
        </div>
      </Panel>

      {/* 2. The offices, west to east; each panel is as wide as the distance to the next office */}
      {offices.map((o) => {
        const time = clock(o.zone);
        return (
          <Panel
            key={o.id}
            id={`office-${o.id}`}
            className="rc-contact-office"
            labelledBy={`rc-contact-${o.id}`}
            tick={o.city}
            x={o.lon}
            style={{ '--rc-span': o.span } as CSSProperties}
          >
            <h2 id={`rc-contact-${o.id}`} className="rc-t-display rc-contact-city">
              {o.city}
            </h2>
            <p className="rc-t-head rc-contact-role">{o.role}</p>
            <p className="rc-t-body rc-contact-address">{o.address}</p>
            <div className="rc-contact-foot rc-end">
              <p className="rc-contact-clock rc-t-axis">
                <span className="rc-contact-time rc-t-figure">{time}</span>
                <span>{o.zoneName}</span>
              </p>
              <Ruler lon={o.lon} span={o.span} />
            </div>
          </Panel>
        );
      })}

      {/* 3. The inquiry form */}
      <Panel
        className="rc-contact-formpanel"
        labelledBy="rc-contact-form-title"
        tick={t('send-a-message', { defaultValue: 'Send a message' })}
      >
        <div className="rc-contact-formrow">
          <div className="rc-contact-intro">
            <h2 id="rc-contact-form-title" className="rc-t-title">
              {t('send-a-message', { defaultValue: 'Send a message' })}
            </h2>
            <div role="status" className="rc-contact-status">
              {sent ? (
                <p id="form-success" ref={successRef} className="rc-t-body rc-contact-success" tabIndex={-1}>
                  {t('form-success', {
                    defaultValue: 'Thank you — your message is on its way. The right team will be in touch shortly.',
                  })}
                </p>
              ) : null}
            </div>
          </div>
          <form
            className="rc-contact-form"
            id="inquiry-form"
            aria-labelledby="rc-contact-form-title"
            noValidate
            onSubmit={onSubmit}
          >
            <div className="rc-field rc-contact-f-type">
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
            <div className="rc-field rc-contact-f-name">
              <label htmlFor="name">{t('full-name', { defaultValue: 'Full name' })}</label>
              <input id="name" name="name" type="text" autoComplete="name" required dir="auto" {...fieldProps('name')} />
              {fieldError('name')}
            </div>
            <div className="rc-field rc-contact-f-org">
              <label htmlFor="org">{t('company-org', { defaultValue: 'Company / organization' })}</label>
              <input id="org" name="org" type="text" autoComplete="organization" dir="auto" />
            </div>
            <div className="rc-field rc-contact-f-email">
              <label htmlFor="email">{t('email', { defaultValue: 'Email' })}</label>
              <input id="email" name="email" type="email" autoComplete="email" required {...fieldProps('email')} />
              {fieldError('email')}
            </div>
            <div className="rc-field rc-contact-f-phone">
              <label htmlFor="phone">
                {t('phone', { defaultValue: 'Phone' })}{' '}
                <span className="rc-contact-optional">({t('optional', { defaultValue: 'optional' })})</span>
              </label>
              <input id="phone" name="phone" type="tel" autoComplete="tel" />
            </div>
            <div className="rc-field rc-contact-f-message">
              <label htmlFor="message">{t('how-can-we-help', { defaultValue: 'How can we help?' })}</label>
              <textarea
                id="message"
                name="message"
                required
                dir="auto"
                placeholder={t('message-placeholder', {
                  defaultValue: "Share a few details about what you're working on.",
                })}
                {...fieldProps('message')}
              />
              {fieldError('message')}
            </div>
            <div className="rc-contact-f-submit">
              <button className="rc-cta rc-cta--solid" type="submit">
                <span className="rc-cta-label">{t('send-message', { defaultValue: 'Send message' })}</span>
              </button>
            </div>
            <p className="rc-t-small rc-contact-note rc-contact-f-note">
              {t('form-note', {
                defaultValue:
                  'By submitting, you agree that RMH Capital may contact you about your inquiry. We never share your information. This form is for general contact and does not transmit confidential or material non-public information.',
              })}
            </p>
          </form>
        </div>
      </Panel>
    </Tape>
  );
}
