/**
 * The campus dossier's drawings: the readouts and the cooling motifs, in the dossier's own language of ruled scales,
 * dimension ticks and labelled parts. Nothing here is a progress bar.
 *
 * Stroke weights are two: 1.5 for structure and 1 for detail, in `currentColor` (the instance accent) with the return
 * side in the muted ink and dashed, so supply and return differ by line style and by label, never by colour alone.
 */
import { useTranslation } from 'react-i18next';
import type { CoolingDesign } from '@/lib/datacenter/campuses';
import { PUE_BEST, PUE_WORST, TARGET_FRACTION, pueFraction } from '@/lib/datacenter/campus-model';

/** Cabinets drawn as small rack glyphs, ten cabinets to a glyph; a glyph fills from the bottom to its lit share. */
export function RackCount({ lit, total, label }: { lit: number; total: number; label: string }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const glyphs = Math.ceil(total / 10);
  const perRow = 34;
  const rows = Math.ceil(glyphs / perRow);
  const gw = 9;
  const gap = 3;
  const gh = 22;
  const width = perRow * (gw + gap) - gap;
  return (
    <figure className="cm-rc">
      <svg
        viewBox={`0 0 ${width} ${rows * (gh + gap) - gap}`}
        role="img"
        aria-label={`${label}: ${lit} / ${total}`}
        className="cm-rc-svg"
      >
        {Array.from({ length: glyphs }, (_, g) => {
          const here = Math.max(0, Math.min(10, lit - g * 10));
          const inGlyph = Math.min(10, total - g * 10);
          const x = (g % perRow) * (gw + gap);
          const y = Math.floor(g / perRow) * (gh + gap);
          const fill = (here / 10) * (gh - 4);
          return (
            <g key={g}>
              <rect x={x + 0.5} y={y + 0.5} width={gw - 1} height={gh - 1} className="cm-rc-box" />
              {inGlyph < 10 && <rect x={x + 0.5} y={y + 0.5} width={gw - 1} height={gh - 1} className="cm-rc-short" />}
              <rect x={x + 2} y={y + gh - 2 - fill} width={gw - 4} height={fill} className="cm-rc-fill" />
            </g>
          );
        })}
      </svg>
      <figcaption>
        <span className="cm-mono cm-rc-n">
          {lit} / {total}
        </span>{' '}
        {label} · {t('campus-rc-key', { defaultValue: 'one glyph is ten cabinets' })}
      </figcaption>
    </figure>
  );
}

interface ScaleProps {
  /** 0..1 along the scale. */
  at: number;
  /** Tick labels at the two ends. */
  from: string;
  to: string;
  /** Optional second tick, 0..1, with its label. */
  mark?: { at: number; label: string };
  /** The pointer's reading, printed above it. */
  reading: string;
  /** Hatch the whole run: this campus has none of what the scale measures. */
  hatched?: boolean;
  label: string;
}

/** A surveyor's scale: a ruled bar with ticks every tenth and a pointer standing on the reading. */
export function RuleScale({ at, from, to, mark, reading, hatched, label }: ScaleProps) {
  const W = 360;
  const x = (f: number) => 4 + f * (W - 8);
  const px = x(Math.max(0, Math.min(1, at)));
  return (
    <figure className="cm-rs">
      <svg viewBox={`0 0 ${W} 62`} role="img" aria-label={`${label}: ${reading}`} className="cm-rs-svg">
        <defs>
          <pattern id="cm-hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
            <path d="M0 0V6" className="cm-rs-hatch" />
          </pattern>
        </defs>
        <rect x={x(0)} y="30" width={x(1) - x(0)} height="12" className="cm-rs-bar" />
        {hatched ? (
          <rect x={x(0)} y="30" width={x(1) - x(0)} height="12" fill="url(#cm-hatch)" />
        ) : (
          <rect x={x(0)} y="30" width={Math.max(0, px - x(0))} height="12" className="cm-rs-fill" />
        )}
        {Array.from({ length: 21 }, (_, i) => (
          <path key={i} d={`M${x(i / 20)} 42v${i % 2 === 0 ? 8 : 4}`} className="cm-rs-tick" />
        ))}
        {mark && (
          <g>
            <path d={`M${x(mark.at)} 24V54`} className="cm-rs-mark" />
            <text x={x(mark.at)} y="62" textAnchor="middle" className="cm-rs-n">
              {mark.label}
            </text>
          </g>
        )}
        <path d={`M${px} 29l-6-9h12z`} className="cm-rs-ptr" />
        <text x={px} y="14" textAnchor={at > 0.8 ? 'end' : at < 0.2 ? 'start' : 'middle'} className="cm-rs-v">
          {reading}
        </text>
        <text x={x(0)} y="62" textAnchor="start" className="cm-rs-n">
          {from}
        </text>
        <text x={x(1)} y="62" textAnchor="end" className="cm-rs-n">
          {to}
        </text>
      </svg>
      <figcaption>{label}</figcaption>
    </figure>
  );
}

/** The efficiency scale: 1.00 on the left, the 1.40 floor on the right, the 1.20 target ticked. */
export function PueScale({ pue, label, target }: { pue: number; label: string; target: string }) {
  return (
    <RuleScale
      at={pueFraction(pue)}
      from={PUE_BEST.toFixed(2)}
      to={PUE_WORST.toFixed(2)}
      mark={{ at: TARGET_FRACTION, label: target }}
      reading={pue.toFixed(2)}
      label={label}
    />
  );
}

/** The renewable share on a 0 to 100 scale, with a leaf at the reading; a campus on spot grid power is hatched and badged. */
export function RenewableScale({ share, label, gridLabel }: { share: number; label: string; gridLabel: string }) {
  const pct = Math.round(share * 100);
  return (
    <div className="cm-ren" data-grid={share === 0 ? 'true' : undefined}>
      <RuleScale
        at={share}
        from="0"
        to="100%"
        reading={share === 0 ? gridLabel : `${pct}%`}
        hatched={share === 0}
        label={label}
      />
      <svg viewBox="0 0 32 32" className="cm-leaf" aria-hidden="true">
        {share === 0 ? (
          <g>
            <path d="M4 26h24M8 26V14l8-8 8 8v12M12 26v-8h8v8" />
            <path d="M3 30L29 4" />
          </g>
        ) : (
          <g>
            <path d="M6 26C6 14 14 6 27 5c0 13-8 21-19 21z" />
            <path d="M6 26C12 18 17 14 22 11" />
          </g>
        )}
      </svg>
    </div>
  );
}

/** A 200 x 160 drawing of how this campus is cooled, with its parts named and one dimension. */
export function CoolingMotif({ kind }: { kind: CoolingDesign }) {
  const { t } = useTranslation('c-rmh-datacenter');
  const supply = t('cm-m-supply', { defaultValue: 'SUPPLY' });
  const ret = t('cm-m-return', { defaultValue: 'RETURN' });
  const alt: Record<CoolingDesign, string> = {
    rdhx: t('cm-m-alt-rdhx', { defaultValue: 'Drawing of a rack with a rear-door heat exchanger' }),
    free: t('cm-m-alt-free', { defaultValue: 'Drawing of a hall cooled by outside air' }),
    dlc: t('cm-m-alt-dlc', { defaultValue: 'Drawing of cold plates on a supply and return manifold' }),
    adiabatic: t('cm-m-alt-adiabatic', { defaultValue: 'Drawing of a spray and wetted pad cooling the air stream' }),
    evaporative: t('cm-m-alt-evaporative', { defaultValue: 'Drawing of an evaporative cooling tower' }),
    chilled: t('cm-m-alt-chilled', { defaultValue: 'Drawing of a chiller loop to an air handler' }),
  };
  const dim = (x1: number, x2: number, y: number, text: string) => (
    <g className="cm-m-dim">
      <path d={`M${x1} ${y}H${x2}M${x1} ${y - 4}v8M${x2} ${y - 4}v8`} />
      <text x={(x1 + x2) / 2} y={y - 5} textAnchor="middle">
        {text}
      </text>
    </g>
  );
  const arrow = (x: number, y: number, dx: number, dy: number, cls = '') => {
    const a = Math.atan2(dy, dx);
    const hx = (r: number) => x + dx + Math.cos(a + r) * -7;
    const hy = (r: number) => y + dy + Math.sin(a + r) * -7;
    return (
      <path
        className={cls}
        d={`M${x} ${y}l${dx} ${dy}M${hx(0.45)} ${hy(0.45)}L${x + dx} ${y + dy}L${hx(-0.45)} ${hy(-0.45)}`}
      />
    );
  };
  return (
    <svg className="cm-motif" viewBox="0 0 200 160" role="img" aria-label={alt[kind]}>
      {kind === 'rdhx' && (
        <g>
          <rect x="52" y="22" width="60" height="112" className="m-s" />
          {Array.from({ length: 14 }, (_, i) => (
            <path key={i} d={`M58 ${30 + i * 7.6}H106`} className="m-f" />
          ))}
          <path d="M116 22L150 34V122L116 134Z" className="m-s" />
          {Array.from({ length: 11 }, (_, i) => (
            <path key={i} d={`M118 ${30 + i * 8.4}L148 ${40 + i * 7.6}`} className="m-f" />
          ))}
          <path d="M154 36H176" className="m-s" />
          <path d="M154 120H176" className="m-s m-r" />
          {arrow(24, 60, 24, 0, 'm-f')}
          {arrow(24, 96, 24, 0, 'm-f')}
          <text x="178" y="32" className="m-t m-t-s">
            {supply}
          </text>
          <text x="178" y="126" className="m-t">
            {ret}
          </text>
          <text x="116" y="150" className="m-t">
            {t('cm-m-rdhx', { defaultValue: 'DOOR COIL' })}
          </text>
          {dim(52, 112, 150, '42U')}
        </g>
      )}
      {kind === 'free' && (
        <g>
          <path d="M40 130V48L100 22L160 48V130Z" className="m-s" />
          {Array.from({ length: 7 }, (_, i) => (
            <path key={i} d={`M40 ${56 + i * 10}l14 -6`} className="m-f" />
          ))}
          <rect x="74" y="78" width="52" height="38" className="m-s" />
          {Array.from({ length: 4 }, (_, i) => (
            <path key={i} d={`M80 ${86 + i * 8}H120`} className="m-f" />
          ))}
          <path d="M92 22V8h16V22" className="m-s" />
          {arrow(2, 70, 32, 0, 'm-f')}
          {arrow(2, 104, 32, 0, 'm-f')}
          {arrow(100, 6, 0, -2, 'm-f')}
          <text x="2" y="62" className="m-t">
            {t('cm-m-air-in-v2', { defaultValue: 'AIR IN' })}
          </text>
          <text x="114" y="12" className="m-t">
            {t('cm-m-exhaust', { defaultValue: 'EXHAUST' })}
          </text>
          {dim(40, 160, 148, t('cm-m-free-dim', { defaultValue: 'NO COMPRESSOR' }))}
        </g>
      )}
      {kind === 'dlc' && (
        <g>
          <path d="M16 30H184" className="m-s" />
          <path d="M16 130H184" className="m-s m-r" />
          {[44, 100, 156].map((x) => (
            <g key={x}>
              <path d={`M${x} 30V64M${x + 8} 130V96`} className="m-f" />
              <rect x={x - 22} y="64" width="44" height="32" className="m-s" />
              <rect x={x - 10} y="72" width="20" height="16" className="m-f" />
              <path d={`M${x - 22} 80h-5M${x + 22} 80h5`} className="m-f" />
            </g>
          ))}
          {arrow(30, 22, 20, 0, 'm-f')}
          {arrow(170, 138, -20, 0, 'm-f')}
          <text x="16" y="20" className="m-t m-t-s">
            {supply}
          </text>
          <text x="16" y="148" className="m-t">
            {ret}
          </text>
          <text x="100" y="116" textAnchor="middle" className="m-t">
            {t('cm-m-coldplate', { defaultValue: 'COLD PLATE' })}
          </text>
        </g>
      )}
      {kind === 'adiabatic' && (
        <g>
          <path d="M16 44H184M16 116H184" className="m-s" />
          <path d="M70 44V116" className="m-s" />
          <path d="M70 52l14 8-14 8 14 8-14 8 14 8-14 8" className="m-f" />
          {[56, 72, 88, 104].map((y) => (
            <g key={y}>
              <circle cx="46" cy={y} r="2" className="m-s" />
              <path d={`M46 ${y}l16 -5M46 ${y}l17 0M46 ${y}l16 5`} className="m-f" />
            </g>
          ))}
          {arrow(8, 80, 28, 0, 'm-f')}
          {arrow(140, 80, 34, 0, 'm-f')}
          <path d="M96 52V108" className="m-f m-r" />
          <text x="46" y="36" textAnchor="middle" className="m-t">
            {t('cm-m-spray', { defaultValue: 'SPRAY' })}
          </text>
          <text x="84" y="130" className="m-t">
            {t('cm-m-pad', { defaultValue: 'WETTED PAD' })}
          </text>
          {dim(70, 184, 154, t('cm-m-adiabatic-dim', { defaultValue: 'AIR DROPS 8 K' }))}
        </g>
      )}
      {kind === 'evaporative' && (
        <g>
          <path d="M52 40H148L158 118H42Z" className="m-s" />
          {Array.from({ length: 7 }, (_, i) => {
            const y = 52 + i * 10;
            const d = ((y - 40) * 10) / 78;
            return <path key={i} d={`M${52 - d} ${y}H${148 + d}`} className="m-f" />;
          })}
          <circle cx="100" cy="22" r="14" className="m-s" />
          <path d="M100 22l10-7M100 22l-10-7M100 22v12" className="m-f" />
          <path d="M42 122q10-8 20 0t20 0t20 0t20 0t20 0t16 0" className="m-s" />
          <path d="M60 46v8M90 46v8M120 46v8" className="m-f" />
          {arrow(170, 90, -12, -50, 'm-f')}
          <text x="162" y="40" className="m-t">
            {t('cm-m-fan', { defaultValue: 'FAN' })}
          </text>
          <text x="2" y="86" className="m-t">
            {t('cm-m-fill', { defaultValue: 'FILL' })}
          </text>
          <text x="2" y="138" className="m-t">
            {t('cm-m-basin', { defaultValue: 'BASIN' })}
          </text>
        </g>
      )}
      {kind === 'chilled' && (
        <g>
          <rect x="16" y="52" width="56" height="56" className="m-s" />
          <rect x="128" y="52" width="56" height="56" className="m-s" />
          <circle cx="44" cy="80" r="14" className="m-f" />
          <path d="M122 60H190M122 100H190" className="m-f" />
          <path d="M72 62H92M108 62H128" className="m-s" />
          <path d="M72 98H128" className="m-s m-r" />
          <circle cx="100" cy="62" r="8" className="m-s" />
          <path d="M96 57L106 62L96 67Z" className="m-f" />
          {arrow(80, 98, -4, 0, 'm-f')}
          <text x="100" y="46" textAnchor="middle" className="m-t m-t-s">
            {supply}
          </text>
          <text x="100" y="118" textAnchor="middle" className="m-t">
            {ret}
          </text>
          <text x="16" y="128" className="m-t">
            {t('cm-m-chiller', { defaultValue: 'CHILLER' })}
          </text>
          <text x="128" y="128" className="m-t">
            {t('cm-m-crah', { defaultValue: 'CRAH' })}
          </text>
        </g>
      )}
    </svg>
  );
}
