/**
 * /rmh-fashion/atelier — "The cutting mat". A figure is measured, covered, thickened, lofted, placed and dyed on a
 * pinned croquis, with the maker's marks around it: tailor's chalk on the green mat (a tape, brackets, a thickness
 * ladder, a strike through the coat the parka evicted) and pencil on the paper (landmarks, hatching, loft stations, a
 * ghost outline). Every chalk mark is an SVG stroke through one shared grain filter; no handwriting face anywhere.
 * The numbers are the wardrobe's own (`getGarment().offset`, `FIGURE_LIMITS`, the default figure), not typed in.
 *
 * Layout: where scripts run and motion is allowed, a split screen: the worksheet is sticky on one side (a 42svh strip
 * on a phone) and the six steps scroll beside it, each one setting the worksheet as it crosses the middle of the
 * screen. Otherwise (no script, reduced motion) the same six worksheets sit inline, one per step, complete.
 */
import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { MomentumField } from '@/components/venture-fx';
import { DEFAULT_FIGURE, FIGURE_LIMITS } from '@/lib/fashion/figure';
import { getGarment } from '@/lib/fashion/garments';
import { dye, wear, type Outfit } from '@/lib/fashion/wardrobe';
import type { SwatchId } from '@/lib/fashion/palette';
import { FLink } from './shared';
import { FashionPlate, plateGeometry, plateTransform, type PlateGeometry } from './FashionPlate';

const mm = (id: string) => Math.round((getGarment(id)?.offset ?? 0) * 1000);

const DYES: readonly [SwatchId, SwatchId, SwatchId][] = [
  ['rose', 'sky', 'bone'],
  ['sky', 'bone', 'rose'],
  ['bone', 'rose', 'sky'],
];

/** The plate at each step: bare, then a shirt, a jumper, a coat, a parka that evicts the coat, then re-dyed. */
function stepOutfits(dyeSet: number): Outfit[] {
  const bare: Outfit = { figure: { ...DEFAULT_FIGURE }, tone: 'sand', worn: [] };
  const shirt = wear(wear(wear(bare, 'shirt'), 'trousers'), 'dress-shoes');
  const jumper = wear(shirt, 'jumper');
  const coat = wear(jumper, 'coat');
  const parka = wear(coat, 'parka');
  const [a, b, c] = DYES[dyeSet]!;
  const dyed = dye(dye(dye(parka, 'parka', a), 'jumper', b), 'trousers', c);
  return [bare, shirt, jumper, coat, parka, dyed];
}

/* ── the worksheet ────────────────────────────────────────────────────────── */

/** Shared defs: the chalk grain, the pencil hatch. Mounted once. */
function AtelierDefs() {
  return (
    <svg className="at-defs" width="0" height="0" aria-hidden="true" focusable="false" style={{ position: 'absolute' }}>
      <defs>
        <filter id="at-chalk" x="-5%" y="-5%" width="110%" height="110%" colorInterpolationFilters="sRGB">
          <feTurbulence type="fractalNoise" baseFrequency="0.55" numOctaves="2" seed="3" result="n" />
          <feDisplacementMap
            in="SourceGraphic"
            in2="n"
            scale="2.4"
            xChannelSelector="R"
            yChannelSelector="G"
            result="d"
          />
          <feTurbulence type="fractalNoise" baseFrequency="1.4" numOctaves="1" seed="9" result="g" />
          <feColorMatrix
            in="g"
            type="matrix"
            values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 2.6 -0.55"
            result="grain"
          />
          <feComposite in="d" in2="grain" operator="in" />
        </filter>
        <pattern id="at-hatch" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(40)">
          <path d="M0 0V5" stroke="#22141c" strokeWidth="0.7" opacity="0.5" />
        </pattern>
      </defs>
    </svg>
  );
}

const T = ({
  x,
  y,
  children,
  anchor = 'start',
  size = 12,
}: {
  x: number;
  y: number;
  children: ReactNode;
  anchor?: 'start' | 'end' | 'middle';
  size?: number;
}) => (
  <text x={x} y={y} textAnchor={anchor} fontSize={size} className="at-ctext">
    {children}
  </text>
);

/** The chalk on the mat, in plate coordinates (the paper is x 16 to 184). One group per step; CSS shows the live one. */
function ChalkMarks({ geo, outfit }: { geo: PlateGeometry; outfit: Outfit }) {
  const { t } = useTranslation('c-rmhfashion');
  const b = geo.body;
  const top = 30.4;
  const floor = 417.5;
  const cm = Math.round(outfit.figure.height * 100);
  const per = ((floor - top) / cm) * 5;
  const tape: ReactNode[] = [];
  const nums: ReactNode[] = [];
  for (let i = 0; i * per <= floor - top + 0.1; i++) {
    const y = floor - i * per;
    const long = i % 5 === 0;
    tape.push(<path key={i} d={`M${-20 - (long ? 9 : 5)} ${y.toFixed(1)}H-20`} />);
    if (long && i > 0)
      nums.push(
        <T key={i} x={-33} y={y + 3.4} anchor="end" size={11.5}>
          {i * 5}
        </T>,
      );
  }
  const shirt = mm('shirt');
  const jumper = mm('jumper');
  const coat = mm('coat');
  const sc = 2.4;
  const L = 194;
  /** One step's marks: strokes through the grain filter, lettering clean beside them. */
  const g = (n: number, strokes: ReactNode, texts: ReactNode) => (
    <g className="at-cs" data-cs={n}>
      <g
        filter="url(#at-chalk)"
        fill="none"
        stroke="var(--at-chalk)"
        strokeWidth="1.7"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        {strokes}
      </g>
      {texts}
    </g>
  );
  return (
    <g transform={plateTransform(geo.k)}>
      {/* the tape: a measured edge down the left of the paper, always */}
      <g filter="url(#at-chalk)" fill="none" stroke="var(--at-chalk)" strokeWidth="1.7" strokeLinecap="round">
        <path d={`M-20 ${top}V${floor}`} />
        {tape}
        <path d={`M-20 ${top}H12M-20 ${floor}H12`} strokeDasharray="1 5" />
      </g>
      {nums}
      <T x={-20} y={top - 8} anchor="end" size={12}>
        {t('atelier.ws.height', { defaultValue: '{{cm}} cm', cm })}
      </T>

      {g(
        0,
        <path d={`M${L} ${top}h20M${L} ${b.tx(-1, 100)[1]}h20M${L} 170h20M${L} 214h20M${L} 304h20`} />,
        <>
          <T x={L + 28} y={top + 4}>
            {t('atelier.ws.head', { defaultValue: 'head' })}
          </T>
          <T x={L + 28} y={104}>
            {t('atelier.ws.shoulder', { defaultValue: 'shoulder' })}
          </T>
          <T x={L + 28} y={174}>
            {t('atelier.ws.waist', { defaultValue: 'waist' })}
          </T>
          <T x={L + 28} y={218}>
            {t('atelier.ws.hip', { defaultValue: 'hip' })}
          </T>
          <T x={L + 28} y={308}>
            {t('atelier.ws.knee', { defaultValue: 'knee' })}
          </T>
          <T x={L} y={352}>
            {t('atelier.ws.build', { defaultValue: 'build {{n}}', n: outfit.figure.build.toFixed(2) })}
          </T>
          <T x={L} y={370}>
            {t('atelier.ws.taper', { defaultValue: 'taper {{n}}', n: outfit.figure.taper.toFixed(2) })}
          </T>
        </>,
      )}
      {g(
        1,
        <>
          <path d={`M${L} ${b.tx(-1, 100)[1] - 2}q8 0 8 8V206q0 8 -8 8`} />
          <path d={`M${L} 220q8 0 8 8v156q0 8 -8 8`} />
        </>,
        <>
          <T x={L + 16} y={146}>
            {t('atelier.ws.shirt', { defaultValue: 'shirt' })}
          </T>
          <T x={L + 16} y={162} size={11.5}>
            {t('atelier.ws.torso-arms', { defaultValue: 'torso + arms' })}
          </T>
          <T x={L + 16} y={178} size={11.5}>
            {t('atelier.ws.mm', { defaultValue: '{{mm}} mm', mm: shirt })}
          </T>
          <T x={L + 16} y={296}>
            {t('atelier.ws.trousers', { defaultValue: 'trousers' })}
          </T>
          <T x={L + 16} y={312} size={11.5}>
            {t('atelier.ws.legs', { defaultValue: 'thighs + shins' })}
          </T>
        </>,
      )}
      {g(
        2,
        <>
          <path d={`M${L} 218h${shirt * sc}M${L} 244h${jumper * sc}`} strokeWidth="5" />
          <path d={`M${L + shirt * sc} 258v14M${L + jumper * sc} 258v14M${L + shirt * sc} 265H${L + jumper * sc}`} />
        </>,
        <>
          <T x={L} y={210}>
            {t('atelier.ws.shirt-mm', { defaultValue: 'shirt {{mm}} mm', mm: shirt })}
          </T>
          <T x={L} y={236}>
            {t('atelier.ws.jumper-mm', { defaultValue: 'jumper {{mm}} mm', mm: jumper })}
          </T>
          <T x={L} y={292}>
            {t('atelier.ws.diff', { defaultValue: '{{diff}} mm', diff: jumper - shirt })}
          </T>
          <T x={L} y={308} size={11.5}>
            {t('atelier.ws.between', { defaultValue: 'between them' })}
          </T>
        </>,
      )}
      {g(
        3,
        <path d={`M${L} 218h${coat * 1.5}`} strokeWidth="5" />,
        <>
          <T x={L} y={210}>
            {t('atelier.ws.coat-mm', { defaultValue: 'coat {{mm}} mm', mm: coat })}
          </T>
          <T x={L} y={246} size={11.5}>
            {t('atelier.ws.stations', { defaultValue: '8 to 26 stations' })}
          </T>
          <T x={L} y={261} size={11.5}>
            {t('atelier.ws.per-segment', { defaultValue: 'a segment,' })}
          </T>
          <T x={L} y={276} size={11.5}>
            {t('atelier.ws.loft', { defaultValue: 'lofted through' })}
          </T>
          <T x={L} y={291} size={11.5}>
            {t('atelier.ws.rings', { defaultValue: 'the rings' })}
          </T>
        </>,
      )}
      {g(
        4,
        <path d={`M${L} 128l30 30M${L + 30} 128l-30 30`} strokeWidth="2.4" />,
        <>
          <T x={L} y={176}>
            {t('atelier.ws.coat-off', { defaultValue: 'coat' })}
          </T>
          <T x={L} y={192} size={11.5}>
            {t('atelier.ws.rail', { defaultValue: 'back on the rail' })}
          </T>
          <T x={L} y={236}>
            {t('atelier.ws.parka-on', { defaultValue: 'parka' })}
          </T>
          <T x={L} y={252} size={11.5}>
            {t('atelier.ws.outer', { defaultValue: 'outer layer' })}
          </T>
          <T x={L} y={286} size={11.5}>
            {t('atelier.ws.slot', { defaultValue: 'one place,' })}
          </T>
          <T x={L} y={301} size={11.5}>
            {t('atelier.ws.thing', { defaultValue: 'one thing' })}
          </T>
        </>,
      )}
      {g(
        5,
        <>
          {['a', 'b', 'c'].map((k, i) => (
            <circle key={k} cx={L + 10 + i * 28} cy={150} r="11" />
          ))}
        </>,
        <>
          <T x={L} y={190}>
            {t('atelier.ws.dyes', { defaultValue: 'twelve fixed dyes,' })}
          </T>
          <T x={L} y={206} size={11.5}>
            {t('atelier.ws.same-shape', { defaultValue: 'the shape unchanged' })}
          </T>
        </>,
      )}
    </g>
  );
}

/** Pencil on the paper, in plate coordinates. */
function PencilMarks({ geo, step, coatGhost }: { geo: PlateGeometry; step: number; coatGhost: string[] }) {
  const b = geo.body;
  const pencil = { fill: 'none', stroke: '#22141c', strokeWidth: 0.7, strokeLinecap: 'round' as const, opacity: 0.75 };
  if (step === 0) {
    return (
      <g {...pencil} strokeDasharray="2 3">
        <path d="M24 30.4H178M24 100H178M24 170H178M24 214H178M24 304H178" />
      </g>
    );
  }
  if (step === 1) {
    return (
      <g>
        {geo.outline('shirt').map((d, i) => (
          <path key={`s${i}`} d={d} fill="url(#at-hatch)" />
        ))}
        {geo.outline('trousers').map((d, i) => (
          <path key={`t${i}`} d={d} fill="url(#at-hatch)" />
        ))}
      </g>
    );
  }
  if (step === 2) {
    const y = 190;
    const a = b.tx(-1, y, 1.8);
    const c = b.tx(-1, y, 4.4);
    return (
      <g {...pencil} opacity={0.9}>
        <path d={`M${c[0] - 7} ${c[1]}H${a[0] + 0.5}`} strokeWidth="1.2" />
        <path d={`M${c[0] - 7} ${c[1] - 4}V${c[1] + 4}M${a[0] + 0.5} ${c[1] - 4}V${c[1] + 4}`} />
      </g>
    );
  }
  if (step === 3) {
    const rows: ReactNode[] = [];
    for (let y = 108; y < 300; y += 16) {
      const o = 5.2 + (11 * Math.max(0, y - 190)) / 116;
      const l = b.tx(-1, y, o);
      const r = b.tx(1, y, o);
      rows.push(<path key={y} d={`M${l[0]} ${l[1]}Q${(l[0] + r[0]) / 2} ${l[1] + 6} ${r[0]} ${r[1]}`} />);
    }
    return (
      <g {...pencil} strokeDasharray="1.5 2.5">
        {rows}
      </g>
    );
  }
  if (step === 4) {
    return (
      <g {...pencil} strokeDasharray="4 3" strokeWidth={0.9}>
        {coatGhost.map((d, i) => (
          <path key={i} d={d} />
        ))}
      </g>
    );
  }
  return null;
}

function Worksheet({ step, outfits, className = '' }: { step: number; outfits: Outfit[]; className?: string }) {
  const { t } = useTranslation('c-rmhfashion');
  const outfit = outfits[step]!;
  const geo = plateGeometry(outfit);
  const coatGhost = step === 4 ? plateGeometry(outfits[3]!).outline('coat') : [];
  const caps = [
    t('atelier.s1.caption', { defaultValue: 'The figure, bare: 175 cm, build and taper at the middle.' }),
    t('atelier.s2.caption', { defaultValue: 'A shirt, trousers and shoes go on.' }),
    t('atelier.s3.caption', { defaultValue: 'A jumper, outside the shirt by the difference in their thickness.' }),
    t('atelier.s4.caption', { defaultValue: 'A coat to the knee, lofted over everything beneath it.' }),
    t('atelier.s5.caption', { defaultValue: 'The parka goes on; the coat goes back on the rail.' }),
    t('atelier.s6.caption', { defaultValue: 'The same outfit in rose, sky and bone.' }),
  ];
  return (
    <figure className={`at-ws ${className}`.trim()} data-step={step}>
      <div className="at-mat">
        <div className="at-paper">
          <FashionPlate
            outfit={outfit}
            title={caps[step]}
            overlay={(g) => <PencilMarks geo={g} step={step} coatGhost={coatGhost} />}
          />
        </div>
        <svg className="at-chalk" viewBox="-56 0 350 440" aria-hidden="true" focusable="false">
          <ChalkMarks geo={geo} outfit={outfit} />
        </svg>
      </div>
      <figcaption className="at-cap fx-caps">{caps[step]}</figcaption>
    </figure>
  );
}

/** A roman numeral as chalk strokes. `pathLength` is 1 so one dash rule draws any of them. */
const NUMERALS = [
  'M30 8V52',
  'M22 8V52M38 8V52',
  'M16 8V52M30 8V52M44 8V52',
  'M10 8V52M24 8L36 52L48 8',
  'M16 8L30 52L44 8',
  'M10 8L22 52L34 8M46 8V52',
];
function Numeral({ n }: { n: number }) {
  return (
    <svg className="at-num" viewBox="0 0 60 60" aria-hidden="true" focusable="false">
      <g
        filter="url(#at-chalk)"
        fill="none"
        stroke="var(--at-chalk)"
        strokeWidth="4.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        {NUMERALS[n]!.split('M')
          .filter(Boolean)
          .map((d, i) => (
            <path key={i} d={`M${d}`} pathLength={1} />
          ))}
      </g>
    </svg>
  );
}

/** A chalk rule under a title. */
function Underline() {
  return (
    <svg className="at-rule" viewBox="0 0 300 12" preserveAspectRatio="none" aria-hidden="true" focusable="false">
      <path
        d="M2 7C60 3 120 9 180 5S270 6 298 4"
        pathLength={1}
        fill="none"
        stroke="var(--at-chalk)"
        strokeWidth="3"
        strokeLinecap="round"
        filter="url(#at-chalk)"
      />
    </svg>
  );
}

/* ── the page ─────────────────────────────────────────────────────────────── */

export default function AtelierPage() {
  const { t } = useTranslation('c-rmhfashion');
  const [dyeSet, setDyeSet] = useState(0);
  const [active, setActive] = useState(0);
  const outfits = stepOutfits(dyeSet);
  const list = useRef<HTMLOListElement>(null);
  const hMin = Math.round(FIGURE_LIMITS.height.min * 100);
  const hMax = Math.round(FIGURE_LIMITS.height.max * 100);

  // The step crossing the middle of the screen sets the worksheet.
  useEffect(() => {
    const items = Array.from(list.current?.querySelectorAll<HTMLElement>('[data-step-i]') ?? []);
    if (!items.length || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) if (e.isIntersecting) setActive(Number((e.target as HTMLElement).dataset.stepI));
      },
      { rootMargin: '-48% 0px -48% 0px' },
    );
    items.forEach((el) => io.observe(el));
    return () => io.disconnect();
  }, []);

  const steps: Array<{ title: string; body: ReactNode }> = [
    {
      title: t('atelier.s1.title', { defaultValue: 'Take the measure' }),
      body: t('atelier.s1.body', {
        defaultValue:
          'Three numbers make the figure: height from {{min}} to {{max}} centimetres, build, and taper, which widens the shoulders and narrows the waist about their midpoint. Every landmark, from the chin to the knee, is a fraction of the height, in the seven-and-a-half-head proportions figure drawing has used for centuries, so the whole body moves together.',
        min: hMin,
        max: hMax,
      }),
    },
    {
      title: t('atelier.s2.title', { defaultValue: 'Name what it covers' }),
      body: t('atelier.s2.body', {
        defaultValue:
          'A pattern here is a sentence, not a drawing. A shirt is the torso from 14 per cent of its length up, and both arms to 92 per cent of the forearm, {{mm}} millimetres off the skin. Trousers are the lower third of the torso, the thighs, and the shins to 96 per cent of their length. Nothing says what the shirt looks like; the body it is put on says that.',
        mm: mm('shirt'),
      }),
    },
    {
      title: t('atelier.s3.title', { defaultValue: 'Give it a thickness' }),
      body: t('atelier.s3.body', {
        defaultValue:
          'The jumper sits {{jumper}} millimetres off the skin, the shirt {{shirt}}. That gap is the whole of the layering system: the jumper is drawn outside the shirt because it is outside the shirt, and no list anywhere says so.',
        jumper: mm('jumper'),
        shirt: mm('shirt'),
      }),
    },
    {
      title: t('atelier.s4.title', { defaultValue: 'Loft the cloth' }),
      body: t('atelier.s4.body', {
        defaultValue:
          'Along each body segment the atelier sets between 8 and 26 stations, takes the body’s cross-section at each, pushes it out by the garment’s thickness and lofts a surface through the rings. A coat is that, at {{mm}} millimetres, over the torso, both arms and the top of the thighs widened and flared for the skirt of the coat.',
        mm: mm('coat'),
      }),
    },
    {
      title: t('atelier.s5.title', { defaultValue: 'One place, one thing' }),
      body: t('atelier.s5.body', {
        defaultValue:
          'The coat and the parka both claim the outer layer, so putting the parka on takes the coat off. It is the rule every dressing room already has, and it is the only rule: everything else the wardrobe does follows from it and from the millimetres.',
      }),
    },
    {
      title: t('atelier.s6.title', { defaultValue: 'Dye it, then poke it' }),
      body: t('atelier.s6.body', {
        defaultValue:
          'Twelve fixed dyes, re-applied to any worn piece without changing its shape. Then the ripple: every surface on the figure measures its distance from the same point on the chest, so one poke sends one wave across the body and everything on it, instead of each garment ringing on its own.',
      }),
    },
  ];
  const dyeNames: Partial<Record<SwatchId, string>> = {
    rose: t('atelier.dye-rose', { defaultValue: 'Rose' }),
    sky: t('atelier.dye-sky', { defaultValue: 'Sky' }),
    bone: t('atelier.dye-bone', { defaultValue: 'Bone' }),
  };

  const notions = [
    t('atelier.notion-spool', { defaultValue: 'Spool of rose silk' }),
    t('atelier.notion-thimble', { defaultValue: 'Celadon thimble' }),
    t('atelier.notion-ring', { defaultValue: 'Gilt tape ring' }),
    t('atelier.notion-pearl', { defaultValue: 'Pearl button' }),
    t('atelier.notion-stud', { defaultValue: 'Gold stud' }),
    t('atelier.notion-needle', { defaultValue: 'Needle case' }),
  ];

  return (
    <div className="at" data-active={active}>
      <AtelierDefs />
      <header className="at-head fx-wrap">
        <p className="fx-caps at-kicker">{t('nav.atelier', { defaultValue: 'Atelier' })}</p>
        <h1 className="at-title">{t('atelier.title', { defaultValue: 'From a body to a garment' })}</h1>
        <Underline />
        <p className="at-lede">
          {t('atelier.lede', {
            defaultValue:
              'There is no garment geometry anywhere in this house, only body geometry with an offset. Here is how a figure is measured, covered, thickened, lofted, dressed and dyed, one step at a time.',
          })}
        </p>
      </header>

      <section className="at-work fx-wrap" aria-label={t('atelier.steps-label', { defaultValue: 'Six steps' })}>
        <div className="at-panel" aria-hidden="true">
          <Worksheet step={active} outfits={outfits} />
        </div>
        <ol ref={list} className="at-steps">
          {steps.map((s, i) => (
            <li key={i} className="at-step" data-step-i={i} data-on={active === i ? 'true' : undefined}>
              <Numeral n={i} />
              <div className="at-step-copy">
                <h2 className="at-step-title">{s.title}</h2>
                <p className="at-step-body">{s.body}</p>
                {i === 5 ? (
                  <div
                    className="at-dyes"
                    role="group"
                    aria-label={t('atelier.dye-group', { defaultValue: 'Dye the outfit' })}
                  >
                    {DYES.map((set, k) => (
                      <button
                        key={k}
                        type="button"
                        className="at-dye"
                        aria-pressed={dyeSet === k}
                        onClick={() => setDyeSet(k)}
                      >
                        <span
                          className="at-dye-chip"
                          aria-hidden="true"
                          style={{ background: `var(--rmhfash-swatch-${set[0]})` }}
                        />
                        {t('atelier.dye-set', {
                          defaultValue: 'Parka in {{dye}}',
                          dye: (dyeNames[set[0]] ?? '').toLowerCase(),
                        })}
                      </button>
                    ))}
                  </div>
                ) : null}
              </div>
              <Worksheet step={i} outfits={outfits} className="at-inline" />
            </li>
          ))}
        </ol>
      </section>

      <section className="at-trays fx-wrap" aria-labelledby="rmhf-notions">
        <div className="at-trays-head">
          <p className="fx-caps at-kicker">{t('atelier.notions-kicker', { defaultValue: 'The notions tray' })}</p>
          <h2 id="rmhf-notions" className="at-h2">
            {t('atelier.notions-title', { defaultValue: 'Pick them up, throw them, watch them settle.' })}
          </h2>
        </div>
        <MomentumField
          className="at-tray"
          label={t('atelier.notions-label', { defaultValue: 'A tray of sewing notions you can drag and throw' })}
          gravity={0.6}
          environment
          fallback={
            <ul className="at-notions">
              {notions.map((n) => (
                <li key={n}>{n}</li>
              ))}
            </ul>
          }
          bodies={[
            { shape: 'cylinder', color: '#d98c98', metalness: 0.2, roughness: 0.4, size: 0.2, label: notions[0]! },
            { shape: 'cone', color: '#d3e4d9', metalness: 0.1, roughness: 0.35, size: 0.2, label: notions[1]! },
            { shape: 'torus', color: '#a5624a', metalness: 1, roughness: 0.25, size: 0.2, label: notions[2]! },
            {
              shape: 'sphere',
              color: '#fffaf3',
              metalness: 0.2,
              roughness: 0.2,
              clearcoat: 1,
              size: 0.2,
              label: notions[3]!,
            },
            { shape: 'octahedron', color: '#a5624a', metalness: 1, roughness: 0.2, size: 0.18, label: notions[4]! },
            { shape: 'capsule', color: '#94414f', metalness: 0.3, roughness: 0.3, size: 0.2, label: notions[5]! },
          ]}
        />
      </section>

      <section className="at-roles fx-wrap" aria-labelledby="rmhf-roles">
        <h2 id="rmhf-roles" className="at-h2">
          {t('atelier.roles-title', { defaultValue: 'Three pairs of hands' })}
        </h2>
        <ul className="at-role-list">
          <li>
            <h3>{t('atelier.agent-cutter', { defaultValue: 'Cutter' })}</h3>
            <p>
              {t('atelier.role-cutter', {
                defaultValue: 'Writes the sentence: which parts of the body, how far off the skin.',
              })}
            </p>
          </li>
          <li>
            <h3>{t('atelier.agent-fitter', { defaultValue: 'Fitter' })}</h3>
            <p>
              {t('atelier.role-fitter', {
                defaultValue: 'Puts it on the figure and lets the figure decide how it hangs.',
              })}
            </p>
          </li>
          <li>
            <h3>{t('atelier.agent-dyer', { defaultValue: 'Dyer' })}</h3>
            <p>
              {t('atelier.role-dyer', { defaultValue: 'Picks one of twelve fixed dyes and never touches the shape.' })}
            </p>
          </li>
        </ul>
      </section>

      <section className="at-refuse fx-wrap" aria-labelledby="rmhf-craft">
        <h2 id="rmhf-craft" className="at-h2">
          {t('atelier.craft-title', { defaultValue: 'What the studio refuses to do' })}
        </h2>
        <ul className="at-refusals">
          {[
            [
              t('atelier.craft-1.title', { defaultValue: 'No second pattern for a second size.' }),
              t('atelier.craft-1.body', {
                defaultValue:
                  'One entry per garment fits every figure from the shortest to the tallest, because the entry never mentions a size.',
              }),
            ],
            [
              t('atelier.craft-2.title', { defaultValue: 'No drawing order to maintain.' }),
              t('atelier.craft-2.body', {
                defaultValue:
                  'Layers sort by their thickness. A new garment finds its own place in the stack the moment it has a number.',
              }),
            ],
            [
              t('atelier.craft-3.title', { defaultValue: 'No colour that changes with the lights.' }),
              t('atelier.craft-3.body', {
                defaultValue:
                  'The dyes are fixed values, read by the swatch and the cloth alike, so what you picked is what you get.',
              }),
            ],
          ].map(([h, p]) => (
            <li key={h}>
              <svg className="at-strike" viewBox="0 0 40 40" aria-hidden="true" focusable="false">
                <path
                  d="M6 8L34 34M34 8L6 34"
                  fill="none"
                  stroke="var(--at-chalk)"
                  strokeWidth="4.5"
                  strokeLinecap="round"
                  filter="url(#at-chalk)"
                />
              </svg>
              <div>
                <h3>{h}</h3>
                <p>{p}</p>
              </div>
            </li>
          ))}
        </ul>
        <FLink to="/rmh-fashion/studio" className="fx-btn fx-btn-solid at-go">
          {t('home.cta-studio', { defaultValue: 'Enter the studio' })}
        </FLink>
      </section>
    </div>
  );
}
