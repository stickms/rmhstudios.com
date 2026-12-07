/**
 * The chronograph: an analogue instrument that reads the report's four headline figures off real scales (site scheme:
 * "the KPI numerals become the chronograph"). The face is ink on vellum; the sweep hand is wax. Main dial: the production
 * build, 40 s on a 60 s dial. Sub-dials: the intent preload, 50 ms on 100; the active-language payload, 292 KB on 866 (the
 * old payload sits at the top of the dial); the deploy time saved, a band from 40 to 110 s on a 120 s dial. The figures are
 * also set as text beside it, so the drawing is decoration for assistive technology. The hands sweep once, and not at all
 * under reduced motion.
 */
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';

interface DialProps {
  cx: number;
  cy: number;
  r: number;
  max: number;
  /** One tick per `step` units; every `major`-th is long. */
  step: number;
  major: number;
  value: number;
  /** A band from `from` to `to`, drawn as an arc inside the ticks. */
  band?: [number, number];
  /** A fixed mark at this value. */
  mark?: number;
  labels: { v: number; text: string }[];
  big?: boolean;
}

const rad = (deg: number) => ((deg - 90) * Math.PI) / 180;
const pt = (cx: number, cy: number, r: number, deg: number) => ({ x: cx + r * Math.cos(rad(deg)), y: cy + r * Math.sin(rad(deg)) });

function Dial({ cx, cy, r, max, step, major, value, band, mark, labels, big }: DialProps) {
  const n = Math.round(max / step);
  const ticks = Array.from({ length: n }, (_, i) => {
    const deg = (i / n) * 360;
    const long = i % major === 0;
    const a = pt(cx, cy, r - 2, deg);
    const b = pt(cx, cy, r - (long ? (big ? 14 : 10) : big ? 7 : 5), deg);
    return <line key={i} x1={a.x.toFixed(1)} y1={a.y.toFixed(1)} x2={b.x.toFixed(1)} y2={b.y.toFixed(1)} className={long ? 'op-tick op-tick--major' : 'op-tick'} />;
  });
  const arc = (from: number, to: number, rr: number) => {
    const a = pt(cx, cy, rr, (from / max) * 360);
    const b = pt(cx, cy, rr, (to / max) * 360);
    const large = ((to - from) / max) * 360 > 180 ? 1 : 0;
    return `M${a.x.toFixed(1)} ${a.y.toFixed(1)} A${rr} ${rr} 0 ${large} 1 ${b.x.toFixed(1)} ${b.y.toFixed(1)}`;
  };
  const deg = (value / max) * 360;
  const hand = pt(cx, cy, r - (big ? 16 : 10), 0);
  const tail = pt(cx, cy, big ? 22 : 12, 180);
  return (
    <g>
      <circle cx={cx} cy={cy} r={r} className="op-dial-face" />
      <circle cx={cx} cy={cy} r={r - 4} className="op-dial-ring" />
      {band ? <path d={arc(band[0], band[1], r - (big ? 20 : 15))} className="op-band" /> : null}
      {ticks}
      {labels.map((l) => {
        const p = pt(cx, cy, r - (big ? 28 : 21), (l.v / max) * 360);
        return (
          <text key={l.v} x={p.x.toFixed(1)} y={(p.y + (big ? 5 : 3.5)).toFixed(1)} textAnchor="middle" className={big ? 'op-dial-num op-dial-num--big' : 'op-dial-num'}>
            {l.text}
          </text>
        );
      })}
      {mark !== undefined ? (
        (() => {
          const a = pt(cx, cy, r - 2, (mark / max) * 360);
          const b = pt(cx, cy, r - 17, (mark / max) * 360);
          return <line x1={a.x.toFixed(1)} y1={a.y.toFixed(1)} x2={b.x.toFixed(1)} y2={b.y.toFixed(1)} className="op-mark" />;
        })()
      ) : null}
      <g className="op-hand" style={{ ['--a' as string]: `${deg}deg`, transformOrigin: `${cx}px ${cy}px` } as CSSProperties}>
        <line x1={tail.x.toFixed(1)} y1={tail.y.toFixed(1)} x2={hand.x.toFixed(1)} y2={hand.y.toFixed(1)} className="op-hand-line" />
      </g>
      <circle cx={cx} cy={cy} r={big ? 6 : 4} className="op-hub" />
    </g>
  );
}

export function Chronograph() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <figure className="op-watch">
      <div
        role="img"
        className="op-face"
        aria-label={t('op-watch-aria', {
          defaultValue:
            'A chronograph. The main dial reads the build at 40 seconds of 60; the three sub-dials read the intent preload at 50 milliseconds, the language payload at 292 kilobytes against 866, and the deploy saving of 40 to 110 seconds.',
        })}
      >
        <div className="op-main">
          <svg viewBox="0 0 300 300" aria-hidden="true">
            <Dial cx={150} cy={150} r={140} max={60} step={1} major={5} value={40} big labels={[{ v: 0, text: '60' }, { v: 10, text: '10' }, { v: 20, text: '20' }, { v: 30, text: '30' }, { v: 40, text: '40' }, { v: 50, text: '50' }]} />
          </svg>
          <p className="op-dial-cap">{t('op-cap-build', { defaultValue: 'Build · s' })}</p>
        </div>
        <div className="op-subs">
          <div className="op-sub">
            <svg viewBox="0 0 140 140" aria-hidden="true">
              <Dial cx={70} cy={70} r={64} max={100} step={5} major={5} value={50} labels={[{ v: 0, text: '100' }, { v: 25, text: '25' }, { v: 50, text: '50' }, { v: 75, text: '75' }]} />
            </svg>
            <p className="op-dial-cap">{t('op-cap-preload', { defaultValue: 'Preload · ms' })}</p>
          </div>
          <div className="op-sub">
            <svg viewBox="0 0 140 140" aria-hidden="true">
              <Dial cx={70} cy={70} r={64} max={866} step={866 / 20} major={5} value={292} mark={866} labels={[{ v: 0, text: '866' }, { v: 216, text: '216' }, { v: 433, text: '433' }, { v: 650, text: '650' }]} />
            </svg>
            <p className="op-dial-cap">{t('op-cap-payload', { defaultValue: 'Payload · KB' })}</p>
          </div>
          <div className="op-sub">
            <svg viewBox="0 0 140 140" aria-hidden="true">
              <Dial cx={70} cy={70} r={64} max={120} step={6} major={5} value={110} band={[40, 110]} labels={[{ v: 0, text: '120' }, { v: 30, text: '30' }, { v: 60, text: '60' }, { v: 90, text: '90' }]} />
            </svg>
            <p className="op-dial-cap">{t('op-cap-saved', { defaultValue: 'Saved · s' })}</p>
          </div>
        </div>
      </div>
      <figcaption className="op-watch-cap">
        {t('op-watch-cap', { defaultValue: 'Fig. I. The four figures, read off their dials. The shaded band is the deploy time cut, 40 to 110 seconds.' })}
      </figcaption>
    </figure>
  );
}
