/**
 * /rmh-datacenter/sustainability — where every campus buys its power, what it does with its heat and its water, and
 * what we do not claim.
 *
 * The fleet figures are weighted by contracted power and derived from `lib/datacenter/campuses.ts`; the per-campus
 * table is the same rows. Spot grid power counts as zero renewable, and certificates count for nothing, which is why
 * São Paulo reads 0% and why the page says so rather than burying it in a footnote.
 */
import { useTranslation } from 'react-i18next';
import {
  CAMPUSES,
  FLEET_PUE,
  FLEET_RENEWABLE,
  FLEET_WUE,
  TOTAL_HEAT_EXPORT_GWH,
  TOTAL_MW,
} from '@/lib/datacenter/campuses';
import { OrganMeter } from './ornament';
import { Cartouche, Cartouches, ClosingBand, Cta, DcLink, Divider, Frame, Ledger, LedgerRow, PageHero, SectionHead } from './shared';
import { Rise } from './motion/Rise';
import { ClipReveal } from '@/components/venture-fx';
import { LANCET } from './lancet';
import { useCampusNames } from './useCampusNames';
import { useSupplyLabels } from './campus-copy';

export default function SustainabilityPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const supply = useSupplyLabels();
  const renewableMw = CAMPUSES.reduce((n, c) => n + c.renewable * c.megawatts, 0);

  return (
    <>
      <PageHero
        kicker={t('sus-kicker', { defaultValue: 'Sustainability' })}
        title={t('sus-title', { defaultValue: 'Power we can name, heat that goes somewhere, water we count.' })}
        line={t('sus-lede', {
          defaultValue:
            'A datacenter’s footprint is mostly the electricity it buys and the water it evaporates. We publish both per campus, weighted by load, with the campus that flatters us least on the same page as the one that flatters us most.',
        })}
      />

      <section className="dc-sec dc-sec-tight">
        <div className="dc-wrap">
          <ClipReveal shape={LANCET} className="dc-lancet">
            <Cartouches>
              <Cartouche
                label={t('pow-stat-renew', { defaultValue: 'Renewable' })}
                value={`${Math.round(FLEET_RENEWABLE * 100)}%`}
                count={{ value: Math.round(FLEET_RENEWABLE * 100), suffix: '%' }}
                note={t('pow-stat-renew-desc', { defaultValue: 'On PPAs, not unbundled certificates' })}
              />
              <Cartouche
                label={t('pow-stat-pue', { defaultValue: 'Fleet PUE' })}
                value={FLEET_PUE.toFixed(2)}
                note={t('pow-stat-pue-desc', { defaultValue: 'Trailing twelve months, weighted by load' })}
              />
              <Cartouche
                label={t('pow-stat-wue', { defaultValue: 'Fleet WUE' })}
                value={FLEET_WUE.toFixed(2)}
                note={t('pow-stat-wue-desc', { defaultValue: 'Litres of water per kWh of IT load' })}
                tone="load"
              />
              <Cartouche
                label={t('pow-stat-heat', { defaultValue: 'Heat exported' })}
                value={`${TOTAL_HEAT_EXPORT_GWH} GWh`}
                note={t('pow-stat-heat-desc', { defaultValue: 'Into district heating, last twelve months' })}
                tone="load"
              />
            </Cartouches>
          </ClipReveal>
        </div>
      </section>

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('sus-supply-kicker', { defaultValue: 'Sourcing' })}
            heading={t('sus-supply-heading', { defaultValue: 'Where each campus buys its electricity' })}
            lede={t('sus-supply-lede', {
              defaultValue:
                '{{renewable}} of {{total}} contracted megawatts are bought on renewable power purchase agreements or a utility’s own hydro. The rest is grid power, and it is reported as grid power.',
              renewable: Math.round(renewableMw),
              total: TOTAL_MW,
            })}
          />
          <Rise className="dc-table-wrap">
            <table className="dc-table">
              <caption>{t('sus-table-caption', { defaultValue: 'Power sourcing per campus' })}</caption>
              <thead>
                <tr>
                  <th scope="col">{t('cool-th-campus', { defaultValue: 'Campus' })}</th>
                  <th scope="col">{t('campus-supply', { defaultValue: 'Power supply' })}</th>
                  <th scope="col" className="is-num">
                    {t('sus-th-mw', { defaultValue: 'MW' })}
                  </th>
                  <th scope="col" className="is-num">
                    {t('campus-renewable', { defaultValue: 'Renewable share' })}
                  </th>
                </tr>
              </thead>
              <tbody>
                {CAMPUSES.map((c) => (
                  <tr key={c.id}>
                    <th scope="row">
                      <DcLink to={`/rmh-datacenter/facilities/${c.id}`} className="dc-link">
                        <span className="dc-mono">{c.code}</span> {names[c.id]}
                      </DcLink>
                    </th>
                    <td>{supply[c.supply]}</td>
                    <td className="is-num">{c.megawatts}</td>
                    <td className="is-num">{Math.round(c.renewable * 100)}%</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Rise>
          <Rise as="ul" stagger className="dc-meters">
            {CAMPUSES.map((c) => (
              <li key={c.id}>
                <OrganMeter
                  label={`${c.code} · ${names[c.id]}`}
                  value={`${Math.round(c.renewable * 100)}%`}
                  ratio={c.renewable}
                  tone={c.renewable < 0.5 ? 'warning' : 'gilt'}
                />
              </li>
            ))}
          </Rise>
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap dc-split">
          <SectionHead
            kicker={t('sus-heat-kicker', { defaultValue: 'Heat and water' })}
            heading={t('pow-s4-heading', { defaultValue: 'The heat has somewhere to go' })}
            lede={t('pow-s4-lede', {
              defaultValue:
                'A datacenter converts almost all of its electricity into low-grade heat. Rejecting that to the sky is the default; selling it into a district loop is better, and at Frankfurt it is what happens.',
            })}
          />
          <Ledger>
            <LedgerRow term={t('pow-heat-fra', { defaultValue: 'Frankfurt · 42 °C out' })}>
              {t('pow-heat-fra-desc', {
                defaultValue:
                  'Recovered water leaves FRA-03 into the municipal heating loop at 42 °C, roughly 14 GWh over the last twelve months — about 1,300 homes through a German winter.',
              })}
            </LedgerRow>
            <LedgerRow term={t('pow-heat-water', { defaultValue: 'Water, counted' })}>
              {t('pow-heat-water-desc', {
                defaultValue:
                  'Fleet WUE is 0.31 L/kWh and Hillsboro is 0.21. Evaporative cooling trades water for electricity, so publishing PUE without WUE tells only the flattering half of that trade.',
              })}
            </LedgerRow>
            <LedgerRow term={t('sus-gen-term', { defaultValue: 'Generators' })}>
              {t('sus-gen-desc', {
                defaultValue:
                  'Diesel plant is run monthly under load and twice a year at full output, which is real fuel burnt for a real reason. Those hours are in the carbon figure each customer receives, not left out of it.',
              })}
            </LedgerRow>
          </Ledger>
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap">
          <ClipReveal shape={LANCET} className="dc-lancet">
            <Frame className="dc-honest">
              <p className="dc-kicker">{t('sus-limits-kicker', { defaultValue: 'What we do not claim' })}</p>
              <h2 className="dc-h2">{t('sus-limits-heading', { defaultValue: 'The three numbers we would rather not print' })}</h2>
              <ul className="dc-points">
                <li>
                  {t('sus-limit-gru', {
                    defaultValue:
                      'São Paulo buys spot grid power. Brazil’s grid is mostly hydro, but we did not contract it, so it counts as 0% here.',
                  })}
                </li>
                <li>
                  {t('sus-limit-sin', {
                    defaultValue:
                      'Singapore is 70% renewable and carries the estate’s worst PUE, 1.28. There is not enough land on the island for more solar, and a tropical hall will not post a Dublin number.',
                  })}
                </li>
                <li>
                  {t('sus-limit-offsets', {
                    defaultValue:
                      'No offsets and no unbundled certificates are counted anywhere on this page. A figure that needs one to look good is printed without it.',
                  })}
                </li>
              </ul>
            </Frame>
          </ClipReveal>
        </div>
      </section>

      <ClosingBand
        kicker={t('pow-cta-kicker', { defaultValue: 'Reporting' })}
        heading={t('pow-cta-heading', { defaultValue: 'Your share of all of this, monthly' })}
        body={t('pow-cta-body', {
          defaultValue:
            'Customers get their own energy, water and carbon attribution against measured load rather than a floor-space ratio — the numbers a sustainability report can actually be built from.',
        })}
      >
        <Cta to="/rmh-datacenter/contact" intent="Sustainability reporting">
          {t('pow-cta-button', { defaultValue: 'Ask for a sample report' })}
        </Cta>
        <Cta to="/rmh-datacenter/cooling" variant="line">
          {t('sus-to-cooling', { defaultValue: 'How each hall is cooled' })}
        </Cta>
      </ClosingBand>
    </>
  );
}
