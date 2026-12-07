/**
 * /rmh-datacenter/facilities — the estate, campus by campus, as a row of reliquaries.
 *
 * Each campus draws its OWN hall — `Campus.hall` feeds the same loft the front page uses — so the shape beside
 * Singapore is a short, tall, liquid-cooled box and the one beside Ashburn a long one. Each reliquary opens onto the
 * campus's own page (`/rmh-datacenter/facilities/<id>`); the old in-page anchors (`#ash-01`…) still land on its panel.
 */
import { useTranslation } from 'react-i18next';
import { CAMPUSES, TOTAL_HALLS, TOTAL_LAND_BANK_MW, TOTAL_MW } from '@/lib/datacenter/campuses';
import { HallDiagram } from './HallDiagram';
import { OrganMeter } from './ornament';
import {
  Cartouche,
  Cartouches,
  ClosingBand,
  Cta,
  DcLink,
  Divider,
  Frame,
  Ledger,
  LedgerRow,
  PageHero,
  SectionHead,
} from './shared';
import { Draw } from './motion/Draw';
import { Rise } from './motion/Rise';
import { useCampusNames } from './useCampusNames';
import { useCampusCopy } from './campus-copy';
import { Disintegrate } from '@/components/venture-fx';
import { hallPicturePath } from '@/lib/datacenter/pictures';

/** The five layers between the road and a cage, shared with the hall tour. */
export function useSecurityLayers(): { code: string; name: string; desc: string }[] {
  const { t } = useTranslation('c-rmh-datacenter');
  return [
    {
      code: 'L1 · L2',
      name: t('sec-perimeter-name', { defaultValue: 'Perimeter and lobby' }),
      desc: t('sec-perimeter-desc', {
        defaultValue:
          'Anti-ram fencing, vehicle traps and a staffed lobby where every visit is against a named ticket raised at least 24 hours ahead.',
      }),
    },
    {
      code: 'L3',
      name: t('sec-mantrap-name', { defaultValue: 'Mantrap' }),
      desc: t('sec-mantrap-desc', {
        defaultValue:
          'A single-occupancy interlock with weight and badge agreement — the door behind you closes before the one in front opens, and tailgating is a physical impossibility rather than a policy.',
      }),
    },
    {
      code: 'L4 · L5',
      name: t('sec-cage-name', { defaultValue: 'Hall and cage' }),
      desc: t('sec-cage-desc', {
        defaultValue:
          'Biometric at the hall door and again at your cage, with a 90-day retained camera record covering every aisle and a per-cabinet electronic lock log you can export.',
      }),
    },
  ];
}

export default function FacilitiesPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const copy = useCampusCopy();
  const layers = useSecurityLayers();

  return (
    <>
      <PageHero
        kicker={t('fac-title', { defaultValue: 'Facilities' })}
        title={t('fac-description', { defaultValue: 'Six campuses we own — halls, power, cooling and committed capacity.' })}
        line={t('fac-lede', {
          defaultValue:
            'Not leased suites inside somebody else’s building. We hold the freehold, the generators and the fibre entering the site, which is why a maintenance window here is one we schedule rather than one we are notified about.',
        })}
      />

      <section className="dc-sec dc-sec-tight">
        <div className="dc-wrap">
          <Cartouches>
            <Cartouche
              label={t('fac-stat-sites', { defaultValue: 'Campuses' })}
              value={String(CAMPUSES.length)}
              note={t('fac-stat-sites-desc', { defaultValue: 'Across three continents' })}
            />
            <Cartouche
              label={t('fac-stat-halls', { defaultValue: 'Halls' })}
              value={String(TOTAL_HALLS)}
              count={{ value: TOTAL_HALLS }}
              note={t('fac-stat-halls-desc', { defaultValue: 'Independently powered and cooled' })}
            />
            <Cartouche
              label={t('fac-stat-power', { defaultValue: 'Contracted' })}
              value={`${TOTAL_MW} MW`}
              count={{ value: TOTAL_MW, suffix: ' MW' }}
              note={t('fac-stat-power-desc', { defaultValue: 'Utility capacity across the estate' })}
              tone="load"
            />
            <Cartouche
              label={t('fac-stat-expansion', { defaultValue: 'Land banked' })}
              value={`${TOTAL_LAND_BANK_MW} MW`}
              count={{ value: TOTAL_LAND_BANK_MW, suffix: ' MW' }}
              note={t('fac-stat-expansion-desc', { defaultValue: 'Permitted and awaiting build' })}
            />
          </Cartouches>
        </div>
      </section>

      {/* One hall to a screen. With motion the halls are one sticky picture in particles that breaks up and re-forms
          as the next campus while its copy scrolls over it; without, each campus is its reliquary and its copy. */}
      <Disintegrate
        className="dc-estate"
        copyClassName="dc-estate-copy"
        background="#0c0a0f"
        aspect={16 / 9}
        chapters={CAMPUSES.map((c) => ({
          id: c.id,
          image: hallPicturePath(c.id),
          alt: t('fac-hall-label', {
            defaultValue: '{{code}}: a hall {{length}} m long, {{width}} m across and {{height}} m to the roof.',
            code: c.code,
            length: c.hall.length,
            width: c.hall.width,
            height: c.hall.height,
          }),
          content: (
            <div id={c.id} className="dc-campus-copy">
              <p className="dc-kicker">
                <span className="dc-mono">{c.code}</span> · {c.region}
              </p>
              <h2 className="dc-h2">{names[c.id]}</h2>
              <p className="dc-body">{copy[c.id].desc}</p>
              <OrganMeter
                label={t('spec-capacity', { defaultValue: 'Committed capacity' })}
                value={`${Math.round(c.committed * 100)}%`}
                ratio={c.committed}
                pressure={c.pressure}
              />
              <Ledger>
                <LedgerRow term={t('spec-halls', { defaultValue: 'Halls' })}>{c.halls}</LedgerRow>
                <LedgerRow term={t('spec-power', { defaultValue: 'Contracted power' })}>{c.megawatts} MW</LedgerRow>
                <LedgerRow term={t('spec-tier', { defaultValue: 'Design standard' })}>{c.tier}</LedgerRow>
                <LedgerRow term={t('spec-pue', { defaultValue: 'PUE (TTM)' })}>{c.pue.toFixed(2)}</LedgerRow>
                <LedgerRow term={t('spec-cooling', { defaultValue: 'Cooling' })}>{copy[c.id].cooling}</LedgerRow>
              </Ledger>
              <DcLink to={`/rmh-datacenter/facilities/${c.id}`} className="dc-link dc-more">
                {t('fac-open-campus', { defaultValue: 'Open the {{name}} campus', name: names[c.id] })}
              </DcLink>
            </div>
          ),
        }))}
        renderStill={(chapter) => {
          const c = CAMPUSES.find((x) => x.id === chapter.id) ?? CAMPUSES[0];
          return (
            <Frame className="dc-campus-relic">
              <Draw>
                <HallDiagram spec={c.hall} className="dc-campus-hall" label={chapter.alt} />
              </Draw>
            </Frame>
          );
        }}
      />

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('fac-sec-kicker', { defaultValue: 'Getting in' })}
            heading={t('fac-sec-heading', { defaultValue: 'Five layers between the road and your cage' })}
          />
          <Rise as="ol" stagger className="dc-layers">
            {layers.map((l) => (
              <li key={l.code}>
                <span className="dc-mono dc-layer-code">{l.code}</span>
                <h3 className="dc-h3">{l.name}</h3>
                <p className="dc-body">{l.desc}</p>
              </li>
            ))}
          </Rise>
          <p className="dc-note">
            {t('spec-access-value', {
              defaultValue: 'Five layers, mantrap, biometric at the cage, escorted remote hands 24/7',
            })}
          </p>
        </div>
      </section>

      <ClosingBand
        kicker={t('fac-cta-kicker', { defaultValue: 'Site tour' })}
        heading={t('fac-cta-heading', { defaultValue: 'Walk the hall before you sign for it' })}
        body={t('fac-cta-body', {
          defaultValue:
            'Tours run on weekday mornings at every campus, escorted by the engineer who runs that floor rather than by a salesperson.',
        })}
      >
        <Cta to="/rmh-datacenter/contact" intent="Site tour">
          {t('book-a-tour', { defaultValue: 'Book a tour' })}
        </Cta>
        <Cta to="/rmh-datacenter/tour" variant="line">
          {t('fac-tour-online', { defaultValue: 'Take the tour from here first' })}
        </Cta>
      </ClosingBand>
    </>
  );
}
