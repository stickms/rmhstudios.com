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
 */
import { useState } from 'react';
import type { FormEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { AgenticBuild } from '@/components/venture-fx';
import { Divider, Frame, Ledger, LedgerRow, PageHero, SectionHead } from './shared';
import { Rise } from './motion/Rise';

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

/**
 * The `mailto:` an enquiry becomes. Built from the fields rather than the form's own encoding: `mailto:` takes a
 * percent-encoded body, and a `<form action="mailto:">` would hand the mail client a urlencoded blob instead of a
 * readable note.
 */
export function composeMailto(e: Enquiry): string {
  const body = [
    `Organisation: ${e.organisation}`,
    `Contact: ${e.name} <${e.email}>`,
    `Desk: ${e.intent}`,
    `Power envelope: ${e.power || '—'}`,
    `Regions: ${e.region || '—'}`,
    '',
    e.detail,
  ].join('\n');
  return (
    `mailto:${DESK_EMAIL}?subject=${encodeURIComponent(`${e.intent} — ${e.organisation}`)}` +
    `&body=${encodeURIComponent(body)}`
  );
}

export default function ContactPage({ initialIntent }: { initialIntent?: string }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const [intent, setIntent] = useState<Intent>(intentFrom(initialIntent));
  const [sent, setSent] = useState(false);
  const desks = {
    capacity: t('con-desk-sales', { defaultValue: 'Capacity' }),
    noc: t('con-desk-noc', { defaultValue: 'NOC (24/7)' }),
    peering: t('con-desk-peering', { defaultValue: 'Peering' }),
  };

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

  return (
    <>
      <PageHero
        kicker={t('con-title', { defaultValue: 'Contact' })}
        title={t('con-description', { defaultValue: 'The capacity desk — send a load, not a product name.' })}
        line={t('con-lede', {
          defaultValue:
            'Kilowatts, cabinets, where your users are and what you have to be compliant with. That is enough to answer with the halls that fit — and the ones that do not, which is usually the more useful half.',
        })}
      />

      <section className="dc-sec dc-sec-tight">
        <div className="dc-wrap dc-split">
          <div>
            <SectionHead
              kicker={t('con-desks', { defaultValue: 'Desks' })}
              heading={t('con-desks-heading', { defaultValue: 'Who reads what' })}
            />
            <Ledger>
              <LedgerRow term={t('con-desk-sales', { defaultValue: 'Capacity' })}>
                <a className="dc-link dc-mono" href="mailto:capacity@rmhdatacenter.com">
                  capacity@rmhdatacenter.com
                </a>
              </LedgerRow>
              <LedgerRow term={t('con-desk-noc', { defaultValue: 'NOC (24/7)' })}>
                <a className="dc-link dc-mono" href="mailto:noc@rmhdatacenter.com">
                  noc@rmhdatacenter.com
                </a>
              </LedgerRow>
              <LedgerRow term={t('con-desk-peering', { defaultValue: 'Peering' })}>
                <a className="dc-link dc-mono" href="mailto:peering@rmhdatacenter.com">
                  peering@rmhdatacenter.com
                </a>{' '}
                <span className="dc-mono">· AS-RMHDC</span>
              </LedgerRow>
              <LedgerRow term={t('con-desk-abuse', { defaultValue: 'Abuse' })}>
                <a className="dc-link dc-mono" href="mailto:abuse@rmhdatacenter.com">
                  abuse@rmhdatacenter.com
                </a>
              </LedgerRow>
            </Ledger>
          </div>
          <div>
            <SectionHead
              kicker={t('con-response', { defaultValue: 'What happens next' })}
              heading={t('con-response-heading', { defaultValue: 'An engineer, not a queue' })}
            />
            <p className="dc-body">
              {t('con-response-desc', {
                defaultValue:
                  'Capacity enquiries are answered within two working days with a named campus, an available power envelope and a delivery date we can hold. A P1 raised at the NOC address is acknowledged in fifteen minutes, at any hour.',
              })}
            </p>
            <p className="dc-body">
              {t('con-response-tour', {
                defaultValue:
                  'Site tours run on weekday mornings and are escorted by the engineer who runs that floor. Bring photo ID that matches the name on the request.',
              })}
            </p>
          </div>
        </div>
      </section>

      <section className="dc-sec">
        <div className="dc-wrap">
          {sent ? (
            <Frame className="dc-sent">
              <div role="status">
                <h2 className="dc-h2">{t('con-sent-heading', { defaultValue: 'Handed to your mail client' })}</h2>
                <p className="dc-body">
                  {t('con-sent-body', {
                    defaultValue:
                      'Your enquiry was composed as an email to capacity@rmhdatacenter.com — send it from there and an engineer replies within two working days. If no mail window opened, your browser has no mail client registered: copy what you wrote to that address instead.',
                  })}
                </p>
              </div>
            </Frame>
          ) : null}
          {/* The three desks' cursors fly in and assemble the request form piece by piece; focus that reaches an
              unbuilt field finishes the build at once, and without motion the form is simply there. */}
          <AgenticBuild
            className="dc-build"
            agents={[
              { name: desks.capacity, color: '#d4af5a', ink: '#0c0a0f' },
              { name: desks.noc, color: '#3f72d6', ink: '#f0e7d4' },
              { name: desks.peering, color: '#c93a51', ink: '#f0e7d4' },
            ]}
          >
            <Frame className="dc-form-frame">
              <div data-fx-build={desks.capacity}>
                <SectionHead
                  kicker={t('con-form-kicker', { defaultValue: 'Capacity request' })}
                  heading={t('con-form-heading', { defaultValue: 'Tell us the shape of the load' })}
                />
              </div>
              <form className="dc-form" onSubmit={onSubmit}>
                <label data-fx-build="" className="dc-field" htmlFor="dc-name">
                  <span className="dc-kicker">{t('con-f-name', { defaultValue: 'Name' })}</span>
                  <input id="dc-name" className="dc-input" name="name" type="text" autoComplete="name" required />
                </label>
                <label data-fx-build="" className="dc-field" htmlFor="dc-org">
                  <span className="dc-kicker">{t('con-f-org', { defaultValue: 'Organisation' })}</span>
                  <input
                    id="dc-org"
                    className="dc-input"
                    name="organisation"
                    type="text"
                    autoComplete="organization"
                    required
                  />
                </label>
                <label data-fx-build="" className="dc-field" htmlFor="dc-email">
                  <span className="dc-kicker">{t('con-f-email', { defaultValue: 'Work email' })}</span>
                  <input id="dc-email" className="dc-input" name="email" type="email" autoComplete="email" required />
                </label>
                <label data-fx-build="" className="dc-field" htmlFor="dc-intent">
                  <span className="dc-kicker">{t('con-f-intent', { defaultValue: 'Desk' })}</span>
                  <select
                    id="dc-intent"
                    className="dc-input"
                    name="intent"
                    value={intent}
                    onChange={(e) => setIntent(intentFrom(e.target.value))}
                  >
                    {INTENTS.map((i) => (
                      <option key={i} value={i}>
                        {i}
                      </option>
                    ))}
                  </select>
                </label>
                <label data-fx-build="" className="dc-field" htmlFor="dc-power">
                  <span className="dc-kicker">{t('con-f-power', { defaultValue: 'Power envelope' })}</span>
                  <input id="dc-power" className="dc-input dc-mono" name="power" type="text" placeholder="240 kW → 1 MW" />
                </label>
                <label data-fx-build="" className="dc-field" htmlFor="dc-region">
                  <span className="dc-kicker">{t('con-f-region', { defaultValue: 'Regions of interest' })}</span>
                  <input
                    id="dc-region"
                    className="dc-input dc-mono"
                    name="region"
                    type="text"
                    placeholder="us-east + eu-west"
                  />
                </label>
                <label data-fx-build={desks.noc} className="dc-field dc-field-wide" htmlFor="dc-detail">
                  <span className="dc-kicker">{t('con-f-detail', { defaultValue: 'What are you running?' })}</span>
                  <textarea
                    id="dc-detail"
                    className="dc-input"
                    name="detail"
                    rows={5}
                    required
                    placeholder={t('con-f-detail-ph', {
                      defaultValue:
                        'Workload, cabinet count, density per cabinet, compliance obligations, and when you need the floor.',
                    })}
                  />
                </label>
                <div data-fx-build={desks.capacity} className="dc-field-wide dc-actions">
                  <button type="submit" className="dc-cta dc-cta-gilt">
                    {t('con-submit', { defaultValue: 'Compose request' })}
                  </button>
                  <p className="dc-note">
                    {t('con-form-note', {
                      defaultValue:
                        'Opens your own mail client with the request written out. Nothing is submitted to a server from this page.',
                    })}
                  </p>
                </div>
              </form>
            </Frame>
          </AgenticBuild>
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('con-faq-kicker', { defaultValue: 'Asked first, usually' })}
            heading={t('con-faq-heading', { defaultValue: 'Four answers before you write' })}
          />
          <Rise as="ul" stagger className="dc-tiers dc-tiers-2">
            {[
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
            ].map(([q, a]) => (
              <li key={q}>
                <h3 className="dc-h3">{q}</h3>
                <p className="dc-body">{a}</p>
              </li>
            ))}
          </Rise>
        </div>
      </section>
    </>
  );
}
