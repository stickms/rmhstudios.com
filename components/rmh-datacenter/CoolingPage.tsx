/**
 * /rmh-datacenter/cooling — the three loops, a stained-glass thermal window, and every campus's cooling and water.
 *
 * The window is the page's working part: one hall of 6 rows × 12 racks glazed by rack inlet temperature, with a
 * switch between the three designs. The temperatures come from the model in `lib/datacenter/thermal.ts` and every
 * pane prints its figure, so colour never carries the reading alone; the summary under it says how many racks sit in
 * the ASHRAE recommended envelope. It is an illustration and the caption says so.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CAMPUSES, FLEET_WUE } from '@/lib/datacenter/campuses';
import {
  ASHRAE_HIGH_C,
  ASHRAE_LOW_C,
  COOLING_MODES,
  hallInlets,
  hallSummary,
  rackKw,
  thermalBand,
  type CoolingMode,
} from '@/lib/datacenter/thermal';
import { ClosingBand, Cta, DcLink, Divider, Frame, PageHero, SectionHead } from './shared';
import { Rise } from './motion/Rise';
import { LiquidReveal } from '@/components/venture-fx';
import { useCampusNames } from './useCampusNames';
import { useCampusCopy, useCoolingLabels } from './campus-copy';

function useModeLabels(): Record<CoolingMode, { name: string; desc: string }> {
  const { t } = useTranslation('c-rmh-datacenter');
  return {
    'open-air': {
      name: t('cool-mode-open', { defaultValue: 'Open aisles, raised floor' }),
      desc: t('cool-mode-open-desc', {
        defaultValue:
          'Cold air up through the tiles at 18 °C and nothing to stop the exhaust wrapping round the row ends. The two 40 kW accelerator rows cook their own inlets.',
      }),
    },
    'contained-rdhx': {
      name: t('cool-mode-rdhx', { defaultValue: 'Contained, rear-door exchangers' }),
      desc: t('cool-mode-rdhx-desc', {
        defaultValue:
          'Hot aisle containment and a water coil on the back of every cabinet: 85% of the heat is caught where it is made, so supply can run at 22 °C.',
      }),
    },
    'direct-liquid': {
      name: t('cool-mode-dlc', { defaultValue: 'Direct-to-chip liquid' }),
      desc: t('cool-mode-dlc-desc', {
        defaultValue:
          'Cold plates take the die heat straight into water. The air only carries what is left — memory, drives, power supplies — so it can be supplied at 24 °C.',
      }),
    },
  };
}

function ThermalWindow() {
  const { t } = useTranslation('c-rmh-datacenter');
  const labels = useModeLabels();
  const [mode, setMode] = useState<CoolingMode>('open-air');
  const rows = hallInlets(mode);
  const summary = hallSummary(mode);
  return (
    <Frame className="dc-thermal">
      <div className="dc-thermal-modes" role="group" aria-label={t('cool-window-modes', { defaultValue: 'Cooling design' })}>
        {COOLING_MODES.map((m) => (
          <button
            key={m}
            type="button"
            className="dc-origin-btn"
            aria-pressed={mode === m}
            onClick={() => setMode(m)}
          >
            {labels[m].name}
          </button>
        ))}
      </div>
      <p className="dc-body dc-thermal-desc" aria-live="polite">
        {labels[mode].desc}
      </p>
      <div className="dc-glass" role="table" aria-label={t('cool-window-label', { defaultValue: 'Rack inlet temperature, °C, by row and rack' })}>
        {rows.map((row, r) => (
          <div key={r} role="row" className={`dc-glass-row${rackKw(r, 0) >= 40 ? ' is-dense' : ''}`}>
            <span role="rowheader" className="dc-glass-rowhead dc-mono">
              {t('cool-row', { defaultValue: 'Row {{n}}', n: r + 1 })}
            </span>
            {row.map((c, i) => (
              <span key={i} role="cell" className={`dc-pane is-${thermalBand(c)}`}>
                {c.toFixed(1)}
              </span>
            ))}
          </div>
        ))}
      </div>
      <dl className="dc-thermal-summary">
        <div>
          <dt className="dc-kicker">{t('cool-max', { defaultValue: 'Hottest inlet' })}</dt>
          <dd className="dc-mono">{summary.maxC.toFixed(1)} °C</dd>
        </div>
        <div>
          <dt className="dc-kicker">{t('cool-envelope', { defaultValue: 'Racks inside ASHRAE 18–27 °C' })}</dt>
          <dd className="dc-mono">{Math.round(summary.inEnvelope * 100)}%</dd>
        </div>
      </dl>
      <ul className="dc-thermal-legend" aria-label={t('cool-legend', { defaultValue: 'Key' })}>
        <li>
          <span className="dc-pane is-cool" aria-hidden="true" />
          {t('cool-band-cool', { defaultValue: 'Up to 22.5 °C' })}
        </li>
        <li>
          <span className="dc-pane is-warm" aria-hidden="true" />
          {t('cool-band-warm', { defaultValue: 'To {{high}} °C, inside the envelope', high: ASHRAE_HIGH_C })}
        </li>
        <li>
          <span className="dc-pane is-hot" aria-hidden="true" />
          {t('cool-band-hot', { defaultValue: 'To 32 °C' })}
        </li>
        <li>
          <span className="dc-pane is-over" aria-hidden="true" />
          {t('cool-band-over', { defaultValue: 'Above 32 °C' })}
        </li>
      </ul>
      <p className="dc-caption">
        {t('cool-window-caption', {
          defaultValue:
            'An illustrative first-order model, not telemetry: inlet = supply + 0.45 °C per uncaptured kW, 35% worse at row ends where exhaust wraps round. Rows 3 and 4 are 40 kW accelerator rows; the rest draw 8–14 kW. ASHRAE recommends {{low}}–{{high}} °C at the inlet.',
          low: ASHRAE_LOW_C,
          high: ASHRAE_HIGH_C,
        })}
      </p>
    </Frame>
  );
}

export default function CoolingPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const copy = useCampusCopy();
  const cooling = useCoolingLabels();

  return (
    <>
      <PageHero
        kicker={t('pow-s3-kicker', { defaultValue: 'Cooling' })}
        title={t('pow-s3-heading', { defaultValue: 'Three loops, chosen by climate' })}
        line={t('pow-s3-lede', {
          defaultValue:
            'There is no single right cooling design; there is a right one for the ambient outside the wall. Each campus was built for its own climate rather than to a group standard.',
        })}
        art={
          // The hall in stone; the pointer (or a finger) wipes it away to the same hall glazed by inlet temperature
          // under open air, the two hot accelerator rows in ruby. Without WebGL or motion the stone hall stands.
          <Frame className="dc-liquid-frame">
            <LiquidReveal
              base="/rmh-datacenter/nave-stone.svg"
              reveal="/rmh-datacenter/nave-glass.svg"
              alt={t('cool-liquid-alt', {
                defaultValue:
                  'A hall of six rows of racks drawn as organ pipes in stone; beneath it, the same hall glazed by inlet temperature.',
              })}
              tint="#d4af5a"
              tintStrength={0.5}
              className="dc-liquid"
            >
              <p className="dc-liquid-hint">
                {t('cool-liquid-hint', { defaultValue: 'Wipe the stone to see the heat beneath it' })}
              </p>
            </LiquidReveal>
          </Frame>
        }
      />

      <section className="dc-sec dc-sec-tight">
        <div className="dc-wrap">
          <Rise as="ul" stagger className="dc-tiers">
            {[
              {
                code: 'C-01',
                name: t('pow-cool-free', { defaultValue: 'Indirect free cooling' }),
                desc: t('pow-cool-free-desc', {
                  defaultValue:
                    'Dublin and Hillsboro. Outside air cools a sealed internal loop through a heat exchanger, so the hall never breathes what is outside it. 8,400 usable hours a year in Dublin.',
                }),
              },
              {
                code: 'C-02',
                name: t('pow-cool-rdhx', { defaultValue: 'Rear-door heat exchangers' }),
                desc: t('pow-cool-rdhx-desc', {
                  defaultValue:
                    'Ashburn and Frankfurt. Water at the back of the cabinet catches the heat where it is made, which keeps the hall itself at a working temperature for the people in it.',
                }),
              },
              {
                code: 'C-03',
                name: t('pow-cool-dlc', { defaultValue: 'Direct-to-chip liquid' }),
                desc: t('pow-cool-dlc-desc', {
                  defaultValue:
                    'Singapore throughout, and the accelerator halls everywhere else. Cold plates on the die, a CDU per row, and a dry-cooler loop that never touches the building chillers.',
                }),
              },
            ].map((it) => (
              <li key={it.code}>
                <span className="dc-mono dc-tier-code">{it.code}</span>
                <h2 className="dc-h3">{it.name}</h2>
                <p className="dc-body">{it.desc}</p>
              </li>
            ))}
          </Rise>
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('cool-window-kicker', { defaultValue: 'The thermal window' })}
            heading={t('cool-window-heading', { defaultValue: 'One hall, glazed by inlet temperature' })}
            lede={t('cool-window-lede', {
              defaultValue:
                'Switch the design and watch where the heat goes. The same 72 racks, the same two dense rows; only the way the heat is caught changes.',
            })}
          />
          <ThermalWindow />
        </div>
      </section>

      <Divider />

      <section className="dc-sec">
        <div className="dc-wrap">
          <SectionHead
            kicker={t('cool-campus-kicker', { defaultValue: 'By campus' })}
            heading={t('cool-campus-heading', { defaultValue: 'What each building was built around' })}
          />
          <Rise className="dc-table-wrap">
            <table className="dc-table">
              <caption>
                {t('cool-table-caption', { defaultValue: 'Cooling design, PUE and WUE per campus, trailing twelve months' })}
              </caption>
              <thead>
                <tr>
                  <th scope="col">{t('cool-th-campus', { defaultValue: 'Campus' })}</th>
                  <th scope="col">{t('spec-cooling', { defaultValue: 'Cooling' })}</th>
                  <th scope="col" className="is-num">
                    {t('cool-th-pue', { defaultValue: 'PUE' })}
                  </th>
                  <th scope="col" className="is-num">
                    {t('cool-th-wue', { defaultValue: 'WUE, L/kWh' })}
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
                    <td>
                      {cooling[c.cooling]}
                      <span className="dc-cell-note">{copy[c.id].cooling}</span>
                    </td>
                    <td className="is-num">{c.pue.toFixed(2)}</td>
                    <td className="is-num">{c.wue.toFixed(2)}</td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr>
                  <th scope="row">{t('cool-fleet', { defaultValue: 'Fleet, weighted by load' })}</th>
                  <td />
                  <td />
                  <td className="is-num">{FLEET_WUE.toFixed(2)}</td>
                </tr>
              </tfoot>
            </table>
          </Rise>
          <p className="dc-note">
            {t('pow-heat-water-desc', {
              defaultValue:
                'Fleet WUE is 0.31 L/kWh and Hillsboro is 0.21. Evaporative cooling trades water for electricity, so publishing PUE without WUE tells only the flattering half of that trade.',
            })}
          </p>
        </div>
      </section>

      <ClosingBand
        kicker={t('cool-cta-kicker', { defaultValue: 'Dense racks' })}
        heading={t('cool-cta-heading', { defaultValue: 'Bring the 40 kW cabinet; we have the manifold' })}
        body={t('con-a2', {
          defaultValue:
            'Standard density, two to three weeks from signature at any campus with committed capacity below 85%. Liquid-cooled rows are quoted individually because the manifold work is real.',
        })}
      >
        <Cta to="/rmh-datacenter/contact" intent="Accelerated compute">
          {t('cool-cta-button', { defaultValue: 'Quote a liquid-cooled row' })}
        </Cta>
        <Cta to="/rmh-datacenter/power" variant="line">
          {t('read-the-power-file', { defaultValue: 'How the power train is built' })}
        </Cta>
      </ClosingBand>
    </>
  );
}
