/**
 * A fashion plate: a look drawn flat, front on, in the manner of an eighteenth-century plate — from the same rows
 * the 3D studio dresses. Nothing here is a picture of a garment. The figure is built from the look's height,
 * build and taper, and each garment is drawn over the body part it covers, in the order the wardrobe layers it
 * (`layered()`: by thickness, innermost first), in its dye (`--rmhfash-swatch-*`). Change a look's row in
 * `lib/fashion/collections.ts` and the plate, the lookbook and the studio all change with it.
 */
import { layered, type Outfit } from '@/lib/fashion/wardrobe';
import { swatchVar, type SwatchId } from '@/lib/fashion/palette';

type Pt = readonly [number, number];

const paint = (s: SwatchId) => `var(${swatchVar(s)})`;
const INK = 'var(--f-plate-ink)';

interface Body {
  sw: number;
  ww: number;
  hw: number;
  shoulder: (side: 1 | -1) => Pt;
  elbow: (side: 1 | -1) => Pt;
  wrist: (side: 1 | -1) => Pt;
  hip: (side: 1 | -1) => Pt;
  knee: (side: 1 | -1) => Pt;
  ankle: (side: 1 | -1) => Pt;
}

function bodyFor(o: Outfit): Body {
  const { build, taper } = o.figure;
  const sw = 28 + taper * 12 + build * 6;
  const ww = 17 + build * 10 - taper * 4;
  const hw = 24 + build * 10;
  return {
    sw,
    ww,
    hw,
    shoulder: (s) => [100 + s * sw, 90],
    elbow: (s) => [100 + s * (sw + 7), 158],
    wrist: (s) => [100 + s * (sw + 10), 224],
    hip: (s) => [100 + s * hw * 0.48, 204],
    knee: (s) => [100 + s * hw * 0.42, 302],
    ankle: (s) => [100 + s * hw * 0.36, 392],
  };
}

const pts = (...p: Pt[]) => p.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(' ');
const lerpPt = (a: Pt, b: Pt, t: number): Pt => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];

/** A torso-shaped panel from the shoulders down to `hem`, `out` wider than the body, flaring `flare` at the hem. */
function torso(b: Body, top: number, hem: number, out: number, flare = 0): string {
  const waistY = 176;
  const hipW = hem > 196 ? b.hw + out + flare : b.ww + out + flare;
  const pathPts: Pt[] = [
    [100 - b.sw - out * 0.6, top + 6],
    [100 - b.sw * 0.45, top],
    [100 + b.sw * 0.45, top],
    [100 + b.sw + out * 0.6, top + 6],
    [100 + b.ww + out, Math.min(waistY, hem)],
    [100 + hipW, hem],
    [100 - hipW, hem],
    [100 - b.ww - out, Math.min(waistY, hem)],
  ];
  return pts(...pathPts);
}

function Sleeve({ b, to, width, fill }: { b: Body; to: number; width: number; fill: string }) {
  return (
    <>
      {([-1, 1] as const).map((s) => {
        const sh = b.shoulder(s);
        const el = b.elbow(s);
        const wr = b.wrist(s);
        const line: Pt[] = to <= 0.5 ? [sh, lerpPt(sh, el, to * 2)] : [sh, el, lerpPt(el, wr, (to - 0.5) * 2)];
        return (
          <g key={s}>
            <polyline points={pts(...line)} fill="none" stroke={INK} strokeWidth={width + 2} strokeLinecap="round" strokeLinejoin="round" />
            <polyline points={pts(...line)} fill="none" stroke={fill} strokeWidth={width} strokeLinecap="round" strokeLinejoin="round" />
          </g>
        );
      })}
    </>
  );
}

function Legs({ b, to, width, fill }: { b: Body; to: number; width: number; fill: string }) {
  return (
    <>
      <polygon points={pts([100 - b.hw - 2, 192], [100 + b.hw + 2, 192], [100 + b.hw * 0.7, 232], [100 - b.hw * 0.7, 232])} fill={fill} stroke={INK} strokeWidth="1" />
      {([-1, 1] as const).map((s) => {
        const h = b.hip(s);
        const k = b.knee(s);
        const a = b.ankle(s);
        const line: Pt[] = to <= 0.5 ? [h, lerpPt(h, k, to * 2)] : [h, k, lerpPt(k, a, (to - 0.5) * 2)];
        return (
          <g key={s}>
            <polyline points={pts(...line)} fill="none" stroke={INK} strokeWidth={width + 2} strokeLinecap="butt" strokeLinejoin="round" />
            <polyline points={pts(...line)} fill="none" stroke={fill} strokeWidth={width} strokeLinecap="butt" strokeLinejoin="round" />
          </g>
        );
      })}
    </>
  );
}

function Skirt({ b, hem, flare, fill }: { b: Body; hem: number; flare: number; fill: string }) {
  const top = 186;
  const w = b.hw + 2;
  return (
    <path
      d={`M${100 - b.ww - 2} ${top} L${100 + b.ww + 2} ${top} Q${100 + w + flare * 0.4} ${(top + hem) / 2} ${100 + w + flare} ${hem} Q100 ${hem + 8} ${100 - w - flare} ${hem} Q${100 - w - flare * 0.4} ${(top + hem) / 2} ${100 - b.ww - 2} ${top} Z`}
      fill={fill}
      stroke={INK}
      strokeWidth="1"
    />
  );
}

function Shoes({ b, kind, fill }: { b: Body; kind: string; fill: string }) {
  return (
    <>
      {([-1, 1] as const).map((s) => {
        const [x] = b.ankle(s);
        const toe = x + s * 9;
        if (kind === 'boots')
          return <path key={s} d={`M${x - 8} 350 L${x + 8} 350 L${x + 8} 402 Q${toe + s * 4} 404 ${toe + s * 6} 410 L${x - 8 * s} 410 Z`} fill={fill} stroke={INK} strokeWidth="1" />;
        if (kind === 'sandals')
          return (
            <g key={s} stroke={fill} strokeWidth="2.4" fill="none">
              <path d={`M${x - 7} 404 L${toe + s * 3} 404`} />
              <path d={`M${x - 5} 398 L${x + 6} 404 M${x + 5} 398 L${x - 6} 404`} />
            </g>
          );
        const h = kind === 'trainers' ? 12 : 9;
        return (
          <g key={s}>
            <path d={`M${x - 8} ${410 - h} Q${x} ${404 - h} ${toe + s * 2} ${408 - h * 0.4} Q${toe + s * 8} 408 ${toe + s * 6} 410 L${x - 8 * s} 410 Z`} fill={fill} stroke={INK} strokeWidth="1" />
            {kind === 'trainers' ? <rect x={Math.min(x - 8 * s, toe + s * 6)} y="407" width={Math.abs(toe + s * 6 - (x - 8 * s))} height="3" fill="var(--f-ivory)" /> : null}
          </g>
        );
      })}
    </>
  );
}

function Garment({ id, fill, b }: { id: string; fill: string; b: Body }) {
  switch (id) {
    // ── base layer ──
    case 'tank-top':
      return (
        <g>
          <polygon points={torso(b, 96, 194, 1)} fill={fill} stroke={INK} strokeWidth="1" />
          <path d={`M${100 - b.sw * 0.5} 96 L${100 - b.sw * 0.42} 84 M${100 + b.sw * 0.5} 96 L${100 + b.sw * 0.42} 84`} stroke={fill} strokeWidth="4" />
        </g>
      );
    case 't-shirt':
    case 'polo-shirt':
      return (
        <g>
          <Sleeve b={b} to={0.3} width={14} fill={fill} />
          <polygon points={torso(b, 84, 196, 2)} fill={fill} stroke={INK} strokeWidth="1" />
          {id === 'polo-shirt' ? <path d="M92 84 L100 96 L108 84" fill="none" stroke={INK} strokeWidth="1.2" /> : null}
        </g>
      );
    case 'long-sleeve-tee':
    case 'shirt':
    case 'blouse':
      return (
        <g>
          <Sleeve b={b} to={0.97} width={13} fill={fill} />
          <polygon points={torso(b, 84, 196, 2)} fill={fill} stroke={INK} strokeWidth="1" />
          {id === 'shirt' ? <path d="M90 84 L100 98 L110 84 M100 98 L100 192" fill="none" stroke={INK} strokeWidth="1" /> : null}
          {id === 'blouse' ? <path d="M86 86 q4 8 8 0 q4 8 6 0 q2 8 6 0 q4 8 8 0" fill="none" stroke={INK} strokeWidth="1" /> : null}
        </g>
      );
    // ── mid layer ──
    case 'jumper':
    case 'sweatshirt':
    case 'hoodie':
    case 'cardigan':
      return (
        <g>
          <Sleeve b={b} to={0.98} width={16} fill={fill} />
          <polygon points={torso(b, 82, 206, 5, 1)} fill={fill} stroke={INK} strokeWidth="1" />
          <path d={`M${100 - b.ww - 6} 200 L${100 + b.ww + 6} 200`} stroke={INK} strokeWidth="0.8" />
          {id === 'cardigan' ? <path d="M100 86 L100 206" stroke={INK} strokeWidth="1" /> : null}
          {id === 'hoodie' ? <path d="M84 84 Q100 100 116 84" fill="none" stroke={INK} strokeWidth="1.2" /> : null}
        </g>
      );
    // ── outer layer ──
    case 'jacket':
    case 'blazer':
    case 'coat':
    case 'parka':
    case 'raincoat':
    case 'gilet': {
      const hem = { jacket: 216, blazer: 220, gilet: 210, parka: 258, coat: 304, raincoat: 308 }[id];
      const flare = id === 'coat' || id === 'raincoat' ? 14 : id === 'parka' ? 6 : 2;
      return (
        <g>
          {id === 'gilet' ? null : <Sleeve b={b} to={0.99} width={19} fill={fill} />}
          <polygon points={torso(b, 80, hem, 8, flare)} fill={fill} stroke={INK} strokeWidth="1" />
          <path d={`M100 98 L100 ${hem}`} stroke={INK} strokeWidth="1" />
          {id === 'blazer' || id === 'coat' ? <path d="M88 82 L100 122 L112 82 M92 82 L84 104 L96 112 M108 82 L116 104 L104 112" fill="none" stroke={INK} strokeWidth="1" /> : null}
          {id === 'parka' ? <path d={`M80 80 Q100 70 120 80`} fill="none" stroke={INK} strokeWidth="3" strokeLinecap="round" /> : null}
        </g>
      );
    }
    // ── legs ──
    case 'trousers':
    case 'jeans':
      return <Legs b={b} to={0.98} width={21} fill={fill} />;
    case 'joggers':
      return <Legs b={b} to={0.96} width={22} fill={fill} />;
    case 'leggings':
      return <Legs b={b} to={0.97} width={15} fill={fill} />;
    case 'shorts':
      return <Legs b={b} to={0.24} width={24} fill={fill} />;
    case 'skirt':
      return <Skirt b={b} hem={292} flare={20} fill={fill} />;
    case 'dress':
      return (
        <g>
          <polygon points={torso(b, 94, 190, 1)} fill={fill} stroke={INK} strokeWidth="1" />
          <path d={`M${100 - b.sw * 0.5} 96 L${100 - b.sw * 0.4} 84 M${100 + b.sw * 0.5} 96 L${100 + b.sw * 0.4} 84`} stroke={fill} strokeWidth="4" />
          <Skirt b={b} hem={312} flare={30} fill={fill} />
        </g>
      );
    case 'jumpsuit':
      return (
        <g>
          <Legs b={b} to={0.97} width={21} fill={fill} />
          <Sleeve b={b} to={0.3} width={14} fill={fill} />
          <polygon points={torso(b, 84, 210, 2)} fill={fill} stroke={INK} strokeWidth="1" />
        </g>
      );
    // ── feet ──
    case 'socks':
      return (
        <>
          {([-1, 1] as const).map((s) => (
            <rect key={s} x={b.ankle(s)[0] - 7} y="378" width="14" height="24" fill={fill} stroke={INK} strokeWidth="0.8" />
          ))}
        </>
      );
    case 'trainers':
    case 'boots':
    case 'dress-shoes':
    case 'sandals':
      return <Shoes b={b} kind={id} fill={fill} />;
    // ── head and face ──
    case 'cap':
      return <path d="M80 40 Q100 14 120 40 Z M80 40 L132 42 L120 36" fill={fill} stroke={INK} strokeWidth="1" />;
    case 'beanie':
      return <path d="M80 44 Q80 18 100 18 Q120 18 120 44 Z" fill={fill} stroke={INK} strokeWidth="1" />;
    case 'bucket-hat':
      return <path d="M84 38 Q86 20 100 20 Q114 20 116 38 L126 46 L74 46 Z" fill={fill} stroke={INK} strokeWidth="1" />;
    case 'headband':
      return <path d="M81 38 Q100 26 119 38" fill="none" stroke={fill} strokeWidth="5" />;
    case 'hood':
      return <path d="M76 70 Q72 18 100 16 Q128 18 124 70 Q118 50 100 48 Q82 50 76 70 Z" fill={fill} stroke={INK} strokeWidth="1" />;
    case 'glasses':
    case 'sunglasses':
      return (
        <g stroke={INK} strokeWidth="1.2" fill={id === 'sunglasses' ? 'var(--rmhfash-swatch-ink)' : 'none'}>
          <circle cx="93" cy="50" r="5" />
          <circle cx="107" cy="50" r="5" />
          <path d="M98 50 L102 50" />
        </g>
      );
    case 'face-mask':
      return <path d="M84 50 Q100 44 116 50 L114 58 Q100 66 86 58 Z" fill={fill} stroke={INK} strokeWidth="1" />;
    case 'scarf':
      return (
        <g fill={fill} stroke={INK} strokeWidth="1">
          <path d="M84 76 Q100 88 116 76 L118 86 Q100 98 82 86 Z" />
          <path d="M106 88 L112 140 L102 142 L98 92 Z" />
        </g>
      );
    case 'necklace':
    case 'chain':
      return <path d="M88 84 Q100 104 112 84" fill="none" stroke={fill} strokeWidth={id === 'chain' ? 2.4 : 1.6} strokeDasharray={id === 'necklace' ? '2 2.5' : undefined} />;
    case 'earrings':
      return (
        <g fill={fill}>
          <circle cx="81" cy="58" r="2.6" />
          <circle cx="119" cy="58" r="2.6" />
        </g>
      );
    // ── hands, wrists, waist, bags ──
    case 'gloves':
      return (
        <>
          {([-1, 1] as const).map((s) => (
            <circle key={s} cx={b.wrist(s)[0]} cy={b.wrist(s)[1] + 8} r="8" fill={fill} stroke={INK} strokeWidth="1" />
          ))}
        </>
      );
    case 'watch':
    case 'bracelet':
      return <rect x={b.wrist(-1)[0] - 6} y={b.wrist(-1)[1] - 6} width="12" height="4" fill={fill} stroke={INK} strokeWidth="0.6" />;
    case 'ring':
      return <circle cx={b.wrist(1)[0]} cy={b.wrist(1)[1] + 12} r="2" fill={fill} />;
    case 'belt':
      return (
        <g>
          <rect x={100 - b.ww - 5} y="182" width={(b.ww + 5) * 2} height="7" fill={fill} stroke={INK} strokeWidth="0.8" />
          <rect x="96" y="181" width="8" height="9" fill="none" stroke="var(--rmhfash-swatch-ochre)" strokeWidth="1.6" />
        </g>
      );
    case 'tote-bag':
      return (
        <g>
          <path d={`M${b.wrist(1)[0] - 6} 232 Q${b.wrist(1)[0]} 210 ${b.wrist(1)[0] + 6} 232`} fill="none" stroke={fill} strokeWidth="2" />
          <rect x={b.wrist(1)[0] - 14} y="232" width="28" height="34" fill={fill} stroke={INK} strokeWidth="1" />
        </g>
      );
    case 'crossbody-bag':
      return (
        <g>
          <path d={`M${100 - b.sw * 0.6} 86 L${100 + b.hw} 200`} stroke={fill} strokeWidth="2.4" />
          <rect x={100 + b.hw - 12} y="196" width="22" height="18" fill={fill} stroke={INK} strokeWidth="1" />
        </g>
      );
    case 'backpack':
      return <path d={`M${100 - b.sw * 0.6} 86 L${100 - b.sw * 0.7} 170 M${100 + b.sw * 0.6} 86 L${100 + b.sw * 0.7} 170`} stroke={fill} strokeWidth="5" strokeLinecap="round" />;
    default:
      return null;
  }
}

/** The figure itself: head, neck, arms, legs and torso in the look's tone. */
function Figure({ b, tone }: { b: Body; tone: SwatchId }) {
  const skin = paint(tone);
  return (
    <g>
      {([-1, 1] as const).map((s) => (
        <g key={s}>
          <polyline points={pts(b.shoulder(s), b.elbow(s), b.wrist(s))} fill="none" stroke={INK} strokeWidth="12" strokeLinecap="round" strokeLinejoin="round" />
          <polyline points={pts(b.shoulder(s), b.elbow(s), b.wrist(s))} fill="none" stroke={skin} strokeWidth="10" strokeLinecap="round" strokeLinejoin="round" />
          <circle cx={b.wrist(s)[0]} cy={b.wrist(s)[1] + 8} r="6" fill={skin} stroke={INK} strokeWidth="1" />
          <polyline points={pts(b.hip(s), b.knee(s), b.ankle(s))} fill="none" stroke={INK} strokeWidth="15" strokeLinecap="round" strokeLinejoin="round" />
          <polyline points={pts(b.hip(s), b.knee(s), b.ankle(s))} fill="none" stroke={skin} strokeWidth="13" strokeLinecap="round" strokeLinejoin="round" />
          <ellipse cx={b.ankle(s)[0] + s * 4} cy="404" rx="9" ry="5" fill={skin} stroke={INK} strokeWidth="1" />
        </g>
      ))}
      <polygon points={torso(b, 86, 206, -2)} fill={skin} stroke={INK} strokeWidth="1" />
      <rect x="93" y="64" width="14" height="24" fill={skin} stroke={INK} strokeWidth="1" />
      <ellipse cx="100" cy="48" rx="18" ry="22" fill={skin} stroke={INK} strokeWidth="1" />
    </g>
  );
}

/**
 * The plate. `title` names the look for assistive technology (the plate is otherwise an image); without one it
 * is decorative.
 */
export function FashionPlate({ outfit, title, className = '', hot }: { outfit: Outfit; title?: string; className?: string; hot?: string | null }) {
  const b = bodyFor(outfit);
  // Taller figures stand taller on the plate, scaled about their feet.
  const k = 0.78 + ((outfit.figure.height - 1.45) / 0.6) * 0.22;
  return (
    <svg
      className={`plate ${className}`.trim()}
      viewBox="0 0 200 430"
      role={title ? 'img' : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
      focusable="false"
    >
      <ellipse cx="100" cy="414" rx="62" ry="8" fill="var(--f-plate-shadow)" />
      <g transform={`translate(100 412) scale(${k.toFixed(3)}) translate(-100 -412)`}>
        <Figure b={b} tone={outfit.tone} />
        {layered(outfit).map(({ item }) => (
          <g key={item.garment} data-garment={item.garment} style={hot ? { opacity: hot === item.garment ? 1 : 0.2, transition: 'opacity 160ms' } : undefined}>
            <Garment id={item.garment} fill={paint(item.swatch)} b={b} />
          </g>
        ))}
      </g>
    </svg>
  );
}
