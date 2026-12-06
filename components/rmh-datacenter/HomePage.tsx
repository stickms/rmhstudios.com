/**
 * RMH Datacenter — the overview, the west front of the Cathedral of compute.
 *
 * A rose window glazed with the estate's own figures opens the page (one lobe per campus, glazed by its PUE; the
 * inner ring is committed capacity), then a pinned scene walks down the nave of the anchor hall — the floor, the power
 * train, the cooling, the network — while the hall's real wireframe holds still beside it. The five platform products
 * follow as an arcade of chapels and the six campuses as reliquaries.
 *
 * Every figure is derived from `lib/datacenter/campuses.ts` rather than typed into the copy, so the front page and the
 * campus pages cannot disagree.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { CAMPUSES, FLEET_PUE, METER_UNITS, TOTAL_MW, ANCHOR, meterUnits } from '@/lib/datacenter/campuses';
import { HallDiagram } from './HallDiagram';
import { ArchHead, Glyph, OrganMeter, RoseWindow, type GlyphId } from './ornament';
import { Cartouche, Cartouches, ClosingBand, Cta, DcLink, Divider, SectionHead } from './shared';
import { Draw } from './motion/Draw';
import { Rise } from './motion/Rise';
import { PinnedScene } from './motion/PinnedScene';
import { campusLobes, FLEET_COMMITTED } from './glass';
import { Cylinder, Tunnel } from '@/components/venture-fx';
import { useCampusNames } from './useCampusNames';

function useProducts(): { id: GlyphId; code: string; name: string; desc: string }[] {
  const { t } = useTranslation('c-rmh-datacenter');
  return [
    {
      id: 'colocation',
      code: 'PL-01',
      name: t('home-pl-colo-name', { defaultValue: 'Colocation' }),
      desc: t('home-pl-colo-desc', {
        defaultValue:
          'Locked cages, full racks and half racks on a raised floor, with A+B feeds, metered PDUs and your own hands on your own hardware.',
      }),
    },
    {
      id: 'bare-metal',
      code: 'PL-02',
      name: t('home-pl-metal-name', { defaultValue: 'Bare metal' }),
      desc: t('home-pl-metal-desc', {
        defaultValue:
          'Dedicated servers provisioned in minutes, with no hypervisor between your workload and the silicon it was sized for.',
      }),
    },
    {
      id: 'accelerated',
      code: 'PL-03',
      name: t('home-pl-gpu-name', { defaultValue: 'Accelerated compute' }),
      desc: t('home-pl-gpu-desc', {
        defaultValue:
          'Direct-to-chip liquid cooled GPU halls built for training runs that would trip a 6 kW rack, sold by the node or by the pod.',
      }),
    },
    {
      id: 'storage',
      code: 'PL-04',
      name: t('home-pl-storage-name', { defaultValue: 'Storage' }),
      desc: t('home-pl-storage-desc', {
        defaultValue:
          'NVMe block, S3-compatible object and tape archive in the same building as your compute, so a restore is a cross-connect rather than an egress bill.',
      }),
    },
    {
      id: 'resilience',
      code: 'PL-05',
      name: t('home-pl-dr-name', { defaultValue: 'Resilience' }),
      desc: t('home-pl-dr-desc', {
        defaultValue:
          'A warm second site on another grid and another fibre path, with a failover you are contractually required to rehearse twice a year.',
      }),
    },
  ];
}

/** The pinned scene's drawing: the anchor hall under a lancet arch, its organ of racks rising with the scroll. */
function Nave({ step, caption }: { step: number; caption: string }) {
  return (
    <figure className="dc-nave" data-step={step}>
      <Draw className="dc-nave-art">
        <ArchHead className="dc-nave-arch" />
        <HallDiagram spec={ANCHOR.hall} className="dc-nave-hall" label="" />
        <div className="dc-nave-pipes" aria-hidden="true">
          {Array.from({ length: 18 }, (_, i) => (
            <span key={i} style={{ '--i': i } as CSSProperties} />
          ))}
        </div>
      </Draw>
      <figcaption className="dc-caption">{caption}</figcaption>
    </figure>
  );
}

export default function HomePage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const products = useProducts();
  const lit = meterUnits(FLEET_COMMITTED, METER_UNITS);
  const committedPct = Math.round(FLEET_COMMITTED * 100);

  const steps = [
    {
      id: 'nave-floor',
      kicker: t('s01-kicker', { defaultValue: 'The floor' }),
      heading: t('s01-heading', { defaultValue: 'We were the first tenant, so the hall is built like one' }),
      body: t('s01-lede', {
        defaultValue:
          'Most colocation is a landlord business: someone builds the shell, and the people running workloads inside it are somebody else. Every RMH hall was specified by the team that had to run a platform in it — which is why the power density, the cross-connect fees and the change-window policy all look like they were written by a tenant.',
      }),
      points: [
        t('s01-f1', { defaultValue: 'Racks sold at the density they can actually draw' }),
        t('s01-f2', { defaultValue: 'Cross-connects are a one-time fee, never a monthly rent' }),
        t('s01-f3', { defaultValue: 'Maintenance windows published a quarter ahead' }),
        t('s01-f4', { defaultValue: 'The same change calendar we schedule our own migrations against' }),
      ],
      to: '/rmh-datacenter/tour' as const,
      cta: t('home-nave-tour', { defaultValue: 'Walk the hall' }),
    },
    {
      id: 'nave-power',
      kicker: t('home-nave-power-kicker', { defaultValue: 'The power train' }),
      heading: t('home-nave-power-heading', { defaultValue: 'Two of everything, each able to carry the hall alone' }),
      body: t('home-nave-power-body', {
        defaultValue:
          'Two utility feeds, two lithium-ion UPS trains holding the full load for eight minutes, an N+1 generator plant with 72 hours of fuel on site, and an A+B busway to every cabinet metered per outlet.',
      }),
      points: [],
      to: '/rmh-datacenter/power' as const,
      cta: t('read-the-power-file', { defaultValue: 'How the power train is built' }),
    },
    {
      id: 'nave-cooling',
      kicker: t('home-nave-cool-kicker', { defaultValue: 'The cooling' }),
      heading: t('pow-s3-heading', { defaultValue: 'Three loops, chosen by climate' }),
      body: t('pow-s3-lede', {
        defaultValue:
          'There is no single right cooling design; there is a right one for the ambient outside the wall. Each campus was built for its own climate rather than to a group standard.',
      }),
      points: [],
      to: '/rmh-datacenter/cooling' as const,
      cta: t('home-nave-cool-cta', { defaultValue: 'See the thermal window' }),
    },
    {
      id: 'nave-network',
      kicker: t('home-nave-net-kicker', { defaultValue: 'The network' }),
      heading: t('home-nave-net-heading', { defaultValue: 'Six campuses on one autonomous system' }),
      body: t('net-lede', {
        defaultValue:
          'The campuses are not six unrelated facilities that happen to share a logo. They sit on one autonomous system with lit fibre between them, so traffic between two RMH halls never touches the public internet and is never billed as egress.',
      }),
      points: [],
      to: '/rmh-datacenter/network' as const,
      cta: t('home-nave-net-cta', { defaultValue: 'Read the latency matrix' }),
    },
  ];

  return (
    <>
      <section className="dc-hero">
        <div className="dc-wrap dc-hero-inner">
          <Rise className="dc-hero-copy">
            <p className="dc-kicker">{t('page-description', { defaultValue: 'The infrastructure arm — floor space, power and the network already in it.' })}</p>
            <h1 className="dc-display">
              {t('hero-heading', { defaultValue: 'Floor space, power and a network that is already there.' })}
            </h1>
            <p className="dc-lede dc-illuminated">
              {t('hero-lede', {
                defaultValue:
                  'RMH Datacenter is the infrastructure arm of RMH Studios. We build and run the halls the rest of the group sits in — six owned campuses, a private backbone between all of them — and we sell the space, the power and the cooling we did not use.',
              })}
            </p>
            <div className="dc-actions">
              <Cta to="/rmh-datacenter/platform">{t('see-the-platform', { defaultValue: 'See the platform' })}</Cta>
              <Cta to="/rmh-datacenter/contact" variant="line">
                {t('request-capacity', { defaultValue: 'Request capacity' })}
              </Cta>
            </div>
          </Rise>
          <figure className="dc-hero-rose">
            <Draw duration={2.2}>
              <RoseWindow
                lobes={campusLobes()}
                lit={lit}
                label={t('home-rose-label', {
                  defaultValue:
                    'A rose window drawn from the estate: six lobes, one per campus, glazed by PUE, and an inner ring of {{units}} lancets with {{lit}} leafed in gold for {{pct}}% committed capacity.',
                  units: METER_UNITS,
                  lit,
                  pct: committedPct,
                })}
              />
            </Draw>
            <figcaption className="dc-caption">
              {t('home-rose-caption', {
                defaultValue:
                  'Each lobe is a campus, glazed by its PUE: sapphire at 1.10 or better, emerald to 1.20, ruby above. The inner ring is the estate’s committed capacity, {{pct}}%.',
                pct: committedPct,
              })}
            </figcaption>
          </figure>
        </div>
      </section>

      <section className="dc-sec dc-sec-tight">
        <div className="dc-wrap">
          <Cartouches>
            <Cartouche
              label={t('stat-sites-label', { defaultValue: 'Campuses' })}
              value={String(CAMPUSES.length)}
              count={{ value: CAMPUSES.length }}
              note={t('stat-sites-desc', { defaultValue: 'Owned and operated, three continents' })}
            />
            <Cartouche
              label={t('stat-power-label', { defaultValue: 'Contracted' })}
              value={`${TOTAL_MW} MW`}
              count={{ value: TOTAL_MW, suffix: ' MW' }}
              note={t('stat-power-desc', { defaultValue: 'Utility capacity across the estate' })}
              tone="load"
            />
            <Cartouche
              label={t('stat-pue-label', { defaultValue: 'Fleet PUE' })}
              value={FLEET_PUE.toFixed(2)}
              note={t('stat-pue-desc', { defaultValue: 'Trailing twelve months, weighted by load' })}
            />
            <Cartouche
              label={t('stat-uptime-label', { defaultValue: 'Committed' })}
              value="99.999%"
              note={t('stat-uptime-desc', { defaultValue: 'Power and cooling availability SLA' })}
            />
          </Cartouches>
        </div>
      </section>

      <PinnedScene
        className="dc-nave-scene"
        label={t('home-nave-label', { defaultValue: 'Down the nave of an RMH hall' })}
        aside={(current) => (
          <Nave
            step={current}
            caption={t('hero-hall-caption', {
              defaultValue: '{{code}} · {{length}} m × {{width}} m × {{height}} m',
              code: ANCHOR.code,
              length: ANCHOR.hall.length,
              width: ANCHOR.hall.width,
              height: ANCHOR.hall.height,
            })}
          />
        )}
        steps={steps.map((s, i) => ({
          id: s.id,
          content: (
            <div className="dc-step">
              <p className="dc-kicker">
                <span className="dc-mono dc-step-n">{String(i + 1).padStart(2, '0')}</span> {s.kicker}
              </p>
              <h2 className="dc-h2">{s.heading}</h2>
              <p className="dc-body">{s.body}</p>
              {s.points.length ? (
                <ul className="dc-points">
                  {s.points.map((p) => (
                    <li key={p}>{p}</li>
                  ))}
                </ul>
              ) : null}
              <DcLink to={s.to} className="dc-link dc-more">
                {s.cta}
              </DcLink>
            </div>
          ),
        }))}
      />

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('s02-kicker', { defaultValue: 'Platform' })}
            heading={t('s02-heading', { defaultValue: 'Five ways to take delivery of the same building' })}
          />
          <Rise as="ul" stagger className="dc-arcade">
            {products.map((p) => (
              <li key={p.id}>
                <DcLink to="/rmh-datacenter/platform" hash={p.id} className="dc-chapel">
                  <Draw className="dc-chapel-art">
                    <ArchHead />
                    <Glyph id={p.id} />
                  </Draw>
                  <span className="dc-mono dc-chapel-code">{p.code}</span>
                  <span className="dc-h3">{p.name}</span>
                  <span className="dc-chapel-desc">{p.desc}</span>
                </DcLink>
              </li>
            ))}
          </Rise>
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('s03-kicker', { defaultValue: 'Campuses' })}
            heading={t('s03-heading', { defaultValue: 'Six sites, and none of them a leased suite' })}
          />
          {/* The six reliquaries stand on a turning ring (drag, wheel, arrows); without motion they are a grid. */}
          <Cylinder
            items={CAMPUSES}
            getKey={(c) => c.id}
            label={t('reliquary-ring-label', { defaultValue: 'The six campuses, on a turning ring' })}
            className="dc-ring"
            listClassName="dc-reliquaries"
            faceClassName="dc-ring-face"
            renderItem={(c) => (
              <DcLink to={`/rmh-datacenter/facilities/${c.id}`} className="dc-reliquary">
                <Draw className="dc-reliquary-art">
                  <HallDiagram spec={c.hall} className="dc-reliquary-hall" label="" />
                </Draw>
                <span className="dc-mono dc-reliquary-code">
                  {c.code} · {c.region}
                </span>
                <span className="dc-h3">{names[c.id]}</span>
                <OrganMeter
                  label={t('meter-committed', { defaultValue: 'Committed' })}
                  value={`${Math.round(c.committed * 100)}%`}
                  ratio={c.committed}
                  pressure={c.pressure}
                />
              </DcLink>
            )}
          />
          <div className="dc-actions">
            <Cta to="/rmh-datacenter/facilities" variant="line">
              {t('all-six-campuses', { defaultValue: 'All six campuses' })}
            </Cta>
          </div>
        </div>
      </section>

      {/* The foot of the nave: gilt streaks rush out of the backbone, then the closing copy comes up. */}
      <Tunnel colors={['#3a2b52', '#d4af5a', '#f6e7bf']} background="#0c0a0f" className="dc-tunnel">
        <ClosingBand
          kicker={t('cta-kicker', { defaultValue: 'Next step' })}
          heading={t('cta-heading', { defaultValue: 'Tell us the load, not the product name' })}
          body={t('cta-body', {
            defaultValue:
              'Kilowatts, cabinets, where your users are and what you have to be compliant with. We will come back with the halls that fit and the ones that do not.',
          })}
        >
          <Cta to="/rmh-datacenter/contact">{t('request-capacity', { defaultValue: 'Request capacity' })}</Cta>
          <Cta to="/rmh-datacenter/power" variant="line">
            {t('read-the-power-file', { defaultValue: 'How the power train is built' })}
          </Cta>
        </ClosingBand>
      </Tunnel>
    </>
  );
}
