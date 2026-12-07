/**
 * /rmh-datacenter/cooling — a thermal camera pointed at one hall.
 *
 * The page's working part is the camera: 72 racks (6 rows x 12) painted in the iron palette by a WebGL shader
 * (`cooling/thermal-effect.ts`), with a 72-cell keyboard-reachable grid laid over it that prints every rack's inlet
 * temperature, so colour never carries a reading alone. The three buttons switch the cooling design and the field
 * cross-fades to it; the readout strip gives the hottest inlet, how many racks sit inside ASHRAE's 18-27 °C, and
 * the rack under the pointer or focus. The temperatures come from `lib/datacenter/thermal.ts` and the caption says
 * what they are: an illustration, not telemetry.
 *
 * Without WebGL (or on a device that asked for less) the same grid is painted by the same palette in plain CSS, so
 * nothing is missing but the shimmer. Under reduced motion the shader draws one still frame per change. The grid is
 * transposed below 700px (6 columns x 12 rows) so the hall fits a phone; the shader is told the same.
 *
 * Under the camera: the three loops, then a spec card per campus, then the fleet's water.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { CSSProperties, KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { CAMPUSES, FLEET_WUE } from '@/lib/datacenter/campuses';
import { ironCss, ironFraction, ironGradient } from '@/lib/datacenter/iron';
import {
  ASHRAE_HIGH_C,
  ASHRAE_LOW_C,
  COOLING_MODES,
  HALL_RACKS,
  HALL_ROWS,
  hallInlets,
  hallSummary,
  rackKw,
  thermalBand,
  type CoolingMode,
  type ThermalBand,
} from '@/lib/datacenter/thermal';
import { isLowEndCapability } from '@/lib/low-end';
import type { ThermalField } from './cooling/thermal-effect';
import { DcLink } from './chrome';
import { useCampusNames } from './useCampusNames';
import { useCampusCopy, useCoolingLabels } from './campus-copy';

const TALL = '(max-width: 700px)';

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

function useBandLabels(): Record<ThermalBand, string> {
  const { t } = useTranslation('c-rmh-datacenter');
  return {
    cool: t('cool-band-cool', { defaultValue: 'Up to 22.5 °C' }),
    warm: t('cool-band-warm', { defaultValue: 'To {{high}} °C, inside the envelope', high: ASHRAE_HIGH_C }),
    hot: t('cool-band-hot', { defaultValue: 'To 32 °C' }),
    over: t('cool-band-over', { defaultValue: 'Above 32 °C' }),
  };
}

/** The hottest rack of a hall, so the spot meter never opens empty. */
function hottest(rows: number[][]): { r: number; c: number } {
  let best = { r: 0, c: 0 };
  rows.forEach((row, r) =>
    row.forEach((v, c) => {
      if (v > rows[best.r]![best.c]!) best = { r, c };
    }),
  );
  return best;
}

type Gl = 'pending' | 'on' | 'off';

function Camera() {
  const { t } = useTranslation('c-rmh-datacenter');
  const labels = useModeLabels();
  const bands = useBandLabels();
  const [mode, setMode] = useState<CoolingMode>('open-air');
  const [spot, setSpot] = useState<{ r: number; c: number } | null>(null);
  const [focusCell, setFocusCell] = useState({ r: 2, c: 0 });
  const [gl, setGl] = useState<Gl>('pending');
  const [tall, setTall] = useState(false);
  const frameRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const gridRef = useRef<HTMLDivElement>(null);
  const fieldRef = useRef<ThermalField | null>(null);
  const modeRef = useRef(mode);
  modeRef.current = mode;

  const rows = useMemo(() => hallInlets(mode), [mode]);
  const summary = useMemo(() => hallSummary(mode), [mode]);
  const at = spot ?? hottest(rows);
  const spotC = rows[at.r]![at.c]!;
  const spotKw = rackKw(at.r, at.c);

  // The hall rectangle inside the frame, for the shader.
  const layout = useCallback(() => {
    const frame = frameRef.current;
    const grid = gridRef.current;
    const field = fieldRef.current;
    if (!frame || !grid || !field) return;
    const f = frame.getBoundingClientRect();
    const g = grid.getBoundingClientRect();
    field.setLayout(
      { x0: g.left - f.left, y0: g.top - f.top, x1: g.right - f.left, y1: g.bottom - f.top },
      window.matchMedia(TALL).matches,
    );
  }, []);

  useEffect(() => {
    const mq = window.matchMedia(TALL);
    const on = () => {
      setTall(mq.matches);
      layout();
    };
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, [layout]);

  useEffect(() => {
    const canvas = canvasRef.current;
    const frame = frameRef.current;
    if (!canvas || !frame) return;
    if (isLowEndCapability()) {
      setGl('off');
      return;
    }
    let cancelled = false;
    let ro: ResizeObserver | null = null;
    void import('./cooling/thermal-effect').then(({ createThermalField }) => {
      if (cancelled) return;
      const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      const field = createThermalField(canvas, { still, dprMax: 1.5 });
      if (!field) {
        setGl('off');
        return;
      }
      fieldRef.current = field;
      field.setTarget(hallInlets(modeRef.current).flat(), true);
      layout();
      ro = new ResizeObserver(layout);
      ro.observe(frame);
      setGl('on');
    });
    return () => {
      cancelled = true;
      ro?.disconnect();
      fieldRef.current?.destroy();
      fieldRef.current = null;
    };
  }, [layout]);

  useEffect(() => {
    fieldRef.current?.setTarget(rows.flat());
  }, [rows]);

  const move = (e: KeyboardEvent<HTMLDivElement>) => {
    // In the tall layout the hall is transposed: the screen's horizontal axis is the row index.
    const horiz = tall ? 'r' : 'c';
    const vert = tall ? 'c' : 'r';
    const max = { r: HALL_ROWS - 1, c: HALL_RACKS - 1 };
    const next = { ...focusCell };
    const bump = (axis: 'r' | 'c', d: number) => {
      next[axis] = Math.min(max[axis], Math.max(0, next[axis] + d));
    };
    switch (e.key) {
      case 'ArrowRight':
        bump(horiz, 1);
        break;
      case 'ArrowLeft':
        bump(horiz, -1);
        break;
      case 'ArrowDown':
        bump(vert, 1);
        break;
      case 'ArrowUp':
        bump(vert, -1);
        break;
      case 'Home':
        next[horiz] = 0;
        break;
      case 'End':
        next[horiz] = max[horiz];
        break;
      default:
        return;
    }
    e.preventDefault();
    setFocusCell(next);
    setSpot(next);
    gridRef.current?.querySelector<HTMLElement>(`[data-r="${next.r}"][data-c="${next.c}"]`)?.focus();
  };

  return (
    <div
      ref={frameRef}
      className={`co-cam${gl === 'on' ? ' is-gl' : ''}`}
      data-gl={gl}
      onPointerMove={() => fieldRef.current?.wake()}
    >
      <canvas ref={canvasRef} className="co-canvas" aria-hidden="true" />
      <div className="co-modes" role="group" aria-label={t('cool-window-modes', { defaultValue: 'Cooling design' })}>
        {COOLING_MODES.map((m, i) => (
          <button key={m} type="button" className="co-mode" aria-pressed={mode === m} onClick={() => setMode(m)}>
            <span className="co-mode-n">{i + 1}</span>
            {labels[m].name}
          </button>
        ))}
      </div>

      <div
        ref={gridRef}
        className="co-grid"
        role="grid"
        aria-label={t('cool-window-label', { defaultValue: 'Rack inlet temperature, °C, by row and rack' })}
        onKeyDown={move}
        onPointerLeave={() => setSpot(null)}
      >
        {rows.map((row, r) => (
          <div key={r} role="row" className="co-row">
            {row.map((c, i) => {
              const band = thermalBand(c);
              const kw = rackKw(r, i);
              const on = at.r === r && at.c === i;
              return (
                <div
                  key={i}
                  role="gridcell"
                  tabIndex={focusCell.r === r && focusCell.c === i ? 0 : -1}
                  className={`co-cell is-${band}${kw >= 40 ? ' is-dense' : ''}${on ? ' is-spot' : ''}`}
                  style={{ '--r': r, '--c': i, '--iron': ironCss(c) } as CSSProperties}
                  data-r={r}
                  data-c={i}
                  aria-label={t('co-cell', {
                    defaultValue: 'Row {{r}}, rack {{c}}: {{temp}} °C, {{kw}} kW',
                    r: r + 1,
                    c: i + 1,
                    temp: c.toFixed(1),
                    kw,
                  })}
                  onPointerEnter={() => setSpot({ r, c: i })}
                  onFocus={() => {
                    setFocusCell({ r, c: i });
                    setSpot({ r, c: i });
                  }}
                  onBlur={() => setSpot(null)}
                >
                  <span className="co-fig" aria-hidden="true">
                    {c.toFixed(1)}
                  </span>
                </div>
              );
            })}
          </div>
        ))}
      </div>

      <div className="co-osd">
        <dl className="co-read">
          <div>
            <dt>{t('cool-max', { defaultValue: 'Hottest inlet' })}</dt>
            <dd>{summary.maxC.toFixed(1)} °C</dd>
          </div>
          <div>
            <dt>{t('cool-envelope', { defaultValue: 'Racks inside ASHRAE 18–27 °C' })}</dt>
            <dd>{Math.round(summary.inEnvelope * 100)}%</dd>
          </div>
        </dl>
        <div
          className="co-scale"
          role="img"
          aria-label={t('co-scale-alt', {
            defaultValue: 'Colour scale, 16 to 44 °C, with the 18 to 27 °C envelope marked',
          })}
        >
          <span className="co-bar" style={{ background: ironGradient('to right') }} />
          <span
            className="co-env"
            style={{
              insetInlineStart: `${ironFraction(ASHRAE_LOW_C) * 100}%`,
              inlineSize: `${(ironFraction(ASHRAE_HIGH_C) - ironFraction(ASHRAE_LOW_C)) * 100}%`,
            }}
          />
          <span className="co-tick" style={{ insetInlineStart: `${ironFraction(spotC) * 100}%` }} />
          <span className="co-sc co-sc-b" style={{ insetInlineStart: `${ironFraction(ASHRAE_LOW_C) * 100}%` }}>
            {ASHRAE_LOW_C}
          </span>
          <span className="co-sc co-sc-c" style={{ insetInlineStart: `${ironFraction(ASHRAE_HIGH_C) * 100}%` }}>
            {ASHRAE_HIGH_C}
          </span>
          <span className="co-sc co-sc-d">44 °C</span>
        </div>
        <p className="co-spot" aria-live="polite">
          <span className="co-spot-id">
            {t('co-spot-id', { defaultValue: 'Row {{r}} · rack {{c}}', r: at.r + 1, c: at.c + 1 })}
          </span>
          <span className="co-spot-t">{spotC.toFixed(1)} °C</span>
          <span className="co-spot-kw">{t('co-spot-kw', { defaultValue: '{{kw}} kW', kw: spotKw })}</span>
          <span className="co-spot-band">{bands[thermalBand(spotC)]}</span>
        </p>
      </div>

      <p className="co-desc" aria-live="polite">
        {labels[mode].desc}
      </p>
    </div>
  );
}

export default function CoolingPage() {
  const { t } = useTranslation('c-rmh-datacenter');
  const names = useCampusNames();
  const copy = useCampusCopy();
  const cooling = useCoolingLabels();

  const loops = [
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
  ];

  return (
    <div className="co-page">
      <header className="co-head">
        <p className="co-kicker">{t('pow-s3-kicker', { defaultValue: 'Cooling' })}</p>
        <h1 className="co-h1">{t('pow-s3-heading', { defaultValue: 'Three loops, chosen by climate' })}</h1>
        <p className="co-lede">
          {t('pow-s3-lede', {
            defaultValue:
              'There is no single right cooling design; there is a right one for the ambient outside the wall. Each campus was built for its own climate rather than to a group standard.',
          })}
        </p>
      </header>

      <section className="co-stage" aria-labelledby="co-cam-h">
        <h2 id="co-cam-h" className="co-sr">
          {t('cool-window-heading', { defaultValue: 'One hall, glazed by inlet temperature' })}
        </h2>
        <Camera />
        <p className="co-caption">
          {t('cool-window-caption', {
            defaultValue:
              'An illustrative first-order model, not telemetry: inlet = supply + 0.45 °C per uncaptured kW, 35% worse at row ends where exhaust wraps round. Rows 3 and 4 are 40 kW accelerator rows; the rest draw 8–14 kW. ASHRAE recommends {{low}}–{{high}} °C at the inlet.',
            low: ASHRAE_LOW_C,
            high: ASHRAE_HIGH_C,
          })}
        </p>
      </section>

      <section className="co-loops">
        <ol className="co-loop-list">
          {loops.map((it) => (
            <li key={it.code}>
              <span className="co-code">{it.code}</span>
              <h2 className="co-h3">{it.name}</h2>
              <p>{it.desc}</p>
            </li>
          ))}
        </ol>
      </section>

      <section className="co-campuses">
        <p className="co-kicker">{t('cool-campus-kicker', { defaultValue: 'By campus' })}</p>
        <h2 className="co-h2">{t('cool-campus-heading', { defaultValue: 'What each building was built around' })}</h2>
        <ul className="co-cards">
          {CAMPUSES.map((c) => (
            <li key={c.id} className="co-card">
              <DcLink to={`/rmh-datacenter/facilities/${c.id}`} className="co-card-link">
                <span className="co-card-code">{c.code}</span>
                <span className="co-card-name">{names[c.id]}</span>
              </DcLink>
              <p className="co-card-cool">{cooling[c.cooling]}</p>
              <p className="co-card-note">{copy[c.id].cooling}</p>
              <dl className="co-card-fig">
                <div>
                  <dt>{t('cool-th-pue', { defaultValue: 'PUE' })}</dt>
                  <dd>{c.pue.toFixed(2)}</dd>
                </div>
                <div>
                  <dt>{t('cool-th-wue', { defaultValue: 'WUE, L/kWh' })}</dt>
                  <dd>{c.wue.toFixed(2)}</dd>
                </div>
              </dl>
            </li>
          ))}
        </ul>
        <p className="co-fleet">
          <span className="co-fleet-fig">{FLEET_WUE.toFixed(2)}</span>
          <span>
            <strong>{t('cool-fleet', { defaultValue: 'Fleet, weighted by load' })}</strong> ·{' '}
            {t('cool-th-wue', { defaultValue: 'WUE, L/kWh' })}
          </span>
        </p>
        <p className="co-note">
          {t('pow-heat-water-desc', {
            defaultValue:
              'Fleet WUE is 0.31 L/kWh and Hillsboro is 0.21. Evaporative cooling trades water for electricity, so publishing PUE without WUE tells only the flattering half of that trade.',
          })}
        </p>
      </section>

      <footer className="co-cta">
        <p className="co-kicker">{t('cool-cta-kicker', { defaultValue: 'Dense racks' })}</p>
        <h2 className="co-cta-h">
          {t('cool-cta-heading', { defaultValue: 'Bring the 40 kW cabinet; we have the manifold' })}
        </h2>
        <p className="co-lede">
          {t('con-a2', {
            defaultValue:
              'Standard density, two to three weeks from signature at any campus with committed capacity below 85%. Liquid-cooled rows are quoted individually because the manifold work is real.',
          })}
        </p>
        <div className="co-cta-row">
          <DcLink to="/rmh-datacenter/contact" intent="Accelerated compute" className="co-btn">
            {t('cool-cta-button', { defaultValue: 'Quote a liquid-cooled row' })}
          </DcLink>
          <DcLink to="/rmh-datacenter/power" className="co-link-u">
            {t('read-the-power-file', { defaultValue: 'How the power train is built' })}
          </DcLink>
        </div>
      </footer>
    </div>
  );
}
