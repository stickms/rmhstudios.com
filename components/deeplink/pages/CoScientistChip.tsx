/**
 * The co-scientist as a product: the DL-CS1 cyberdeck chip, drawn in inline SVG as a top view with three numbered parts,
 * then its name, what it is and a short spec sheet. It sits above the page's own title band and changes nothing below it.
 * The drawing is a drawing, so it does not mirror in right-to-left languages; the numbers key to the list under it.
 * Colours are the clinic tokens (`--dlc-*`); the gold of the contacts is the one decorative non-text colour.
 */
import { useTranslation } from 'react-i18next';

const CONTACTS = Array.from({ length: 18 }, (_, i) => 80 + i * 25);

/** Fine traces from the die out to bond pads: one horizontal run, a 45 degree bend, and a pad. */
function Traces() {
  const lines: string[] = [];
  const pads: [number, number][] = [];
  // Die spans x 213..309, y 105..185 inside the window (x 96..426, y 78..212).
  for (let k = 0; k < 6; k++) {
    const y = 113 + k * 12;
    const dx = 16 + (k % 3) * 8;
    lines.push(`M213 ${y}H${190 - dx}l-${8 + k * 2} ${k < 3 ? -8 - k * 2 : 8 + (k - 3) * 2}h-${20 - k * 2}`);
    lines.push(`M309 ${y}H${332 + dx}l${8 + k * 2} ${k < 3 ? -8 - k * 2 : 8 + (k - 3) * 2}h${20 - k * 2}`);
  }
  for (let k = 0; k < 5; k++) {
    const x = 229 + k * 16;
    lines.push(`M${x} 105V${94 - (k % 2) * 6}`);
    lines.push(`M${x} 185V${196 + (k % 2) * 6}`);
    pads.push([x, 94 - (k % 2) * 6], [x, 196 + (k % 2) * 6]);
  }
  return (
    <g className="cs-chip-traces">
      {lines.map((d) => (
        <path key={d} d={d} />
      ))}
      {pads.map(([x, y]) => (
        <rect key={`${x}-${y}`} x={x - 2.5} y={y - 2.5} width="5" height="5" rx="1" />
      ))}
    </g>
  );
}

function Marker({ n, x, y }: { n: number; x: number; y: number }) {
  return (
    <g className="cs-chip-mk">
      <circle cx={x} cy={y} r="15" />
      <text x={x} y={y + 6} textAnchor="middle">
        {n}
      </text>
    </g>
  );
}

export function CoScientistChip() {
  const { t } = useTranslation('c-deeplink');
  const specs: [string, string][] = [
    [t('cc.spec.form', { defaultValue: 'Form factor' }), t('cc.spec.form-v', { defaultValue: 'Slim module in a machined metal frame, gold edge contacts' })],
    [t('cc.spec.port', { defaultValue: 'Interface' }), t('cc.spec.port-v', { defaultValue: 'Neural port. One cut corner, so it seats only one way' })],
    [t('cc.spec.runs', { defaultValue: 'Runs' }), t('cc.spec.runs-v', { defaultValue: 'The five-step loop, from hypothesis to report' })],
    [t('cc.spec.data', { defaultValue: 'Works on' }), t('cc.spec.data-v', { defaultValue: 'Simulated data, and the recordings a lab chooses to release' })],
    [t('cc.spec.limits', { defaultValue: 'Will not' }), t('cc.spec.limits-v', { defaultValue: 'Give medical advice, claim to read thoughts or sign a paper' })],
    [t('cc.spec.update', { defaultValue: 'Updates' }), t('cc.spec.update-v', { defaultValue: 'Loaded at your thirty-day calibration visit' })],
  ];
  const parts = [
    t('cc.part.window', { defaultValue: 'Glass window over the die' }),
    t('cc.part.contacts', { defaultValue: 'Gold edge contacts' }),
    t('cc.part.key', { defaultValue: 'Key corner' }),
  ];
  return (
    <section className="cs-chip" aria-labelledby="cs-chip-h">
      <div className="cs-chip-card">
        <div className="cs-chip-words">
          <p className="cs-chip-eyebrow">{t('cc.eyebrow', { defaultValue: 'The co-scientist / cyberdeck chip' })}</p>
          <h2 id="cs-chip-h" className="cs-chip-title">
            {t('cc.title', { defaultValue: 'The DL-CS1 chip' })}
          </h2>
          <p className="cs-chip-lede">
            {t('cc.lede', {
              defaultValue:
                'A cyberdeck co-processor on a chip. It slots into a neural port and runs the co-scientist, which takes a question through hypothesis, protocol, simulation, analysis and report. A person chooses the question, approves the protocol and signs the report.',
            })}
          </p>
          <dl className="cs-chip-specs">
            {specs.map(([k, v]) => (
              <div key={k}>
                <dt>{k}</dt>
                <dd>{v}</dd>
              </div>
            ))}
          </dl>
        </div>
        <figure className="cs-chip-fig">
          <svg
            className="cs-chip-svg"
            viewBox="0 0 600 340"
            role="img"
            aria-label={t('cc.alt', {
              defaultValue:
                'Drawing of the DL-CS1 chip from above, with a dark metal frame, a glass window over the die, a row of gold contacts along one edge and a cut corner.',
            })}
          >
            <defs>
              <linearGradient id="cs-chip-sheen" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0" stopColor="#fff" stopOpacity="0.24" />
                <stop offset="0.5" stopColor="#fff" stopOpacity="0.04" />
                <stop offset="1" stopColor="#fff" stopOpacity="0.1" />
              </linearGradient>
              <linearGradient id="cs-chip-gold" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0" stopColor="#e7c872" />
                <stop offset="1" stopColor="#b58a2f" />
              </linearGradient>
              <linearGradient id="cs-chip-glass" x1="0" y1="0" x2="1" y2="1">
                <stop offset="0" stopColor="#fff" stopOpacity="0.22" />
                <stop offset="0.38" stopColor="#fff" stopOpacity="0" />
                <stop offset="0.5" stopColor="#fff" stopOpacity="0.1" />
                <stop offset="0.62" stopColor="#fff" stopOpacity="0" />
              </linearGradient>
            </defs>
            <ellipse className="cs-chip-shadow" cx="300" cy="292" rx="236" ry="12" />
            {/* the frame, with its cut corner at the top end */}
            <path
              className="cs-chip-frame"
              d="M78 50H506L540 84V252a18 18 0 0 1-18 18H78a18 18 0 0 1-18-18V68a18 18 0 0 1 18-18Z"
            />
            <path
              className="cs-chip-sheen"
              d="M78 50H506L540 84V252a18 18 0 0 1-18 18H78a18 18 0 0 1-18-18V68a18 18 0 0 1 18-18Z"
            />
            <path
              className="cs-chip-bevel"
              d="M80 56H503L534 87V250a12 12 0 0 1-12 12H80a12 12 0 0 1-12-12V68a12 12 0 0 1 12-12Z"
            />
            <circle className="cs-chip-screw" cx="78" cy="68" r="4" />
            <circle className="cs-chip-screw" cx="78" cy="250" r="4" />
            {/* glass window over the die */}
            <rect className="cs-chip-win" x="96" y="78" width="330" height="134" rx="10" />
            <Traces />
            <rect className="cs-chip-die" x="213" y="105" width="96" height="80" rx="4" />
            <rect className="cs-chip-die-in" x="227" y="119" width="68" height="52" rx="2" />
            <path className="cs-chip-die-x" d="M227 119 295 171M295 119 227 171" />
            <rect className="cs-chip-glass" x="96" y="78" width="330" height="134" rx="10" />
            {/* the etched code and the status line */}
            <text className="cs-chip-etch" x="452" y="124">
              DL-CS1
            </text>
            <rect className="cs-chip-led-glow" x="452" y="141" width="66" height="9" rx="4.5" />
            <rect className="cs-chip-led" x="452" y="144" width="66" height="3" rx="1.5" />
            {/* edge contacts */}
            <rect className="cs-chip-bed" x="68" y="226" width="464" height="36" rx="5" />
            {CONTACTS.map((x) => (
              <rect key={x} className="cs-chip-pad" x={x} y="232" width="16" height="24" rx="2" />
            ))}
            {/* leader lines, then numbers */}
            <g className="cs-chip-lead">
              <path d="M170 90V37" />
              <circle cx="170" cy="90" r="3" />
              <path d="M300 258V301" />
              <circle cx="300" cy="258" r="3" />
              <path d="M523 67V37" />
              <circle cx="523" cy="67" r="3" />
            </g>
            <Marker n={1} x={170} y={22} />
            <Marker n={2} x={300} y={316} />
            <Marker n={3} x={523} y={22} />
          </svg>
          <figcaption>
            <ol className="cs-chip-parts">
              {parts.map((p) => (
                <li key={p}>{p}</li>
              ))}
            </ol>
          </figcaption>
        </figure>
      </div>
    </section>
  );
}
