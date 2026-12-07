/**
 * /rmh-datacenter/platform — the five ways to buy the building, as five side chapels.
 *
 * Each product is an anchored section (`#colocation`, `#bare-metal`, `#accelerated`, `#storage`, `#resilience`)
 * because the overview's arcade and the ventures hub deep-link into one. Pricing is deliberately shaped as "what the
 * meter reads" rather than a per-month figure: every one of these is quoted against a load, and a table of headline
 * prices would be the one part of this site that goes stale without anybody noticing.
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { ArchHead, Glyph, type GlyphId } from './ornament';
import { ClosingBand, Cta, Divider, Ledger, LedgerRow, PageHero } from './shared';
import { Draw } from './motion/Draw';
import { Rise } from './motion/Rise';
import { MomentumField, type MomentumBody } from '@/components/venture-fx';

/** The five products as reliquary objects to handle: gilt for the floor and the metal, jewels for the rest. */
function useRelics(): MomentumBody[] {
  const { t } = useTranslation('c-rmh-datacenter');
  return [
    { shape: 'box', color: '#d4af5a', metalness: 1, roughness: 0.28, size: 0.2, href: '#colocation', label: t('home-pl-colo-name', { defaultValue: 'Colocation' }) },
    { shape: 'cylinder', color: '#c9a24a', metalness: 1, roughness: 0.22, size: 0.17, href: '#bare-metal', label: t('home-pl-metal-name', { defaultValue: 'Bare metal' }) },
    { shape: 'icosahedron', color: '#c93a51', metalness: 0.3, roughness: 0.14, clearcoat: 1, size: 0.18, href: '#accelerated', label: t('home-pl-gpu-name', { defaultValue: 'Accelerated compute' }) },
    { shape: 'dodecahedron', color: '#3f72d6', metalness: 0.3, roughness: 0.16, clearcoat: 1, size: 0.17, href: '#storage', label: t('home-pl-storage-name', { defaultValue: 'Storage' }) },
    { shape: 'torus', color: '#2fa07a', metalness: 0.4, roughness: 0.2, clearcoat: 1, size: 0.16, href: '#resilience', label: t('home-pl-dr-name', { defaultValue: 'Resilience' }) },
  ];
}

function Chapel({
  id,
  code,
  heading,
  lede,
  children,
}: {
  id: GlyphId;
  code: string;
  heading: string;
  lede: string;
  children: ReactNode;
}) {
  return (
    <section id={id} className="dc-sec dc-chapel-sec" aria-labelledby={`${id}-h`}>
      <div className="dc-wrap dc-chapel-grid">
        <Draw className="dc-chapel-altar">
          <ArchHead />
          <Glyph id={id} />
          <span className="dc-mono dc-chapel-code">{code}</span>
        </Draw>
        <Rise className="dc-chapel-body">
          <h2 id={`${id}-h`} className="dc-h2">
            {heading}
          </h2>
          <p className="dc-lede">{lede}</p>
          {children}
        </Rise>
      </div>
    </section>
  );
}

/** A row of named tiers (`code`, name, description, and an optional chip). */
function Tiers({ items }: { items: { code: string; name: string; desc: string; chip?: string }[] }) {
  return (
    <ul className="dc-tiers">
      {items.map((it) => (
        <li key={it.code}>
          <span className="dc-mono dc-tier-code">{it.code}</span>
          <h3 className="dc-h3">{it.name}</h3>
          <p className="dc-body">{it.desc}</p>
          {it.chip ? <span className="dc-chip">{it.chip}</span> : null}
        </li>
      ))}
    </ul>
  );
}

export default function PlatformPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const relics = useRelics();
  return (
    <>
      <PageHero
        kicker={t('plat-title', { defaultValue: 'Platform' })}
        title={t('plat-description', { defaultValue: 'The same halls, sold at whichever layer you want to stop caring at.' })}
        line={t('plat-lede', {
          defaultValue:
            'The same halls, the same power train and the same network, sold at five different depths — from an empty cage you rack yourself to a pod of accelerators we run for you. Moving between them is a contract change, not a migration.',
        })}
        art={
          // Five relics to strike, drag and throw; tapping one goes to its chapel. Without WebGL they are a list of
          // links to the same chapels.
          <MomentumField
            bodies={relics}
            label={t('plat-relics-label', { defaultValue: 'The five products, as objects to handle' })}
            lights={{ sky: '#f3d98b', ground: '#1a1424', key: '#fff2cc', intensity: 1.1 }}
            className="dc-relics"
          />
        }
      />

      <Chapel
        id="colocation"
        code="PL-01"
        heading={t('plat-colo-heading', { defaultValue: 'Colocation — your hardware, our floor' })}
        lede={t('plat-colo-lede', {
          defaultValue:
            'Half racks, full racks and locked cages from a quarter cabinet to a private suite. Sold by drawn kilowatts rather than by rack unit, so a half-empty cabinet full of GPUs is priced honestly and a full cabinet of storage is not penalised for existing.',
        })}
      >
        <Ledger>
          <LedgerRow term={t('plat-colo-t1', { defaultValue: 'Power' })}>
            {t('plat-colo-t1-desc', {
              defaultValue:
                'A+B feeds from separate UPS trains and separate generators, metered per PDU and readable through the API. Standard cabinets are provisioned to 12 kW; high-density rows go to 40 kW on liquid.',
            })}
          </LedgerRow>
          <LedgerRow term={t('plat-colo-t2', { defaultValue: 'Remote hands' })}>
            {t('plat-colo-t2-desc', {
              defaultValue:
                'Staffed 24/7 at every campus, with a 15-minute response commitment on a P1. Reboots, media swaps and cabling are included; anything longer than an hour is quoted before it starts.',
            })}
          </LedgerRow>
          <LedgerRow term={t('plat-colo-t3', { defaultValue: 'Cross-connects' })}>
            {t('plat-colo-t3-desc', {
              defaultValue:
                'A one-time install fee and no monthly rent. Connecting to another tenant in the same building should not be an annuity, and treating it as one is why so much traffic takes a detour through an exchange.',
            })}
          </LedgerRow>
          <LedgerRow term={t('plat-colo-t4', { defaultValue: 'Change windows' })}>
            {t('plat-colo-t4-desc', {
              defaultValue:
                'Published a quarter ahead, because we schedule our own platform migrations against the same calendar. Emergency work is announced within 30 minutes of the decision, not after it.',
            })}
          </LedgerRow>
        </Ledger>
      </Chapel>

      <Divider />

      <Chapel
        id="bare-metal"
        code="PL-02"
        heading={t('plat-metal-heading', { defaultValue: 'Bare metal — a whole machine, provisioned in minutes' })}
        lede={t('plat-metal-lede', {
          defaultValue:
            'Single-tenant servers with no hypervisor between your workload and the silicon: no noisy neighbour, no steal time, and a NUMA topology that is the one on the datasheet.',
        })}
      >
        <Tiers
          items={[
            {
              code: 'GP',
              name: t('plat-metal-gp', { defaultValue: 'General purpose' }),
              desc: t('plat-metal-gp-desc', {
                defaultValue: '32–192 cores, 256 GB–3 TB, dual 25G. The default for application and database tiers.',
              }),
              chip: t('chip-minutes', { defaultValue: 'Ready in ~7 min' }),
            },
            {
              code: 'ST',
              name: t('plat-metal-st', { defaultValue: 'Storage dense' }),
              desc: t('plat-metal-st-desc', {
                defaultValue: 'Up to 1.2 PB raw per chassis on spinning disk, or 240 TB of NVMe for hot sets.',
              }),
              chip: t('chip-raid', { defaultValue: 'Hardware or ZFS' }),
            },
            {
              code: 'MEM',
              name: t('plat-metal-mem', { defaultValue: 'Memory optimised' }),
              desc: t('plat-metal-mem-desc', {
                defaultValue: 'Up to 12 TB of RAM for in-memory databases and analytics that refuse to shard.',
              }),
              chip: t('chip-numa', { defaultValue: 'Pinned NUMA' }),
            },
          ]}
        />
      </Chapel>

      <Divider />

      <Chapel
        id="accelerated"
        code="PL-03"
        heading={t('plat-gpu-heading', { defaultValue: 'Accelerated compute — halls built for 40 kW racks' })}
        lede={t('plat-gpu-lede', {
          defaultValue:
            'A training run does not fail because the GPUs are slow; it fails because the rack cannot dissipate them. These halls are direct-to-chip liquid cooled from the slab up, with a coolant distribution unit per row and a dry cooler loop that never touches the building chillers.',
        })}
      >
        <Ledger>
          <LedgerRow term={t('plat-gpu-t1', { defaultValue: 'By the node' })}>
            {t('plat-gpu-t1-desc', {
              defaultValue:
                'Eight accelerators, NVLink inside the chassis, 400G to the fabric. Hourly, or reserved for a year at roughly a third of that.',
            })}
          </LedgerRow>
          <LedgerRow term={t('plat-gpu-t2', { defaultValue: 'By the pod' })}>
            {t('plat-gpu-t2-desc', {
              defaultValue:
                'Thirty-two nodes on a non-blocking rail-optimised fabric, delivered as one scheduler domain with a shared parallel filesystem.',
            })}
          </LedgerRow>
          <LedgerRow term={t('plat-gpu-t3', { defaultValue: 'Bring your own' })}>
            {t('plat-gpu-t3-desc', {
              defaultValue:
                'If you already own the accelerators, we will cool them. Liquid-ready cabinets are available in Ashburn, Singapore and Frankfurt with manifolds pre-plumbed.',
            })}
          </LedgerRow>
          <LedgerRow term={t('plat-gpu-t4', { defaultValue: 'What we tell you first' })}>
            {t('plat-gpu-t4-desc', {
              defaultValue:
                'Lead time, honestly. Accelerator supply moves, and a delivery date we cannot hold is worth less to you than a slot two months out that we can.',
            })}
          </LedgerRow>
        </Ledger>
      </Chapel>

      <Divider />

      <Chapel
        id="storage"
        code="PL-04"
        heading={t('plat-store-heading', { defaultValue: 'Storage — in the same building as the compute' })}
        lede={t('plat-store-lede', {
          defaultValue:
            'Block, object and archive tiers on the same floor as your servers, reachable over a cross-connect rather than the internet — which is the difference between a restore that is a scheduling problem and one that is a budget problem.',
        })}
      >
        <Ledger>
          <LedgerRow term={t('plat-store-block', { defaultValue: 'Block' })}>
            {t('plat-store-block-desc', {
              defaultValue:
                'Triple-replicated NVMe, single-digit millisecond p99, snapshots that do not stall the writer. Attaches to bare metal and to colocated hosts alike.',
            })}
          </LedgerRow>
          <LedgerRow term={t('plat-store-object', { defaultValue: 'Object' })}>
            {t('plat-store-object-desc', {
              defaultValue:
                'S3-compatible, erasure coded across three halls in a region, versioned and object-locked where a retention rule says so. No egress charge within our own network.',
            })}
          </LedgerRow>
          <LedgerRow term={t('plat-store-archive', { defaultValue: 'Archive' })}>
            {t('plat-store-archive-desc', {
              defaultValue:
                'LTO in a robot library, two copies in two campuses, retrieval measured in hours and quoted before you commit. Written, verified and periodically re-read rather than assumed.',
            })}
          </LedgerRow>
        </Ledger>
      </Chapel>

      <Divider />

      <Chapel
        id="resilience"
        code="PL-05"
        heading={t('plat-dr-heading', { defaultValue: 'Resilience — a second site, and a rehearsal you cannot skip' })}
        lede={t('plat-dr-lede', {
          defaultValue:
            'A warm standby on a different grid interconnection and a different fibre path, replicated over the backbone at no egress cost. The contract requires two rehearsed failovers a year, because an untested plan is a document rather than a recovery.',
        })}
      >
        <Tiers
          items={[
            {
              code: 'RPO',
              name: t('plat-dr-rpo', { defaultValue: 'Down to 30 seconds' }),
              desc: t('plat-dr-rpo-desc', {
                defaultValue:
                  'Continuous block replication between campuses in the same region, or asynchronous across regions.',
              }),
            },
            {
              code: 'RTO',
              name: t('plat-dr-rto', { defaultValue: 'Under 15 minutes' }),
              desc: t('plat-dr-rto-desc', {
                defaultValue: 'Measured at the last rehearsal, not at the design review — and the report is yours.',
              }),
            },
            {
              code: 'TEST',
              name: t('plat-dr-test', { defaultValue: 'Twice a year' }),
              desc: t('plat-dr-test-desc', {
                defaultValue:
                  'Scheduled with you, run against production data, and written up whether or not it went well.',
              }),
            },
          ]}
        />
      </Chapel>

      <ClosingBand
        kicker={t('plat-cta-kicker', { defaultValue: 'Quoting' })}
        heading={t('plat-cta-heading', { defaultValue: 'Send a load, get a hall' })}
        body={t('plat-cta-body', {
          defaultValue:
            'Kilowatts, cabinets, regions and compliance obligations. A quote comes back within two working days, with the campuses that do not fit named as well as the ones that do.',
        })}
      >
        <Cta to="/rmh-datacenter/contact">{t('request-capacity', { defaultValue: 'Request capacity' })}</Cta>
        <Cta to="/rmh-datacenter/sla" variant="line">
          {t('plat-cta-sla', { defaultValue: 'Read the service levels' })}
        </Cta>
      </ClosingBand>
    </>
  );
}
