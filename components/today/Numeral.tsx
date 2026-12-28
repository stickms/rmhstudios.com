import { cn } from '@/lib/utils';
import { NUMERALS } from './numerals.gen';

const TIGHT = 34;
const GROUP = 170;
const TOP = -735;
const HEIGHT = 750;

/** A whole count in the pad's own numerals, as outlines, with the number itself beside it for a screen reader and a copy. */
export function Numeral({ text, className }: { text: string; className?: string }) {
  if (!/^\d[\d\s.,'’]*$/.test(text)) return <span className={cn('td-numeral', className)}>{text}</span>;
  let x = 0;
  const glyphs = [...text].flatMap((c) => {
    const g = /\d/.test(c) ? NUMERALS[Number(c)] : undefined;
    // The outlines have no comma: thousands stand apart by a space.
    if (!g) {
      x += GROUP;
      return [];
    }
    const at = x;
    x += g.w - TIGHT;
    return [{ d: g.d, at }];
  });
  const width = x + TIGHT;
  return (
    <span className={cn('td-numeral', className)}>
      <svg
        viewBox={`0 ${TOP} ${width} ${HEIGHT}`}
        style={{ inlineSize: `${width / 1000}em` }}
        fill="currentColor"
        aria-hidden="true"
        focusable="false"
      >
        {glyphs.map((g, i) => (
          <path key={i} d={g.d} transform={`translate(${g.at} 0)`} />
        ))}
      </svg>
      <span className="sr-only">{text}</span>
    </span>
  );
}
