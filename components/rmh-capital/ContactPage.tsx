/**
 * RMH Capital, Contact. x is longitude, west to east. The lead (the heading, one sentence, the mail addresses),
 * then "Our offices": one `scenes` stack whose pinned side holds the 3D globe turning to each office's meridian
 * and whose twelve items hold the city with its local time, the role, the address and the office's picture. Then
 * the inquiry form. `?type=` preselects the inquiry type (the footer and the business pages link with it, and a
 * later `?type=` moves the select too). The form sends nothing over the network: it acknowledges the message and
 * resets, as it always has. It checks name, email and message first: each empty or malformed field gets its own
 * message in plain words, the first one takes focus, and a sent message moves focus to the thanks. The times
 * fill in after mount; the server prints the city and the time zone's name only.
 */
import { useEffect, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { Ink } from './ink/Ink';
import { Globe } from './scene/globe/Globe';
import { Panel } from './tape/Panel';
import { Stack, StackItem } from './tape/Stack';
import { useTapeState } from './tape/store';
import { Tape } from './tape/Tape';
import type { CapT } from './content/t';
import type { OfficeId } from './scene/globe/globe-math';
import { Plate } from './ui/Plate';
import { nearestOfficeIndex, OFFICE_AXIS, OFFICE_IDS, useClocks } from './ui/offices';

export const INQUIRY_TYPES = [
  'Investment Banking',
  'Markets',
  'Corporate Banking',
  'Venture Capital',
  'Management Consulting',
  'Private Equity',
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
    case 'Management Consulting':
      return t('inquiry-management-consulting', { ns: 'c-rmh-capital', defaultValue: 'Management Consulting' });
    case 'Private Equity':
      return t('inquiry-private-equity', { ns: 'c-rmh-capital', defaultValue: 'Private Equity' });
    case 'Careers':
      return t('inquiry-careers', { ns: 'c-rmh-capital', defaultValue: 'Careers' });
    case 'Media':
      return t('inquiry-media', { ns: 'c-rmh-capital', defaultValue: 'Media' });
    case 'General Inquiry':
      return t('ax-inquiry-general', { ns: 'c-rmh-capital', defaultValue: 'General inquiry' });
  }
}

export const OFFICES_STACK_ID = 'contact-offices';

/** The form's place on the axis on a short phone, where it is two screens wide and the rail names each (east of every office). */
const FORM_X = 180;
const SHORT_PHONE = '(max-width: 819px) and (max-height: 700px)';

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
  // A short phone shows the form in two stops (styles/contact.css); only there does the panel take an axis value, so the
  // rail can name the second stop. Everywhere else the panel is exactly what it was.
  const [shortPhone, setShortPhone] = useState(false);
  useEffect(() => {
    if (typeof window.matchMedia !== 'function') return;
    const mq = window.matchMedia(SHORT_PHONE);
    const on = () => setShortPhone(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  const successRef = useRef<HTMLParagraphElement>(null);
  const formRef = useRef<HTMLFormElement>(null);

  /** Brings the form's panel to the start of the screen, which is its stop, unless it already sits whole on it. */
  const showForm = () => {
    const panel = formRef.current?.closest<HTMLElement>('[data-rc-panel]');
    if (!panel) return;
    const r = panel.getBoundingClientRect();
    if (r.left >= -1 && r.right <= window.innerWidth + 1) return;
    panel.scrollIntoView({ block: 'nearest', inline: 'start' });
  };

  // A new `?type=` (the footer's "Media inquiries" from this very page) moves the select; the page stays mounted.
  useEffect(() => {
    if (isInquiryType(initialType)) setType(initialType);
  }, [initialType]);

  // A link that names a type comes for the form: open the tape at its stop once the tape has measured its panels.
  // A reader who came back to the page and was put where they left it is left there.
  const opened = useRef(false);
  useEffect(() => {
    if (!isInquiryType(initialType)) return;
    const first = !opened.current;
    opened.current = true;
    const id = window.setTimeout(() => {
      const scroller = formRef.current?.closest<HTMLElement>('[data-rc-scroller]');
      if (first && scroller && Math.abs(scroller.scrollLeft) > 8) return;
      showForm();
    }, 350);
    return () => window.clearTimeout(id);
  }, [initialType]);

  // Once the thanks is on the page, focus it and bring it to the screen: the form sits to its end, so it may be
  // off-screen. Pointer focus never scrolls the tape by itself, so this does it.
  useEffect(() => {
    if (!sent) return;
    const el = successRef.current;
    if (!el) return;
    showForm();
    el.focus({ preventScroll: true });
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
      showForm();
      field(firstBad).focus({ preventScroll: true });
      return;
    }
    form.reset();
    setType(isInquiryType(initialType) ? initialType : 'Investment Banking');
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

  const officesName = t('ax-contact-offices', { defaultValue: 'Our offices' });
  const text: Record<OfficeId, { city: string; role: string; address: string; zoneName: string; alt: string }> = {
    la: {
      city: t('ax-office-la', { defaultValue: 'Los Angeles' }),
      role: t('ax-office-la-role', { defaultValue: 'West Coast' }),
      address: t('ax-office-la-addr', { defaultValue: 'Bunker Hill Platform Tower, Downtown, Los Angeles, CA' }),
      zoneName: t('ax-contact-tz-la', { defaultValue: 'Pacific time' }),
      alt: t('ax-contact-plate-la', { defaultValue: 'Downtown Los Angeles at dusk, seen across the city' }),
    },
    chicago: {
      city: t('ax-office-chicago', { defaultValue: 'Chicago' }),
      role: t('ax-office-chicago-role', { defaultValue: 'Midwest' }),
      address: t('ax-office-chicago-addr', { defaultValue: 'LaSalle Platform Center, The Loop, Chicago, IL' }),
      zoneName: t('ax-contact-tz-chicago', { defaultValue: 'Central time' }),
      alt: t('ax-contact-plate-chicago', { defaultValue: 'The Chicago skyline at sunset above the rooftops' }),
    },
    ny: {
      city: t('hb-office-ny', { defaultValue: 'New York' }),
      role: t('ny-desc', { defaultValue: 'Global headquarters' }),
      address: t('hb-office-ny-addr', { defaultValue: 'One Platform Plaza, New York, NY' }),
      zoneName: t('ax-contact-tz-ny', { defaultValue: 'Eastern time' }),
      alt: t('ax-contact-plate-ny-v2', { defaultValue: 'The Manhattan skyline at dusk' }),
    },
    london: {
      city: t('hb-office-london', { defaultValue: 'London' }),
      role: t('ax-office-london-role-r2', { defaultValue: 'United Kingdom' }),
      address: t('hb-office-london-addr', { defaultValue: 'Threadneedle Court, London EC2' }),
      zoneName: t('ax-contact-tz-london', { defaultValue: 'UK time' }),
      alt: t('ax-contact-plate-london-v2', { defaultValue: 'Office towers in the City of London' }),
    },
    zurich: {
      city: t('ax-office-zurich', { defaultValue: 'Zurich' }),
      role: t('ax-office-zurich-role', { defaultValue: 'Switzerland' }),
      address: t('ax-office-zurich-addr', { defaultValue: 'Limmatquai Exchange House, Altstadt, Zurich' }),
      zoneName: t('ax-contact-tz-zurich', { defaultValue: 'Central European time' }),
      alt: t('ax-contact-plate-zurich', { defaultValue: 'The old town of Zurich along the Limmat river' }),
    },
    telaviv: {
      city: t('ax-office-telaviv', { defaultValue: 'Tel Aviv' }),
      role: t('ax-office-telaviv-role', { defaultValue: 'Israel' }),
      address: t('ax-office-telaviv-addr', { defaultValue: 'Rothschild Platform House, Tel Aviv' }),
      zoneName: t('ax-contact-tz-telaviv', { defaultValue: 'Israel time' }),
      alt: t('ax-contact-plate-telaviv', { defaultValue: 'Towers on the Tel Aviv waterfront, seen from the sea' }),
    },
    riyadh: {
      city: t('ax-office-riyadh', { defaultValue: 'Riyadh' }),
      role: t('ax-office-riyadh-role', { defaultValue: 'Saudi Arabia' }),
      address: t('ax-office-riyadh-addr', { defaultValue: 'Olaya Platform Tower, Al Olaya, Riyadh' }),
      zoneName: t('ax-contact-tz-riyadh', { defaultValue: 'Arabia time' }),
      alt: t('ax-contact-plate-riyadh', { defaultValue: 'The Kingdom Centre tower in Riyadh at dusk' }),
    },
    dubai: {
      city: t('ax-office-dubai', { defaultValue: 'Dubai' }),
      role: t('ax-office-dubai-role', { defaultValue: 'Gulf' }),
      address: t('ax-office-dubai-addr', { defaultValue: 'Marasi Platform Tower, Business Bay, Dubai' }),
      zoneName: t('ax-contact-tz-dubai', { defaultValue: 'Gulf time' }),
      alt: t('ax-contact-plate-dubai', { defaultValue: 'The Dubai skyline across the water at night' }),
    },
    sg: {
      city: t('hb-office-sg', { defaultValue: 'Singapore' }),
      role: t('ax-office-sg-role-r2', { defaultValue: 'Southeast Asia' }),
      address: t('hb-office-sg-addr', { defaultValue: 'Marina Financial Centre, Singapore' }),
      zoneName: t('ax-contact-tz-sg', { defaultValue: 'Singapore time' }),
      alt: t('ax-contact-plate-sg-v2', { defaultValue: "Singapore's business district across Marina Bay at night" }),
    },
    hk: {
      city: t('ax-office-hk', { defaultValue: 'Hong Kong' }),
      role: t('ax-office-hk-role', { defaultValue: 'Greater China' }),
      address: t('ax-office-hk-addr', { defaultValue: 'Harbour Exchange Tower, Central, Hong Kong' }),
      zoneName: t('ax-contact-tz-hk', { defaultValue: 'Hong Kong time' }),
      alt: t('ax-contact-plate-hk', { defaultValue: 'The towers of Central, Hong Kong, across Victoria Harbour at night' }),
    },
    shanghai: {
      city: t('ax-office-shanghai', { defaultValue: 'Shanghai' }),
      role: t('ax-office-shanghai-role', { defaultValue: 'Mainland China' }),
      address: t('ax-office-shanghai-addr', { defaultValue: 'Lujiazui Ring Tower, Pudong, Shanghai' }),
      zoneName: t('ax-contact-tz-shanghai', { defaultValue: 'China time' }),
      alt: t('ax-contact-plate-shanghai', { defaultValue: 'The Lujiazui skyline in Shanghai across the Huangpu River' }),
    },
    tokyo: {
      city: t('ax-office-tokyo', { defaultValue: 'Tokyo' }),
      role: t('ax-office-tokyo-role', { defaultValue: 'Japan' }),
      address: t('ax-office-tokyo-addr', { defaultValue: 'Marunouchi Platform Building, Chiyoda, Tokyo' }),
      zoneName: t('ax-contact-tz-tokyo', { defaultValue: 'Japan time' }),
      alt: t('ax-contact-plate-tokyo', { defaultValue: 'Office towers in Marunouchi, Tokyo, over a line of pines' }),
    },
  };
  const offices = OFFICE_AXIS.map((o) => ({ ...o, ...text[o.id] }));
  /** The rail prints the office whose meridian is nearest the marker. */
  const nearest = (x: number) => {
    if (x >= FORM_X - 30) {
      // The form on a short phone: its second screen holds the message and the button.
      const panel = document.querySelector<HTMLElement>('.rc-contact-formpanel');
      const sc = panel?.closest<HTMLElement>('[data-rc-scroller]');
      if (panel && sc) {
        const pr = panel.getBoundingClientRect();
        const sr = sc.getBoundingClientRect();
        const into = getComputedStyle(sc).direction === 'rtl' ? pr.right - sr.right : sr.left - pr.left;
        if (into > sr.width * 0.5) return messageName;
      }
      return writeName;
    }
    return offices[nearestOfficeIndex(x)]!.city;
  };
  const current = useTapeState((s) => s.stacks[OFFICES_STACK_ID]?.current ?? 0);
  const writeName = t('ax-contact-write', { defaultValue: 'Write to us' });
  const messageName = t('ax-contact-message-r5', { defaultValue: 'Your message' });

  return (
    <Tape axis={{ label: axes.contact, readout: nearest }}>
      {/* 1. The lead: the heading, one sentence, the addresses */}
      <Panel
        className="rc-contact-lead"
        labelledBy="rc-contact-title"
        tick={t('nav-contact', { defaultValue: 'Contact' })}
      >
        <Ink as="h1" id="rc-contact-title" className="rc-t-display rc-contact-h1">
          {t('nav-contact', { defaultValue: 'Contact' })}
        </Ink>
        <div className="rc-contact-lead-foot">
          <p className="rc-contact-lede">
            {t('ax-contact-lede-b-r3', {
              defaultValue: 'One call reaches all six businesses.',
            })}
          </p>
          <dl className="rc-contact-mail">
            <div>
              <dt className="rc-t-body">{t('general-inquiries', { defaultValue: 'General inquiries' })}</dt>
              <dd className="rc-t-head">
                <a className="rc-link" href="mailto:hello@rmhcapital.example">
                  hello@rmhcapital.example
                </a>
              </dd>
            </div>
            <div>
              <dt className="rc-t-body">{t('media', { defaultValue: 'Media' })}</dt>
              <dd className="rc-t-head">
                <a className="rc-link" href="mailto:press@rmhcapital.example">
                  press@rmhcapital.example
                </a>
              </dd>
            </div>
          </dl>
        </div>
      </Panel>

      {/* 2. Our offices, west to east: the globe turns to each meridian as the stack moves */}
      <Stack
        id={OFFICES_STACK_ID}
        variant="scenes"
        className="rc-contact-stack"
        labelledBy="rc-contact-offices-title"
        tick={officesName}
        x={OFFICE_AXIS[0].lon}
        aside={
          <>
            <Ink as="h2" id="rc-contact-offices-title" className="rc-t-display rc-contact-offices-h">
              {officesName}
            </Ink>
            <div className="rc-contact-globe">
              <Globe
                stackId={OFFICES_STACK_ID}
                office={OFFICE_IDS[current]}
                stops={OFFICE_AXIS.map((o) => o.lon)}
                className="rc-scene--fill"
              />
            </div>
          </>
        }
      >
        {offices.map((o) => (
          <StackItem
            key={o.id}
            id={`office-${o.id}`}
            tick={o.city}
            x={o.lon}
            labelledBy={`rc-contact-${o.id}`}
            className="rc-contact-office"
          >
            <div className="rc-contact-head">
              <h3 id={`rc-contact-${o.id}`} className="rc-t-title rc-contact-city">
                {o.city}
              </h3>
              <p className="rc-contact-clock">
                <span className="rc-contact-time rc-t-figure">{clock(o.zone)}</span>
                <span className="rc-t-small">{o.zoneName}</span>
              </p>
            </div>
            <div className="rc-contact-where">
              <p className="rc-t-head rc-contact-role">{o.role}</p>
              <p className="rc-t-body rc-contact-address">{o.address}</p>
            </div>
            <div className="rc-contact-pic">
              <Plate
                name={o.plate}
                alt={o.alt}
                sizes="(min-width: 820px) 28vw, 80vw"
                className="rc-contact-plate"
              />
            </div>
          </StackItem>
        ))}
      </Stack>

      {/* 3. The inquiry form */}
      <Panel
        className="rc-contact-formpanel"
        labelledBy="rc-contact-form-title"
        tick={writeName}
        x={shortPhone ? FORM_X : undefined}
      >
        <form
          className="rc-contact-form"
          id="inquiry-form"
          ref={formRef}
          aria-labelledby="rc-contact-form-title"
          noValidate
          onSubmit={onSubmit}
        >
          <div className="rc-contact-intro">
            <Ink as="h2" id="rc-contact-form-title" className="rc-t-title rc-contact-form-h">
              {writeName}
            </Ink>
            <div role="status" className="rc-contact-status">
              {sent ? (
                <p id="form-success" ref={successRef} className="rc-t-body rc-contact-success" tabIndex={-1}>
                  {t('ax-contact-sent', {
                    defaultValue: 'Thank you. Your message is on its way, and the right team will be in touch shortly.',
                  })}
                </p>
              ) : null}
            </div>
          </div>
          <div className="rc-field rc-contact-f-type">
            <label htmlFor="inquiry-type">{t('inquiry-type', { defaultValue: 'Inquiry type' })}</label>
            <select
              id="inquiry-type"
              name="inquiry-type"
              className="rc-glass rc-glass--field"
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
            <input
              id="name"
              name="name"
              type="text"
              className="rc-glass rc-glass--field"
              autoComplete="name"
              required
              dir="auto"
              {...fieldProps('name')}
            />
            {fieldError('name')}
          </div>
          <div className="rc-field rc-contact-f-email">
            <label htmlFor="email">{t('email', { defaultValue: 'Email' })}</label>
            <input
              id="email"
              name="email"
              type="email"
              className="rc-glass rc-glass--field"
              autoComplete="email"
              required
              {...fieldProps('email')}
            />
            {fieldError('email')}
          </div>
          <div className="rc-field rc-contact-f-org">
            <label htmlFor="org">
              {t('company-org', { defaultValue: 'Company / organization' })}{' '}
              <span className="rc-contact-optional">({t('optional', { defaultValue: 'optional' })})</span>
            </label>
            <input
              id="org"
              name="org"
              type="text"
              className="rc-glass rc-glass--field"
              autoComplete="organization"
              dir="auto"
            />
          </div>
          <div className="rc-field rc-contact-f-phone">
            <label htmlFor="phone">
              {t('phone', { defaultValue: 'Phone' })}{' '}
              <span className="rc-contact-optional">({t('optional', { defaultValue: 'optional' })})</span>
            </label>
            <input id="phone" name="phone" type="tel" className="rc-glass rc-glass--field" autoComplete="tel" />
          </div>
          <div className="rc-field rc-contact-f-message">
            <label htmlFor="message">{t('how-can-we-help', { defaultValue: 'How can we help?' })}</label>
            <textarea
              id="message"
              name="message"
              className="rc-glass rc-glass--field"
              required
              dir="auto"
              {...fieldProps('message')}
            />
            {fieldError('message')}
          </div>
          <div className="rc-contact-f-submit">
            <button type="submit" className="rc-cta rc-cta--solid">
              <span className="rc-cta-label rc-t-head">{t('send-message', { defaultValue: 'Send message' })}</span>
            </button>
          </div>
          <p className="rc-t-small rc-contact-note rc-contact-f-note">
            {t('form-note', {
              defaultValue:
                'By submitting, you agree that RMH Capital may contact you about your inquiry. We never share your information. This form is for general contact and does not transmit confidential or material non-public information.',
            })}
          </p>
        </form>
      </Panel>
    </Tape>
  );
}
