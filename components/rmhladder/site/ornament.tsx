/**
 * RMH Ladder's ornament: an engraver's vocabulary drawn from Piranesi's Carceri and Bernini's Scala Regia — plate
 * marks and double rules, stepped stair-rules under a keystone, voussoired arches, coffer rosettes, hanging chains,
 * illuminated initials on hatched grounds. Every piece is inline SVG in `currentColor`, decorative (`aria-hidden`)
 * and drawn with `pathLength="1"` strokes classed `.lx-draw`, so `Engrave` can draw it in; without script it is
 * simply there. Ornament frames content and never sits under body text.
 */
import type { CSSProperties, ReactNode } from 'react';

const S = { pathLength: 1, className: 'lx-draw' } as const;

/** One corner of a plate: double rule, a volute and a small rosette. Mirrored per corner in CSS. */
export function CornerFiligree({ className = '' }: { className?: string }) {
  return (
    <svg className={`lx-corner ${className}`} viewBox="0 0 80 80" aria-hidden focusable="false">
      <path {...S} d="M2 78V2h76" />
      <path {...S} d="M9 78V9h69" />
      <path {...S} d="M9 50c17 0 26-10 26-25 0-9-7-14-13-11-6 3-5 11 1 11" />
      <path {...S} d="M50 9c0 12-5 20-14 24" />
      <circle {...S} cx="22" cy="22" r="4" />
      <path {...S} d="M28 40c9 2 15 8 17 17M40 28c8 1 14 6 17 13M9 60c5 5 10 8 16 9M60 9c5 5 8 10 9 16" />
    </svg>
  );
}

/**
 * A plate: content inside a double ruled frame with filigree in its four corners and an optional plate number
 * ("Tav. III") cut into the bottom rule, as on a bound folio of engravings.
 */
export function Plate({
  children,
  numeral,
  className = '',
  tone = 'paper',
  as: Tag = 'div',
  id,
  labelledBy,
}: {
  children: ReactNode;
  numeral?: string;
  className?: string;
  tone?: 'paper' | 'vault';
  as?: 'div' | 'section' | 'article' | 'li';
  id?: string;
  labelledBy?: string;
}) {
  return (
    <Tag className={`lx-plate ${className}`} data-tone={tone} id={id} aria-labelledby={labelledBy}>
      <CornerFiligree className="lx-corner--ss" />
      <CornerFiligree className="lx-corner--se" />
      <CornerFiligree className="lx-corner--es" />
      <CornerFiligree className="lx-corner--ee" />
      <div className="lx-plate__body">{children}</div>
      {numeral ? (
        <span className="lx-plate__numeral" aria-hidden>
          {numeral}
        </span>
      ) : null}
    </Tag>
  );
}

/** A keystone cartouche carrying a Roman numeral. */
export function Keystone({ numeral, className = '' }: { numeral: string; className?: string }) {
  return (
    <svg className={`lx-keystone ${className}`} viewBox="0 0 60 56" aria-hidden focusable="false">
      <path {...S} d="M6 4h48l-9 48H15z" />
      <path {...S} d="M12 9h36l-7 38H19z" />
      <path {...S} d="M2 4h56M22 52h16" />
      <text x="30" y="35" textAnchor="middle" className="lx-keystone__text">
        {numeral}
      </text>
    </svg>
  );
}

/**
 * A section break: a double hairline that climbs three treads on each side to a keystone in the middle — the
 * staircase as punctuation.
 */
export function StairRule({ numeral, className = '' }: { numeral?: string; className?: string }) {
  return (
    <div className={`lx-stair-rule ${className}`} aria-hidden>
      <span className="lx-stair-rule__line" />
      <svg className="lx-stair-rule__steps" viewBox="0 0 96 40" focusable="false">
        <path {...S} d="M0 36h22v-8h22v-8h22v-8h30" />
        <path {...S} d="M0 39h25v-8h22v-8h22v-8h27" />
      </svg>
      {numeral ? (
        <Keystone numeral={numeral} className="lx-stair-rule__key" />
      ) : (
        <Rosette className="lx-stair-rule__key" />
      )}
      <svg className="lx-stair-rule__steps lx-stair-rule__steps--end" viewBox="0 0 96 40" focusable="false">
        <path {...S} d="M0 36h22v-8h22v-8h22v-8h30" />
        <path {...S} d="M0 39h25v-8h22v-8h22v-8h27" />
      </svg>
      <span className="lx-stair-rule__line" />
    </div>
  );
}

/** A coffer rosette: a sunk square with an eight-petalled flower, as in the vault of a Roman gallery. */
export function Rosette({ className = '', style }: { className?: string; style?: CSSProperties }) {
  return (
    <svg className={`lx-rosette ${className}`} viewBox="0 0 64 64" aria-hidden focusable="false" style={style}>
      <rect {...S} x="2" y="2" width="60" height="60" />
      <rect {...S} x="9" y="9" width="46" height="46" />
      {[0, 45, 90, 135].map((a) => (
        <ellipse key={a} {...S} cx="32" cy="32" rx="5" ry="17" transform={`rotate(${a} 32 32)`} />
      ))}
      <circle {...S} cx="32" cy="32" r="4.5" />
    </svg>
  );
}

/** A hanging chain of alternating links, ending in a ring — the Carceri's iron, in line. */
export function Chain({ links = 9, className = '' }: { links?: number; className?: string }) {
  const h = links * 14 + 26;
  return (
    <svg className={`lx-chain ${className}`} viewBox={`0 0 24 ${h}`} aria-hidden focusable="false">
      {Array.from({ length: links }, (_, i) =>
        i % 2 === 0 ? (
          <rect key={i} {...S} x="6" y={i * 14} width="12" height="18" rx="6" />
        ) : (
          <path key={i} {...S} d={`M12 ${i * 14 + 1}v16`} />
        ),
      )}
      <circle {...S} cx="12" cy={links * 14 + 12} r="10" />
    </svg>
  );
}

/**
 * An illuminated initial: the first letter set large in Cinzel inside a framed, hatched square, floated to the
 * inline start of its paragraph. The letter is part of the text for readers and search; the frame is decoration.
 */
export function Initial({ letter }: { letter: string }) {
  return (
    <span className="lx-initial" aria-hidden>
      <span className="lx-initial__letter">{letter}</span>
    </span>
  );
}

/** A paragraph opening on an illuminated initial. The full text stays in the paragraph for assistive tech. */
export function IlluminatedParagraph({ text, className = '' }: { text: string; className?: string }) {
  const first = text.charAt(0);
  return (
    <p className={`lx-illuminated ${className}`}>
      <Initial letter={first} />
      <span className="sr-only">{first}</span>
      {text.slice(1)}
    </p>
  );
}

/** Hatching patterns for the scene SVGs (ids are scoped by `prefix` so two scenes on a page never collide). */
export function HatchDefs({ prefix }: { prefix: string }) {
  return (
    <defs>
      <pattern id={`${prefix}-h`} width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
        <line x1="0" y1="0" x2="0" y2="6" className="lx-hatch-line" />
      </pattern>
      <pattern id={`${prefix}-x`} width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(30)">
        <line x1="0" y1="0" x2="0" y2="7" className="lx-hatch-line" />
        <line x1="0" y1="0" x2="7" y2="0" className="lx-hatch-line" />
      </pattern>
      <radialGradient id={`${prefix}-light`} cx="50%" cy="38%" r="62%">
        <stop offset="0%" className="lx-light-stop lx-light-stop--core" />
        <stop offset="55%" className="lx-light-stop lx-light-stop--mid" />
        <stop offset="100%" className="lx-light-stop lx-light-stop--edge" />
      </radialGradient>
    </defs>
  );
}

/** Roman numerals for plate numbers and rungs (1–39 is all the site ever needs). */
export function roman(n: number): string {
  const table: Array<[number, string]> = [
    [10, 'X'],
    [9, 'IX'],
    [5, 'V'],
    [4, 'IV'],
    [1, 'I'],
  ];
  let out = '';
  let rest = Math.max(0, Math.floor(n));
  for (const [v, s] of table) {
    while (rest >= v) {
      out += s;
      rest -= v;
    }
  }
  return out;
}
