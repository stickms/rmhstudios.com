/**
 * The eight things on the table at /services: one small object a service would put in your hand, drawn in that service's
 * own ground, ink and accent (app/styles/hub-chips.css), each with a trick it does under the pointer (services.css).
 *
 * A part that moves is an element of its own with its own small drawing, so moving it is a composited transform and
 * never a repaint. Every number drawn is a fact of the service (seven pipeline steps, nine courses' spheres to scale,
 * twelve months, a twelve-candle session). All of it is decoration, `aria-hidden`: the entry's text carries the meaning.
 */
import { blobPath, starburstPath } from '@/lib/rebar-rutabaga/organic';
import type { ServiceId } from './identities';
import { SERVICES } from './identities';
import { Wordmark } from './Wordmark';

/** One decimal: the trigonometry's last digits differ between the server's engine and Firefox's. */
const r1 = (n: number) => Math.round(n * 10) / 10;
const vars = (v: Record<string, string | number>) => v as React.CSSProperties;

function Name({ id }: { id: ServiceId }) {
  const s = SERVICES.find((x) => x.id === id)!;
  return <Wordmark chip={s.chip} name={s.name} />;
}

// ── Homes: a street map whose houses stand up like a pop-up book ─────────────────────────────────────────────────────

/** x, y, width, depth on the map, wall height, roof height, from the back of the street to the front. */
const HOUSES: readonly (readonly [number, number, number, number, number, number])[] = [
  [16, 14, 34, 26, 20, 13],
  [62, 14, 28, 26, 30, 13],
  [142, 14, 34, 26, 18, 13],
  [16, 104, 30, 30, 26, 14],
  [60, 98, 36, 34, 30, 17],
  [142, 104, 34, 30, 22, 14],
];
/** The one that is found. */
const FOUND = 4;

function House({ h, i }: { h: (typeof HOUSES)[number]; i: number }) {
  const [x, y, w, d, wall, roof] = h;
  const slope = r1(Math.hypot(d / 2, roof));
  const tilt = r1((Math.atan2(roof, d / 2) * 180) / Math.PI);
  return (
    <div
      className="th-house"
      data-found={i === FOUND ? '' : undefined}
      style={vars({
        '--x': `${x}px`,
        '--y': `${y}px`,
        '--w': `${w}px`,
        '--d': `${d}px`,
        '--wall': `${wall}px`,
        '--gable': `${wall + roof}px`,
        '--slope': `${slope}px`,
        '--tilt': `${tilt}deg`,
        '--n': i,
      })}
    >
      <i className="th-roof th-roof--far" />
      <i className="th-side" />
      <i className="th-wall" />
      <i className="th-roof th-roof--near" />
    </div>
  );
}

function Homes() {
  return (
    <div className="th th-homes">
      <div className="th-map">
        <svg viewBox="0 0 192 150" focusable="false">
          <rect width="192" height="150" rx="3" className="th-map__land" />
          <path d="M112 54h80v34h-80z" className="th-map__park" />
          <path d="M0 71H192M119 0V150M54 71V150" className="th-map__road" />
          <path d="M0 71H192M119 0V150" className="th-map__line" />
          <path d="M64 0V150M128 0V150" className="th-map__fold" />
        </svg>
      </div>
      {HOUSES.map((h, i) => (
        <House key={i} h={h} i={i} />
      ))}
      <p className="th-name">
        <Name id="homes" />
      </p>
    </div>
  );
}

// ── RMHLadder: a time card in its rack; it lifts out and the rest of the seven steps are stamped ─────────────────────

const STEPS = 7;

function Ladder() {
  return (
    <div className="th th-ladder">
      <div className="th-card">
        <svg viewBox="0 0 136 170" focusable="false">
          <path d="M4 .5h117l14.5 14V166a3.5 3.5 0 0 1-3.5 3.5H4A3.5 3.5 0 0 1 .5 166V4A3.5 3.5 0 0 1 4 .5z" className="th-card__face" />
          <circle cx="68" cy="14" r="5" className="th-card__hole" />
          <path d="M12 28H124" className="th-card__rule th-card__rule--head" />
          <path d={Array.from({ length: STEPS }, (_, i) => `M12 ${45 + i * 17}H124`).join('')} className="th-card__rule" />
          <path d="M34 28V147" className="th-card__rule" />
          {Array.from({ length: STEPS }, (_, i) => (
            <text key={i} x="23" y={40.5 + i * 17} textAnchor="middle" className="th-card__no">
              {i + 1}
            </text>
          ))}
        </svg>
        {Array.from({ length: STEPS }, (_, i) => (
          <i key={i} className="th-stamp" data-done={i < 3 ? '' : undefined} style={vars({ '--n': i })} />
        ))}
      </div>
      <div className="th-rack">
        <Name id="rmhladder" />
      </div>
    </div>
  );
}

// ── Rideshare: a street map in lacquer and gilt; the car takes the corner to its door ────────────────────────────────

/** The blocks between the streets, as x0, y0, x1, y1. The car's three legs run down the streets between them. */
const BLOCKS: readonly (readonly [number, number, number, number])[] = [
  [-6, -6, 127, 53],
  [145, -6, 190, 20],
  [198, -6, 270, 20],
  [145, 28, 211, 53],
  [229, 28, 270, 53],
  [-6, 71, 58, 98],
  [66, 71, 127, 98],
  [-6, 106, 84, 135],
  [92, 106, 127, 135],
  [145, 71, 178, 135],
  [186, 71, 270, 100],
  [186, 108, 270, 135],
  [-6, 153, 46, 190],
  [54, 153, 127, 190],
  [145, 153, 214, 190],
  [222, 153, 270, 190],
];

function Rideshare() {
  return (
    <div className="th th-ride">
      <div className="th-town">
        <svg viewBox="0 0 264 184" focusable="false" className="th-town__plan">
          {BLOCKS.map(([x0, y0, x1, y1], i) => (
            <rect key={i} x={x0} y={y0} width={x1 - x0} height={y1 - y0} rx="2" className="th-town__block" />
          ))}
          <circle cx="28" cy="144" r="5" className="th-town__from" />
          <path d="M236 62m-7 -7h14v14h-14z" className="th-town__to" />
        </svg>
        <i className="th-trail th-trail--a" />
        <i className="th-trail th-trail--b" />
        <i className="th-trail th-trail--c" />
        <div className="th-go-a">
          <div className="th-go-b">
            <div className="th-go-c">
              <div className="th-turn th-turn--a">
                <div className="th-turn th-turn--b">
                  <svg viewBox="0 0 34 18" className="th-cab" focusable="false">
                    <rect x=".75" y=".75" width="32.5" height="16.5" rx="6" className="th-cab__body" />
                    <path d="M21 3.5c2.6 1.2 2.6 9.8 0 11l-3.5-1.3V4.8zM8 4l3 1v8l-3 1z" className="th-cab__glass" />
                  </svg>
                </div>
              </div>
            </div>
          </div>
        </div>
        <p className="th-town__name">
          <Name id="rideshare" />
        </p>
      </div>
    </div>
  );
}

// ── Rebar & Rutabaga: a matchbook of nine matches, one a course, and one of them lights ──────────────────────────────

/** The nine courses' sphere diameters in millimetres, in running order (lib/rebar-rutabaga/menu.ts; a test compares). */
export const REBAR_DIAMETERS_MM = [2, 26, 22, 38, 30, 6, 34, 28, 8] as const;

/** The nine heads at true relative size, 0.62px to the millimetre, shoulder to shoulder across the comb. */
const MATCHES = (() => {
  let x = 3;
  return REBAR_DIAMETERS_MM.map((mm, i) => {
    const r = (mm * 0.62) / 2;
    const cx = r1(x + r);
    x += r * 2 + 2.6;
    return { mm, cx, y: 24 + ((i * 7) % 5) * 2, head: blobPath({ seed: 900 + i, cx, cy: 24 + ((i * 7) % 5) * 2, r: Math.max(r, 0.9), points: 28, roughness: 0.1, spikes: 0.02 }) };
  });
})();
const LIT = MATCHES.find((m) => m.mm === 38)!;
const BURST = starburstPath({ seed: 12, cx: 50, cy: 50, r: 48, rays: 13, inner: 0.56, jitter: 0.28 });

function Rebar() {
  return (
    <div className="th th-rebar">
      <div className="th-book">
        <div className="th-book__back" />
        <svg viewBox="0 0 148 128" className="th-comb" focusable="false">
          <path d={MATCHES.map((m) => `M${m.cx} ${m.y}V128`).join('')} className="th-comb__sticks" />
          {MATCHES.map((m) => (
            <path key={m.mm} d={m.head} className={m === LIT ? 'th-comb__head th-comb__head--lit' : 'th-comb__head'} />
          ))}
        </svg>
        <div className="th-book__foot" />
        <div className="th-cover">
          <div className="th-cover__out">
            <svg viewBox="0 0 100 100" className="th-cover__burst" focusable="false">
              <path d={BURST} />
            </svg>
            <img
              src="/rebar-rutabaga/collage/index/navet-jaune.webp"
              alt=""
              width={260}
              height={456}
              loading="lazy"
              decoding="async"
              className="th-cover__navet"
              suppressHydrationWarning
            />
            <p className="th-cover__name">
              <Name id="restaurant" />
            </p>
          </div>
          <div className="th-cover__in" />
        </div>
        <svg viewBox="0 0 40 60" className="th-flame" focusable="false" style={vars({ '--at': `${LIT.cx}px` })}>
          <path d="M21 1C24 14 37 22 37 40A17 18 0 0 1 3 40C3 29 11 27 13 17c4 3 5 6 5 9 3-6 4-15 3-25z" className="th-flame__out" />
          <path d="M21 25c2 8 8 11 8 19a9 10 0 0 1-18 0c0-7 6-8 10-19z" className="th-flame__in" />
        </svg>
      </div>
    </div>
  );
}

// ── Med Schools: a visitor's badge on its strap; it swings round, and its back is the cycle's twelve months ──────────

const MONTHS = Array.from({ length: 12 }, (_, i) => {
  const a = (i / 12) * Math.PI * 2 - Math.PI / 2;
  const far = i === 0 ? 46 : 39;
  return `M${r1(60 + 28 * Math.cos(a))} ${r1(60 + 28 * Math.sin(a))}L${r1(60 + far * Math.cos(a))} ${r1(60 + far * Math.sin(a))}`;
});

function Med() {
  return (
    <div className="th th-med">
      <div className="th-hang">
        <i className="th-strap" />
        <div className="th-badge">
          <div className="th-badge__side">
            <i className="th-badge__slot" />
            <svg viewBox="0 0 120 92" className="th-badge__art" focusable="false">
              <circle cx="60" cy="34" r="17" className="th-badge__who" />
              <path d="M24 92c2-24 16-34 36-34s34 10 36 34z" className="th-badge__who" />
              {/* A stethoscope: the one line that says which school. */}
              <path d="M44 60v11c0 9 14 9 14 0V60M51 78v5c0 9 22 9 22-3v-5" className="th-badge__scope" />
              <circle cx="73" cy="72" r="4" className="th-badge__scope" />
            </svg>
            <p className="th-badge__name">
              <Name id="medschools" />
            </p>
          </div>
          <div className="th-badge__side th-badge__side--back">
            <i className="th-badge__slot" />
            <svg viewBox="0 0 120 120" className="th-badge__year" focusable="false">
              <path d={MONTHS.slice(1).join('')} className="th-badge__tick" />
              <path d={MONTHS[0]} className="th-badge__tick th-badge__tick--now" />
              <text x="60" y="67" textAnchor="middle" className="th-badge__no">
                12
              </text>
            </svg>
          </div>
        </div>
      </div>
      <i className="th-nail" />
    </div>
  );
}

// ── Cars: a 35mm slide, held up to the light ─────────────────────────────────────────────────────────────────────────

function Cars() {
  return (
    <div className="th th-cars">
      <i className="th-lamp" />
      <div className="th-slide">
        <div className="th-slide__film">
          <img
            src="/hubs/bentley-480.webp"
            srcSet="/hubs/bentley-480.webp 480w, /hubs/bentley-720.webp 720w"
            sizes="180px"
            alt=""
            width={480}
            height={340}
            loading="lazy"
            decoding="async"
            suppressHydrationWarning
          />
          <i className="th-slide__dark" />
        </div>
        <p className="th-slide__name">
          <Name id="cars" />
        </p>
        <i className="th-slide__dot" />
      </div>
    </div>
  );
}

// ── Fashion: a paper dress, cut from a velvet, that goes onto its form ───────────────────────────────────────────────

const DRESS =
  'M31 4C33 14 42 21 52 21S71 14 73 4L86 8C84 24 82 34 78 44C76 52 76 58 78 66C88 96 100 126 104 164C72 174 32 174 0 164C4 126 16 96 26 66C28 58 28 52 26 44C22 34 20 24 18 8Z';

function Fashion() {
  return (
    <div className="th th-fashion">
      <svg viewBox="0 0 104 232" className="th-form" focusable="false">
        <path d="M52 150V222M26 226C30 216 74 216 78 226" className="th-form__stand" />
        <path
          d="M44 2h16v14c4 5 16 6 24 10c2 16-3 28-7 38c-2 8-2 14 1 22c6 16 9 30 8 46c0 14-10 22-34 22s-34-8-34-22c-1-16 2-30 8-46c3-8 3-14 1-22c-4-10-9-22-7-38c8-4 20-5 24-10z"
          className="th-form__body"
        />
        <path d="M52 16V152M27 66H77M18 116H86" className="th-form__seam" />
      </svg>
      <div className="th-dress">
        {/* The paper it was cut from shows as a white edge and the four tabs that hold it on. */}
        <svg viewBox="0 0 104 174" className="th-dress__paper" focusable="false">
          <path d="M20 8l1-13h9l1 13zM73 8l1-13h9l1 13zM27 56l-15-3v11l15 2zM77 56l15-3v11l-15 2z" />
          <path d={DRESS} className="th-dress__edge" />
        </svg>
        <img
          src="/hubs/velvet-480.webp"
          alt=""
          width={480}
          height={340}
          loading="lazy"
          decoding="async"
          className="th-dress__cloth"
          style={{ clipPath: `path('${DRESS}')` }}
          suppressHydrationWarning
        />
      </div>
      <p className="th-label">
        <Name id="fashion" />
      </p>
    </div>
  );
}

// ── RMexcHange: play money, engraved; its two rosettes turn against each other ───────────────────────────────────────

/** A guilloche: one closed line, 18 loops of a circle rolling on a circle, the way a banknote's rosette is engraved. */
const ROSETTE = (() => {
  const n = 324;
  let d = '';
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2 * 5;
    const r = 34 + 11 * Math.cos((18 / 5) * a) + 3 * Math.cos((36 / 5) * a);
    d += `${i ? 'L' : 'M'}${r1(50 + r * Math.cos(a))} ${r1(50 + r * Math.sin(a))}`;
  }
  return `${d}Z`;
})();

/** A session's twelve candles as open, close, high and low (0 to 100), rising to the last. Drawn, not market data. */
const CANDLES: readonly (readonly [number, number, number, number])[] = [
  [30, 38, 41, 27],
  [38, 34, 40, 31],
  [34, 44, 47, 33],
  [44, 41, 49, 39],
  [41, 52, 54, 40],
  [52, 48, 55, 45],
  [48, 47, 51, 42],
  [47, 58, 60, 46],
  [58, 63, 67, 56],
  [63, 57, 65, 55],
  [57, 68, 70, 56],
  [68, 78, 82, 66],
];

function Note({ n }: { n: number }) {
  const y = (p: number) => r1(74 - (p - 25) * 0.95);
  return (
    <div className="th-note" style={vars({ '--n': n })}>
      <svg viewBox="0 0 256 122" className="th-note__print" focusable="false">
        <rect x="5.5" y="5.5" width="245" height="111" className="th-note__frame" />
        {CANDLES.map(([o, c, h, l], i) => {
          const x = 122 + i * 9.6;
          return (
            <g key={i} className={c >= o ? 'th-note__up' : 'th-note__down'}>
              <path d={`M${r1(x + 3)} ${y(h)}V${y(Math.max(o, c))}M${r1(x + 3)} ${y(Math.min(o, c))}V${y(l)}`} />
              <rect x={r1(x)} y={y(Math.max(o, c))} width="6" height={r1(Math.abs(o - c) * 0.95)} />
            </g>
          );
        })}
      </svg>
      <svg viewBox="0 0 100 100" className="th-rosette" focusable="false">
        <path d={ROSETTE} />
      </svg>
      <svg viewBox="0 0 100 100" className="th-rosette th-rosette--under" focusable="false">
        <path d={ROSETTE} />
      </svg>
      <p className="th-note__name">
        <Name id="rmexchange" />
      </p>
    </div>
  );
}

function Exchange() {
  return (
    <div className="th th-money">
      <div className="th-note th-note--blank" style={vars({ '--n': 2 })} />
      <div className="th-note th-note--blank" style={vars({ '--n': 1 })} />
      <Note n={0} />
    </div>
  );
}

const THINGS: Record<ServiceId, () => React.JSX.Element> = {
  homes: Homes,
  rmhladder: Ladder,
  rideshare: Rideshare,
  restaurant: Rebar,
  medschools: Med,
  cars: Cars,
  fashion: Fashion,
  rmexchange: Exchange,
};

export function Thing({ id }: { id: ServiceId }) {
  const Drawing = THINGS[id];
  return <Drawing />;
}
