/**
 * /rmh-datacenter/platform — five products as five slabs of one stack: you choose how many layers you want us to own.
 *
 * Layers run from the floor up: colocation, bare metal, accelerated compute, storage, resilience. The slider is "stop
 * caring at layer N": slabs 1 to N are ours (filled), the rest are yours (outline), and the readout says so in words
 * ("You own 2 layers, we own 3"), never by fill alone. Choosing a slab, or its tab, pulls it out of the stack and opens
 * its datasheet in the drawer. The five datasheets are all in the page; the unchosen four are `hidden`.
 *
 * Each product keeps its anchor (`#colocation`, `#bare-metal`, `#accelerated`, `#storage`, `#resilience`): the overview
 * and the ventures hub link to them, so a hash selects its slab on arrival and when it changes. Pricing is deliberately
 * shaped as "what the meter reads" rather than a per-month figure: every one of these is quoted against a load.
 */
import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { DcLink } from './chrome';

type ProductId = 'colocation' | 'bare-metal' | 'accelerated' | 'storage' | 'resilience';

interface Row {
  code?: string;
  term: string;
  desc: string;
  chip?: string;
}
interface Product {
  id: ProductId;
  code: string;
  name: string;
  heading: string;
  lede: string;
  rows: Row[];
}

/** The drawing on the top face of each slab. */
function Pictogram({ id }: { id: ProductId }) {
  return (
    <svg className="pf-pic" viewBox="0 0 64 64" aria-hidden="true">
      {id === 'colocation' && (
        <g>
          <rect x="18" y="6" width="28" height="52" />
          {[14, 22, 30, 38, 46].map((y) => (
            <path key={y} d={`M22 ${y}H42M38 ${y + 3}h4`} />
          ))}
        </g>
      )}
      {id === 'bare-metal' && (
        <g>
          <rect x="6" y="22" width="52" height="20" />
          <path d="M12 28H30M12 36H30M40 32h10" />
          <circle cx="47" cy="29" r="1.6" />
        </g>
      )}
      {id === 'accelerated' && (
        <g>
          <rect x="14" y="14" width="36" height="36" />
          <rect x="24" y="24" width="16" height="16" />
          {[20, 32, 44].map((v) => (
            <path key={v} d={`M${v} 6V14M${v} 50V58M6 ${v}H14M50 ${v}H58`} />
          ))}
        </g>
      )}
      {id === 'storage' && (
        <g>
          {[8, 22, 36].map((y) => (
            <g key={y}>
              <ellipse cx="32" cy={y + 6} rx="22" ry="7" />
              <path d={`M10 ${y + 6}V${y + 14}M54 ${y + 6}V${y + 14}`} />
            </g>
          ))}
          <path d="M10 56a22 7 0 0 0 44 0" />
        </g>
      )}
      {id === 'resilience' && (
        <g>
          <rect x="4" y="18" width="22" height="30" />
          <rect x="38" y="18" width="22" height="30" />
          <path d="M26 28H38M34 24l4 4-4 4M38 40H26M30 36l-4 4 4 4" />
        </g>
      )}
    </svg>
  );
}

/** One slab of the stack: a top face and two sides, so the stack is a real solid under CSS 3D. */
function Slab({
  id,
  index,
  ours,
  active,
  onPick,
}: {
  id: ProductId;
  index: number;
  ours: boolean;
  active: boolean;
  onPick: (id: ProductId) => void;
}) {
  return (
    <div
      className="pf-slab"
      data-ours={ours ? 'true' : 'false'}
      data-active={active ? 'true' : undefined}
      style={{ '--i': index } as CSSProperties}
      onClick={() => onPick(id)}
      aria-hidden="true"
    >
      <span className="pf-face pf-top">
        <Pictogram id={id} />
        <b className="pf-no">{index + 1}</b>
      </span>
      <span className="pf-face pf-front" />
      <span className="pf-face pf-side" />
    </div>
  );
}

function Datasheet({ p, active, children }: { p: Product; active: boolean; children?: ReactNode }) {
  const sub = p.heading.includes(' — ') ? p.heading.slice(p.heading.indexOf(' — ') + 3) : p.heading;
  return (
    <section id={p.id} className="pf-sheet" hidden={!active} aria-labelledby={`${p.id}-h`}>
      <p className="pf-code">{p.code}</p>
      <h2 id={`${p.id}-h`} className="pf-name">
        {p.name}
      </h2>
      <p className="pf-sub">{sub}</p>
      <p className="pf-lede">{p.lede}</p>
      <dl className="pf-spec">
        {p.rows.map((r) => (
          <div key={r.term} className="pf-row">
            <dt>
              {r.code ? <span className="pf-rowcode">{r.code}</span> : null}
              {r.term}
            </dt>
            <dd>
              {r.desc}
              {r.chip ? <span className="pf-chip">{r.chip}</span> : null}
            </dd>
          </div>
        ))}
      </dl>
      {children}
    </section>
  );
}

export default function PlatformPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const stage = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState<ProductId>('colocation');
  const [owned, setOwned] = useState(2);

  const products: Product[] = [
    {
      id: 'colocation',
      code: 'PL-01',
      name: t('home-pl-colo-name', { defaultValue: 'Colocation' }),
      heading: t('plat-colo-heading', { defaultValue: 'Colocation — your hardware, our floor' }),
      lede: t('plat-colo-lede', {
        defaultValue:
          'Half racks, full racks and locked cages from a quarter cabinet to a private suite. Sold by drawn kilowatts rather than by rack unit, so a half-empty cabinet full of GPUs is priced honestly and a full cabinet of storage is not penalised for existing.',
      }),
      rows: [
        {
          term: t('plat-colo-t1', { defaultValue: 'Power' }),
          desc: t('plat-colo-t1-desc', {
            defaultValue:
              'A+B feeds from separate UPS trains and separate generators, metered per PDU and readable through the API. Standard cabinets are provisioned to 12 kW; high-density rows go to 40 kW on liquid.',
          }),
        },
        {
          term: t('plat-colo-t2', { defaultValue: 'Remote hands' }),
          desc: t('plat-colo-t2-desc', {
            defaultValue:
              'Staffed 24/7 at every campus, with a 15-minute response commitment on a P1. Reboots, media swaps and cabling are included; anything longer than an hour is quoted before it starts.',
          }),
        },
        {
          term: t('plat-colo-t3', { defaultValue: 'Cross-connects' }),
          desc: t('plat-colo-t3-desc', {
            defaultValue:
              'A one-time install fee and no monthly rent. Connecting to another tenant in the same building should not be an annuity, and treating it as one is why so much traffic takes a detour through an exchange.',
          }),
        },
        {
          term: t('plat-colo-t4', { defaultValue: 'Change windows' }),
          desc: t('plat-colo-t4-desc', {
            defaultValue:
              'Published a quarter ahead, because we schedule our own platform migrations against the same calendar. Emergency work is announced within 30 minutes of the decision, not after it.',
          }),
        },
      ],
    },
    {
      id: 'bare-metal',
      code: 'PL-02',
      name: t('home-pl-metal-name', { defaultValue: 'Bare metal' }),
      heading: t('plat-metal-heading', { defaultValue: 'Bare metal — a whole machine, provisioned in minutes' }),
      lede: t('plat-metal-lede', {
        defaultValue:
          'Single-tenant servers with no hypervisor between your workload and the silicon: no noisy neighbour, no steal time, and a NUMA topology that is the one on the datasheet.',
      }),
      rows: [
        {
          code: 'GP',
          term: t('plat-metal-gp', { defaultValue: 'General purpose' }),
          desc: t('plat-metal-gp-desc', {
            defaultValue: '32–192 cores, 256 GB–3 TB, dual 25G. The default for application and database tiers.',
          }),
          chip: t('chip-minutes', { defaultValue: 'Ready in ~7 min' }),
        },
        {
          code: 'ST',
          term: t('plat-metal-st', { defaultValue: 'Storage dense' }),
          desc: t('plat-metal-st-desc', {
            defaultValue: 'Up to 1.2 PB raw per chassis on spinning disk, or 240 TB of NVMe for hot sets.',
          }),
          chip: t('chip-raid', { defaultValue: 'Hardware or ZFS' }),
        },
        {
          code: 'MEM',
          term: t('plat-metal-mem', { defaultValue: 'Memory optimised' }),
          desc: t('plat-metal-mem-desc', {
            defaultValue: 'Up to 12 TB of RAM for in-memory databases and analytics that refuse to shard.',
          }),
          chip: t('chip-numa', { defaultValue: 'Pinned NUMA' }),
        },
      ],
    },
    {
      id: 'accelerated',
      code: 'PL-03',
      name: t('home-pl-gpu-name', { defaultValue: 'Accelerated compute' }),
      heading: t('plat-gpu-heading', { defaultValue: 'Accelerated compute — halls built for 40 kW racks' }),
      lede: t('plat-gpu-lede', {
        defaultValue:
          'A training run does not fail because the GPUs are slow; it fails because the rack cannot dissipate them. These halls are direct-to-chip liquid cooled from the slab up, with a coolant distribution unit per row and a dry cooler loop that never touches the building chillers.',
      }),
      rows: [
        {
          term: t('plat-gpu-t1', { defaultValue: 'By the node' }),
          desc: t('plat-gpu-t1-desc', {
            defaultValue:
              'Eight accelerators, NVLink inside the chassis, 400G to the fabric. Hourly, or reserved for a year at roughly a third of that.',
          }),
        },
        {
          term: t('plat-gpu-t2', { defaultValue: 'By the pod' }),
          desc: t('plat-gpu-t2-desc', {
            defaultValue:
              'Thirty-two nodes on a non-blocking rail-optimised fabric, delivered as one scheduler domain with a shared parallel filesystem.',
          }),
        },
        {
          term: t('plat-gpu-t3', { defaultValue: 'Bring your own' }),
          desc: t('plat-gpu-t3-desc', {
            defaultValue:
              'If you already own the accelerators, we will cool them. Liquid-ready cabinets are available in Ashburn, Singapore and Frankfurt with manifolds pre-plumbed.',
          }),
        },
        {
          term: t('plat-gpu-t4', { defaultValue: 'What we tell you first' }),
          desc: t('plat-gpu-t4-desc', {
            defaultValue:
              'Lead time, honestly. Accelerator supply moves, and a delivery date we cannot hold is worth less to you than a slot two months out that we can.',
          }),
        },
      ],
    },
    {
      id: 'storage',
      code: 'PL-04',
      name: t('home-pl-storage-name', { defaultValue: 'Storage' }),
      heading: t('plat-store-heading', { defaultValue: 'Storage — in the same building as the compute' }),
      lede: t('plat-store-lede', {
        defaultValue:
          'Block, object and archive tiers on the same floor as your servers, reachable over a cross-connect rather than the internet — which is the difference between a restore that is a scheduling problem and one that is a budget problem.',
      }),
      rows: [
        {
          term: t('plat-store-block', { defaultValue: 'Block' }),
          desc: t('plat-store-block-desc', {
            defaultValue:
              'Triple-replicated NVMe, single-digit millisecond p99, snapshots that do not stall the writer. Attaches to bare metal and to colocated hosts alike.',
          }),
        },
        {
          term: t('plat-store-object', { defaultValue: 'Object' }),
          desc: t('plat-store-object-desc', {
            defaultValue:
              'S3-compatible, erasure coded across three halls in a region, versioned and object-locked where a retention rule says so. No egress charge within our own network.',
          }),
        },
        {
          term: t('plat-store-archive', { defaultValue: 'Archive' }),
          desc: t('plat-store-archive-desc', {
            defaultValue:
              'LTO in a robot library, two copies in two campuses, retrieval measured in hours and quoted before you commit. Written, verified and periodically re-read rather than assumed.',
          }),
        },
      ],
    },
    {
      id: 'resilience',
      code: 'PL-05',
      name: t('home-pl-dr-name', { defaultValue: 'Resilience' }),
      heading: t('plat-dr-heading', { defaultValue: 'Resilience — a second site, and a rehearsal you cannot skip' }),
      lede: t('plat-dr-lede', {
        defaultValue:
          'A warm standby on a different grid interconnection and a different fibre path, replicated over the backbone at no egress cost. The contract requires two rehearsed failovers a year, because an untested plan is a document rather than a recovery.',
      }),
      rows: [
        {
          code: 'RPO',
          term: t('plat-dr-rpo', { defaultValue: 'Down to 30 seconds' }),
          desc: t('plat-dr-rpo-desc', {
            defaultValue:
              'Continuous block replication between campuses in the same region, or asynchronous across regions.',
          }),
        },
        {
          code: 'RTO',
          term: t('plat-dr-rto', { defaultValue: 'Under 15 minutes' }),
          desc: t('plat-dr-rto-desc', {
            defaultValue: 'Measured at the last rehearsal, not at the design review — and the report is yours.',
          }),
        },
        {
          code: 'TEST',
          term: t('plat-dr-test', { defaultValue: 'Twice a year' }),
          desc: t('plat-dr-test-desc', {
            defaultValue:
              'Scheduled with you, run against production data, and written up whether or not it went well.',
          }),
        },
      ],
    },
  ];

  // A hash from the overview or the menu selects its slab, on arrival and when it changes.
  useEffect(() => {
    const fromHash = () => {
      const id = window.location.hash.slice(1) as ProductId;
      if (products.some((p) => p.id === id)) setActive(id);
    };
    fromHash();
    window.addEventListener('hashchange', fromHash);
    return () => window.removeEventListener('hashchange', fromHash);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the ids are constants; `products` is rebuilt each render
  }, []);

  const pick = (id: ProductId) => {
    setActive(id);
    if (typeof history !== 'undefined') history.replaceState(null, '', `#${id}`);
  };

  // The stack leans a few degrees with the pointer (fine pointers only; the CSS skips it under reduced motion).
  const onMove = (e: React.PointerEvent) => {
    const el = stage.current;
    if (!el || e.pointerType !== 'mouse') return;
    const r = el.getBoundingClientRect();
    el.style.setProperty('--lean', String(((e.clientX - r.left) / r.width - 0.5) * 12));
  };

  const ours = owned;
  const yours = 5 - owned;

  return (
    <div className="pf-page">
      <header className="pf-head">
        <p className="pf-kicker">{t('plat-title', { defaultValue: 'Platform' })}</p>
        <h1 className="pf-h1">
          {t('plat-description', {
            defaultValue: 'The same halls, sold at whichever layer you want to stop caring at.',
          })}
        </h1>
        <p className="pf-intro">
          {t('plat-lede', {
            defaultValue:
              'The same halls, the same power train and the same network, sold at five different depths — from an empty cage you rack yourself to a pod of accelerators we run for you. Moving between them is a contract change, not a migration.',
          })}
        </p>
      </header>
      <div className="pf-grid">
        <div className="pf-left">
          <div className="pf-stage" ref={stage} onPointerMove={onMove}>
            <div className="pf-stack">
              {products.map((p, i) => (
                <Slab key={p.id} id={p.id} index={i} ours={i < ours} active={p.id === active} onPick={pick} />
              ))}
            </div>
          </div>
          <div className="pf-control">
            <label htmlFor="pf-range" className="pf-clabel">
              {t('plat-slider', { defaultValue: 'Stop caring at layer' })} <b>{ours}</b>
            </label>
            <input
              id="pf-range"
              className="pf-range"
              type="range"
              min={0}
              max={5}
              step={1}
              value={owned}
              onChange={(e) => setOwned(Number(e.target.value))}
              aria-describedby="pf-readout"
            />
            <p id="pf-readout" className="pf-readout" role="status">
              {t('plat-readout', {
                defaultValue: 'You own {{you}} layers, we own {{us}}.',
                you: yours,
                us: ours,
              })}
            </p>
          </div>
        </div>

        <div className="pf-right">
          <div className="pf-drawer">
            <div className="pf-tabs" role="group" aria-label={t('plat-tabs', { defaultValue: 'The five products' })}>
              {products.map((p, i) => (
                <button
                  key={p.id}
                  type="button"
                  className="pf-tab"
                  aria-pressed={p.id === active}
                  onClick={() => pick(p.id)}
                >
                  <span className="pf-tab-n">{i + 1}</span>
                  <span className="pf-tab-t">{p.name}</span>
                </button>
              ))}
            </div>
            {products.map((p) => (
              <Datasheet key={p.id} p={p} active={p.id === active} />
            ))}
          </div>
        </div>
      </div>

      <footer className="pf-cta">
        <h2 className="pf-cta-h">{t('plat-cta-heading', { defaultValue: 'Send a load, get a hall' })}</h2>
        <p className="pf-cta-p">
          {t('plat-cta-body', {
            defaultValue:
              'Kilowatts, cabinets, regions and compliance obligations. A quote comes back within two working days, with the campuses that do not fit named as well as the ones that do.',
          })}
        </p>
        <div className="pf-cta-row">
          <DcLink to="/rmh-datacenter/contact" className="pf-btn">
            {t('request-capacity', { defaultValue: 'Request capacity' })}
          </DcLink>
          <DcLink to="/rmh-datacenter/sla" className="pf-link">
            {t('plat-cta-sla', { defaultValue: 'Read the service levels' })}
          </DcLink>
        </div>
      </footer>
    </div>
  );
}
