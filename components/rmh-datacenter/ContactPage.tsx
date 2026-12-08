/**
 * /rmh-datacenter/contact — the capacity desk.
 *
 * There is no backend behind this form and it does not pretend there is. A real API route would mean an inbox, a
 * rate limit and a spam story for a page whose job is to publish four desk addresses. So the submit button composes
 * the enquiry into a `mailto:` (`composeMailto`, below) and hands it to the visitor's mail client: what they typed
 * actually goes somewhere, and the panel that follows names the address to copy for the case where no mail client is
 * registered. A form that flashes "thank you" and drops the message is the failure mode this avoids.
 *
 * `?intent=` is set by the tour, peering, cooling, SLA and power pages, so a visitor arriving from one lands with the
 * right desk chosen; an unknown value falls back to Colocation.
 *
 * The page is a switchboard. Nine jacks, one per desk, are a real radio group (arrow keys move the plug, each is 44px
 * or more); the chosen desk has a cord run to it from the shelf, along the gaps between the jacks. Beside the board is
 * the operator's log book: a ruled page on which the enquiry is written line by line as the fields are filled, from the
 * same `enquiryLines` the `mailto:` body is made of, so the page on the screen and the mail that opens are one text.
 */
import { useLayoutEffect, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { PanelHead } from './chrome';

export const INTENTS = [
  'Colocation',
  'Bare metal',
  'Accelerated compute',
  'Storage',
  'Resilience',
  'Site tour',
  'Peering',
  'Sustainability reporting',
  'Media',
] as const;
export type Intent = (typeof INTENTS)[number];

/** Every request lands here; the desk inside routes it by the subject line. */
export const DESK_EMAIL = 'capacity@rmhdatacenter.com';

/** The desk a `?intent=` value selects, or Colocation for anything unknown. */
export function intentFrom(value: string | undefined): Intent {
  return value && (INTENTS as readonly string[]).includes(value) ? (value as Intent) : 'Colocation';
}

export interface Enquiry {
  name: string;
  email: string;
  organisation: string;
  intent: string;
  power: string;
  region: string;
  detail: string;
}

/** The header lines of an enquiry, in the order the log book writes them and the mail carries them. */
export function enquiryLines(e: Enquiry): [label: string, value: string][] {
  return [
    ['Organisation', e.organisation],
    ['Contact', e.name || e.email ? `${e.name} <${e.email}>` : ''],
    ['Desk', e.intent],
    ['Power envelope', e.power || '—'],
    ['Regions', e.region || '—'],
  ];
}

/**
 * The `mailto:` an enquiry becomes. Built from the fields rather than the form's own encoding: `mailto:` takes a
 * percent-encoded body, and a `<form action="mailto:">` would hand the mail client a urlencoded blob instead of a
 * readable note.
 */
export function composeMailto(e: Enquiry): string {
  const body = [...enquiryLines(e).map(([k, v]) => `${k}: ${v}`), '', e.detail].join('\n');
  return (
    `mailto:${DESK_EMAIL}?subject=${encodeURIComponent(`${e.intent} — ${e.organisation}`)}` +
    `&body=${encodeURIComponent(body)}`
  );
}

export default function ContactPage({ initialIntent }: { initialIntent?: string }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const [intent, setIntent] = useState<Intent>(intentFrom(initialIntent));
  const [sent, setSent] = useState(false);
  const [copied, setCopied] = useState(false);
  const [f, setF] = useState({ name: '', email: '', organisation: '', power: '', region: '', detail: '' });
  const set = (k: keyof typeof f) => (e: { target: { value: string } }) => setF((o) => ({ ...o, [k]: e.target.value }));

  const jackName: Record<Intent, string> = {
    Colocation: t('ct-j-colo', { defaultValue: 'Colocation' }),
    'Bare metal': t('ct-j-metal', { defaultValue: 'Bare metal' }),
    'Accelerated compute': t('ct-j-gpu', { defaultValue: 'Accelerated compute' }),
    Storage: t('ct-j-storage', { defaultValue: 'Storage' }),
    Resilience: t('ct-j-dr', { defaultValue: 'Resilience' }),
    'Site tour': t('ct-j-tour', { defaultValue: 'Site tour' }),
    Peering: t('ct-j-peering', { defaultValue: 'Peering' }),
    'Sustainability reporting': t('ct-j-sust', { defaultValue: 'Sustainability reporting' }),
    Media: t('ct-j-media', { defaultValue: 'Media' }),
  };

  // The cord: from the shelf, up the right-hand gutter, along the gap under the chosen jack's row, into the jack.
  // Measured from the laid-out board, so it follows the grid at any width and in either direction.
  const board = useRef<HTMLDivElement>(null);
  const [cord, setCord] = useState('');
  useLayoutEffect(() => {
    const el = board.current;
    if (!el) return;
    const draw = () => {
      const jack = el.querySelector<HTMLElement>(`[data-jack="${intent}"]`);
      if (!jack) return;
      const b = el.getBoundingClientRect();
      const j = jack.getBoundingClientRect();
      const x = j.left - b.left + j.width / 2;
      const yJack = j.top - b.top + j.height / 2;
      const yGap = j.bottom - b.top + 5;
      const rtl = getComputedStyle(el).direction === 'rtl';
      const gutter = rtl ? 7 : b.width - 7;
      const shelf = b.height - 34;
      const plug = b.width / 2;
      setCord(`M${x} ${yJack}V${yGap}H${gutter}V${shelf}H${plug}`);
    };
    draw();
    const ro = new ResizeObserver(draw);
    ro.observe(el);
    return () => ro.disconnect();
  }, [intent]);

  const enquiry: Enquiry = { ...f, intent };
  const lines = enquiryLines(enquiry);
  const mark = (v: string) => v.trim().length > 0;

  const onSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const data = new FormData(e.currentTarget);
    const read = (k: string) => String(data.get(k) ?? '').trim();
    const href = composeMailto({
      name: read('name'),
      email: read('email'),
      organisation: read('organisation'),
      intent,
      power: read('power'),
      region: read('region'),
      detail: read('detail'),
    });
    setSent(true);
    window.location.href = href;
  };

  const copy = () => {
    void navigator.clipboard?.writeText(DESK_EMAIL).then(() => setCopied(true));
  };

  const desks: [string, string, string?][] = [
    [t('con-desk-sales', { defaultValue: 'Capacity' }), 'capacity@rmhdatacenter.com'],
    [t('con-desk-noc', { defaultValue: 'NOC (24/7)' }), 'noc@rmhdatacenter.com'],
    [t('con-desk-peering', { defaultValue: 'Peering' }), 'peering@rmhdatacenter.com', 'AS-RMHDC'],
    [t('con-desk-abuse', { defaultValue: 'Abuse' }), 'abuse@rmhdatacenter.com'],
  ];
  const answers: [string, string][] = [
    [
      t('con-q1', { defaultValue: 'What is the smallest thing you sell?' }),
      t('con-a1', {
        defaultValue:
          'A quarter cabinet, or a single bare-metal server. There is no minimum commit on either, and no floor on the cross-connect count.',
      }),
    ],
    [
      t('con-q2', { defaultValue: 'How long until we can rack?' }),
      t('con-a2', {
        defaultValue:
          'Standard density, two to three weeks from signature at any campus with committed capacity below 85%. Liquid-cooled rows are quoted individually because the manifold work is real.',
      }),
    ],
    [
      t('con-q3', { defaultValue: 'Can we audit the facility?' }),
      t('con-a3', {
        defaultValue:
          'Yes. SOC 2 Type II and ISO 27001 reports are available under NDA, and customers above 100 kW may run their own on-site audit annually at their own cost.',
      }),
    ],
    [
      t('con-q4', { defaultValue: 'Are you selling us RMH Studios too?' }),
      t('con-a4', {
        defaultValue:
          'No. RMH Datacenter is a separate company inside the group and the platform is simply its largest tenant. Nothing about buying floor space obliges you to use anything else the group makes.',
      }),
    ],
  ];

  return (
    <div className="ct-page">
      <header className="ct-head">
        <PanelHead id="contact" />
        <h1 className="ct-h1">{t('con-headline', { defaultValue: 'Send a load, not a product name.' })}</h1>
        <p className="ct-lede">
          {t('con-lede', {
            defaultValue:
              'Kilowatts, cabinets, where your users are and what you have to be compliant with. That is enough to answer with the halls that fit — and the ones that do not, which is usually the more useful half.',
          })}
        </p>
      </header>

      <div className="ct-main">
        <div className="ct-left">
          <form id="ct-form" className="ct-form" onSubmit={onSubmit}>
            <fieldset className="ct-board-set">
              <legend className="ct-label">{t('con-f-intent-2', { defaultValue: 'Pick a desk: plug in' })}</legend>
              <div className="ct-board" ref={board}>
                {cord ? (
                  <svg className="ct-cord" aria-hidden="true">
                    <path key={intent} d={cord} pathLength={1} />
                  </svg>
                ) : null}
                <div className="ct-jacks" role="radiogroup" aria-label={t('con-f-intent', { defaultValue: 'Desk' })}>
                  {INTENTS.map((i, n) => (
                    <label key={i} className="ct-jack" data-jack={i} data-on={i === intent ? 'true' : undefined}>
                      <input
                        type="radio"
                        name="intent"
                        value={i}
                        checked={i === intent}
                        onChange={() => setIntent(i)}
                      />
                      <span className="ct-hole" aria-hidden="true">
                        <i />
                      </span>
                      <span className="ct-jname">{jackName[i]}</span>
                      <span className="ct-jno" aria-hidden="true">
                        {`J${n + 1}`}
                      </span>
                    </label>
                  ))}
                </div>
                <p className="ct-shelf" aria-hidden="true">
                  {t('con-shelf', { defaultValue: 'Your line' })}
                </p>
              </div>
            </fieldset>

            <div className="ct-fields">
              <label className="ct-field" htmlFor="dc-name">
                <span className="ct-label">{t('con-f-name', { defaultValue: 'Name' })}</span>
                <input id="dc-name" className="ct-input" name="name" type="text" autoComplete="name" required value={f.name} onChange={set('name')} />
              </label>
              <label className="ct-field" htmlFor="dc-org">
                <span className="ct-label">{t('con-f-org', { defaultValue: 'Organisation' })}</span>
                <input id="dc-org" className="ct-input" name="organisation" type="text" autoComplete="organization" required value={f.organisation} onChange={set('organisation')} />
              </label>
              <label className="ct-field ct-wide" htmlFor="dc-email">
                <span className="ct-label">{t('con-f-email', { defaultValue: 'Work email' })}</span>
                <input id="dc-email" className="ct-input" name="email" type="email" autoComplete="email" required value={f.email} onChange={set('email')} />
              </label>
              <label className="ct-field" htmlFor="dc-power">
                <span className="ct-label">{t('con-f-power', { defaultValue: 'Power envelope' })}</span>
                <input id="dc-power" className="ct-input" name="power" type="text" placeholder="240 kW → 1 MW" value={f.power} onChange={set('power')} />
              </label>
              <label className="ct-field" htmlFor="dc-region">
                <span className="ct-label">{t('con-f-region', { defaultValue: 'Regions of interest' })}</span>
                <input id="dc-region" className="ct-input" name="region" type="text" placeholder="us-east + eu-west" value={f.region} onChange={set('region')} />
              </label>
              <label className="ct-field ct-wide" htmlFor="dc-detail">
                <span className="ct-label">{t('con-f-detail', { defaultValue: 'What are you running?' })}</span>
                <textarea
                  id="dc-detail"
                  className="ct-input"
                  name="detail"
                  rows={5}
                  required
                  value={f.detail}
                  onChange={set('detail')}
                  placeholder={t('con-f-detail-ph', {
                    defaultValue:
                      'Workload, cabinet count, density per cabinet, compliance obligations, and when you need the floor.',
                  })}
                />
              </label>
            </div>
          </form>
        </div>

        <aside className="ct-right" aria-label={t('ct-log-label', { defaultValue: 'The operator’s log book' })}>
          <div className="ct-log">
            <p className="ct-log-head">
              <span>{t('ct-log-title', { defaultValue: 'Capacity desk · log' })}</span>
              <span>{t('ct-log-line', { defaultValue: 'Line 1' })}</span>
            </p>
            <p className="ct-log-subject">
              <b>{t('ct-log-subject', { defaultValue: 'Subject' })}</b>
              <span>{`${intent} — ${f.organisation || '…'}`}</span>
            </p>
            <dl className="ct-log-lines">
              {lines.map(([k, v]) => (
                <div key={k} data-empty={mark(v) && v !== '—' ? undefined : 'true'}>
                  <dt>{k}</dt>
                  <dd>{v || '…'}</dd>
                </div>
              ))}
              <div className="ct-log-note" data-empty={mark(f.detail) ? undefined : 'true'}>
                <dt>{t('ct-log-note', { defaultValue: 'Note' })}</dt>
                <dd>{f.detail || '…'}</dd>
              </div>
            </dl>
          </div>
          <div className="ct-send">
            <button type="submit" form="ct-form" className="ct-btn">
              {t('con-submit', { defaultValue: 'Compose request' })}
            </button>
            <p className="ct-note">
              {t('con-form-note', {
                defaultValue:
                  'Opens your own mail client with the request written out. Nothing is submitted to a server from this page.',
              })}
            </p>
          </div>
          {sent ? (
            <div className="ct-sent" role="status">
              <h2>{t('con-sent-heading', { defaultValue: 'Handed to your mail client' })}</h2>
              <p>
                {t('con-sent-body', {
                  defaultValue:
                    'Your enquiry was composed as an email to capacity@rmhdatacenter.com — send it from there and an engineer replies within two working days. If no mail window opened, your browser has no mail client registered: copy what you wrote to that address instead.',
                })}
              </p>
              <button type="button" className="ct-copy" onClick={copy}>
                {copied
                  ? t('ct-copied', { defaultValue: 'Address copied' })
                  : t('ct-copy', { defaultValue: 'Copy the address' })}
              </button>
            </div>
          ) : null}
        </aside>
      </div>

      <section className="ct-desks" aria-labelledby="ct-desks-h">
        <div className="ct-col">
          <p className="dc-label ct-kicker">{t('con-desks', { defaultValue: 'Desks' })}</p>
          <h2 id="ct-desks-h" className="ct-h2">
            {t('con-desks-heading', { defaultValue: 'Who reads what' })}
          </h2>
          <dl className="ct-addr">
            {desks.map(([name, mail, extra]) => (
              <div key={mail}>
                <dt>{name}</dt>
                <dd>
                  <a href={`mailto:${mail}`}>{mail}</a>
                  {extra ? <span> · {extra}</span> : null}
                </dd>
              </div>
            ))}
          </dl>
        </div>
        <div className="ct-col">
          <p className="dc-label ct-kicker">{t('con-response', { defaultValue: 'What happens next' })}</p>
          <h2 className="ct-h2">{t('con-response-heading', { defaultValue: 'An engineer, not a queue' })}</h2>
          <p className="ct-p">
            {t('con-response-desc', {
              defaultValue:
                'Capacity enquiries are answered within two working days with a named campus, an available power envelope and a delivery date we can hold. A P1 raised at the NOC address is acknowledged in fifteen minutes, at any hour.',
            })}
          </p>
          <p className="ct-p">
            {t('con-response-tour', {
              defaultValue:
                'Site tours run on weekday mornings and are escorted by the engineer who runs that floor. Bring photo ID that matches the name on the request.',
            })}
          </p>
        </div>
      </section>

      <section className="ct-faq" aria-labelledby="ct-faq-h">
        <p className="dc-label ct-kicker">{t('con-faq-kicker', { defaultValue: 'Asked first, usually' })}</p>
        <h2 id="ct-faq-h" className="ct-h2">
          {t('con-faq-heading', { defaultValue: 'Four answers before you write' })}
        </h2>
        <dl className="ct-qa">
          {answers.map(([q, a]) => (
            <div key={q}>
              <dt>{q}</dt>
              <dd>{a}</dd>
            </div>
          ))}
        </dl>
      </section>
    </div>
  );
}
