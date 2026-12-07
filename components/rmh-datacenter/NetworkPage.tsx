/**
 * /rmh-datacenter/network — the backbone, the peering and the latency matrix.
 *
 * The matrix is a real `<table>` with a caption, a header row and row headers rather than a grid of divs: it is
 * tabular data, and a screen reader announcing "ASH-01 to DUB-02, 68 ms" is the entire point of it. Choosing an
 * origin above it lights that row and column in gilt (and says so in the caption), which is the one interaction the
 * table needs. The figures come from `lib/datacenter/network.ts`, which the campus pages read too.
 *
 * The drawing beside the title is the backbone itself: each campus at its real longitude and latitude on an
 * equirectangular plate, every pair joined by a gilt arc whose bow grows with its round trip.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CAMPUSES } from '@/lib/datacenter/campuses';
import { BACKBONE_GBPS, EXCHANGES, PEERS, SCRUB_TBPS, TRANSIT_PROVIDERS, plate, rtt, rttPairs } from '@/lib/datacenter/network';
import { Cartouche, Cartouches, ClosingBand, Cta, Divider, Ledger, LedgerRow, PageHero, SectionHead } from './shared';
import { Draw } from './motion/Draw';
import { Rise } from './motion/Rise';
import { Genie } from '@/components/venture-fx';

function Backbone({ label }: { label: string }) {
  const pairs = rttPairs();
  return (
    <Draw duration={2.4} className="dc-backbone">
      <svg viewBox="0 40 1000 380" role="img" aria-label={label}>
        <g className="dc-backbone-graticule" aria-hidden="true">
          {[100, 200, 300, 400].map((y) => (
            <path key={`h${y}`} data-draw pathLength={1} d={`M0 ${y}H1000`} />
          ))}
          {[125, 250, 375, 500, 625, 750, 875].map((x) => (
            <path key={`v${x}`} data-draw pathLength={1} d={`M${x} 40V420`} />
          ))}
        </g>
        {pairs.map(({ a, b, ms }) => {
          const p = plate(a);
          const q = plate(b);
          const mx = (p.x + q.x) / 2;
          const my = (p.y + q.y) / 2 - 20 - ms * 0.35;
          return (
            <path
              key={`${a}-${b}`}
              data-draw
              pathLength={1}
              className="dc-backbone-arc"
              d={`M${p.x.toFixed(1)} ${p.y.toFixed(1)}Q${mx.toFixed(1)} ${my.toFixed(1)} ${q.x.toFixed(1)} ${q.y.toFixed(1)}`}
            />
          );
        })}
        {CAMPUSES.map((c) => {
          const p = plate(c.code);
          return (
            <g key={c.id} className="dc-backbone-node">
              <circle data-gild cx={p.x} cy={p.y} r="9" />
              <circle data-draw pathLength={1} cx={p.x} cy={p.y} r="16" />
              <text x={p.x} y={p.y + 34} textAnchor="middle">
                {c.code}
              </text>
            </g>
          );
        })}
      </svg>
    </Draw>
  );
}

export default function NetworkPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const sites = CAMPUSES.map((c) => c.code);
  const [origin, setOrigin] = useState<string | null>(null);

  return (
    <>
      <PageHero
        kicker={t('net-title', { defaultValue: 'Network' })}
        title={t('net-description', { defaultValue: 'One autonomous system across six campuses, and the latency between them.' })}
        line={t('net-lede', {
          defaultValue:
            'The campuses are not six unrelated facilities that happen to share a logo. They sit on one autonomous system with lit fibre between them, so traffic between two RMH halls never touches the public internet and is never billed as egress.',
        })}
        art={
          <Backbone
            label={t('net-backbone-label', {
              defaultValue: 'The backbone: six campuses at their real positions, every pair joined by a private fibre path.',
            })}
          />
        }
      />

      <section className="dc-sec dc-sec-tight">
        <div className="dc-wrap">
          <Cartouches>
            <Cartouche
              label={t('net-stat-backbone', { defaultValue: 'Backbone' })}
              value={`${BACKBONE_GBPS}G`}
              note={t('net-stat-backbone-desc', { defaultValue: 'Between campuses, diverse paths' })}
            />
            <Cartouche
              label={t('net-stat-peers', { defaultValue: 'Peers' })}
              value={`${PEERS}+`}
              count={{ value: PEERS, suffix: '+' }}
              note={t('net-stat-peers-desc-v2', {
                defaultValue: 'Settlement-free, {{n}} exchanges',
                n: EXCHANGES,
              })}
            />
            <Cartouche
              label={t('net-stat-transit', { defaultValue: 'Transit' })}
              value={String(TRANSIT_PROVIDERS)}
              note={t('net-stat-transit-desc', { defaultValue: 'Providers, so none holds a route' })}
            />
            <Cartouche
              label={t('net-stat-scrub', { defaultValue: 'Scrubbing' })}
              value={`${SCRUB_TBPS} Tbps`}
              count={{ value: SCRUB_TBPS, suffix: ' Tbps' }}
              note={t('net-stat-scrub-desc', { defaultValue: 'Mitigation capacity, always on' })}
              tone="load"
            />
          </Cartouches>
        </div>
      </section>

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('net-s1-kicker', { defaultValue: 'Latency' })}
            heading={t('net-s1-heading', { defaultValue: 'The matrix, measured rather than modelled' })}
            lede={t('net-s1-lede', {
              defaultValue:
                'Median round trip between campuses over the backbone, sampled every minute for the last ninety days. These are the numbers a replication design should be built against — not great-circle distance divided by the speed of light in glass.',
            })}
          />
          <div className="dc-origin" role="group" aria-label={t('net-origin-label', { defaultValue: 'Light a campus' })}>
            <span className="dc-kicker">{t('net-origin-label', { defaultValue: 'Light a campus' })}</span>
            {sites.map((s) => (
              <button
                key={s}
                type="button"
                className="dc-origin-btn dc-mono"
                aria-pressed={origin === s}
                onClick={() => setOrigin((o) => (o === s ? null : s))}
              >
                {s}
              </button>
            ))}
          </div>
          <Genie className="dc-genie">
            <div className="dc-table-wrap">
              <table className="dc-table dc-matrix">
                <caption>
                  {origin
                    ? t('net-matrix-caption-lit', {
                        defaultValue: 'Median round-trip time, milliseconds · 90-day sample · {{code}} lit',
                        code: origin,
                      })
                    : t('net-matrix-caption', { defaultValue: 'Median round-trip time, milliseconds · 90-day sample' })}
                </caption>
                <thead>
                  <tr>
                    <th scope="col">{t('net-matrix-from', { defaultValue: 'From' })}</th>
                    {sites.map((s) => (
                      <th key={s} scope="col" className={origin === s ? 'is-lit' : undefined}>
                        {s}
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  {sites.map((from) => (
                    <tr key={from} className={origin === from ? 'is-lit' : undefined}>
                      <th scope="row">{from}</th>
                      {sites.map((to) => {
                        const ms = rtt(from, to);
                        return (
                          <td key={to} className={origin === to ? 'is-lit' : undefined}>
                            {ms === null ? '—' : ms}
                          </td>
                        );
                      })}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </Genie>
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('net-s2-kicker', { defaultValue: 'Connectivity' })}
            heading={t('net-s2-heading', { defaultValue: 'How traffic actually leaves the building' })}
          />
          <Rise as="ul" stagger className="dc-tiers dc-tiers-2">
            {[
              {
                code: 'NT-01',
                name: t('net-c1-name', { defaultValue: 'Blended IP transit' }),
                desc: t('net-c1-desc', {
                  defaultValue:
                    'Four upstreams and 640+ settlement-free peers, blended by a route optimiser that prefers the shortest measured path rather than the cheapest one. Commit by the gigabit, burst to 95th percentile.',
                }),
              },
              {
                code: 'NT-02',
                name: t('net-c2-name', { defaultValue: 'Cloud on-ramps' }),
                desc: t('net-c2-desc', {
                  defaultValue:
                    'Direct private circuits into the major public clouds from every campus, provisioned in a day, so a hybrid estate is a VLAN rather than a VPN over the open internet.',
                }),
              },
              {
                code: 'NT-03',
                name: t('net-c3-name', { defaultValue: 'Cross-connects' }),
                desc: t('net-c3-desc', {
                  defaultValue:
                    'Single-mode fibre to any other tenant or carrier in the building for a one-time install fee. No recurring rent, and the patch is documented in your portal with both ends named.',
                }),
              },
              {
                code: 'NT-04',
                name: t('net-c4-name', { defaultValue: 'Bring your own AS' }),
                desc: t('net-c4-desc', {
                  defaultValue:
                    'Announce your own prefixes over our ports, or land your own carriers in your own cage. Buying space here does not oblige you to buy bandwidth here.',
                }),
              },
            ].map((it) => (
              <li key={it.code}>
                <span className="dc-mono dc-tier-code">{it.code}</span>
                <h3 className="dc-h3">{it.name}</h3>
                <p className="dc-body">{it.desc}</p>
              </li>
            ))}
          </Rise>
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap dc-split">
          <SectionHead
            kicker={t('net-s3-kicker', { defaultValue: 'Under attack' })}
            heading={t('net-s3-heading', { defaultValue: 'Mitigation that is on before the page loads' })}
            lede={t('net-s3-lede', {
              defaultValue:
                'Volumetric scrubbing is always in path rather than triggered by a support ticket, because a mitigation that starts after a human notices has already missed the first four minutes.',
            })}
          />
          <Ledger>
            <LedgerRow term={t('net-ddos-capacity', { defaultValue: 'Capacity' })}>
              {t('net-ddos-capacity-desc', {
                defaultValue:
                  '18 Tbps of scrubbing across six centres, sized against the largest attack seen on the internet rather than the largest we have taken.',
              })}
            </LedgerRow>
            <LedgerRow term={t('net-ddos-detect', { defaultValue: 'Detection' })}>
              {t('net-ddos-detect-desc', {
                defaultValue:
                  'Flow telemetry sampled at every border, with automatic diversion inside 10 seconds of a signature crossing threshold.',
              })}
            </LedgerRow>
            <LedgerRow term={t('net-ddos-l7', { defaultValue: 'Application layer' })}>
              {t('net-ddos-l7-desc', {
                defaultValue:
                  'Optional reverse proxy with rate limiting and bot scoring, for the attacks that arrive as valid requests at a plausible rate.',
              })}
            </LedgerRow>
            <LedgerRow term={t('net-ddos-report', { defaultValue: 'Afterwards' })}>
              {t('net-ddos-report-desc', {
                defaultValue:
                  'A written incident report within one working day, including what got through, not only what was stopped.',
              })}
            </LedgerRow>
          </Ledger>
        </div>
      </section>

      <ClosingBand
        kicker={t('net-cta-kicker', { defaultValue: 'Peering' })}
        heading={t('net-cta-heading', { defaultValue: 'Open peering policy' })}
        body={t('net-cta-body', {
          defaultValue:
            'We peer with anyone at any exchange we are on, with no ratio requirement and no minimum traffic. Send a note and a PeeringDB entry and it will be up within a week.',
        })}
      >
        <Cta to="/rmh-datacenter/contact" intent="Peering">
          {t('net-cta-button', { defaultValue: 'Ask about peering' })}
        </Cta>
      </ClosingBand>
    </>
  );
}
