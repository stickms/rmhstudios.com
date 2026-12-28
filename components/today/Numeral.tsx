import { cn } from '@/lib/utils';
import { NUMERALS } from './numerals.gen';

const TIGHT = 34;
const TOP = -735;
const HEIGHT = 750;

/** A count in the pad's own numerals, as outlines, with the number itself beside it for a screen reader and a copy. */
export function Numeral({ text, className }: { text: string; className?: string }) {
  if (!/^\d+$/.test(text)) return <span className={cn('td-numeral', className)}>{text}</span>;
  let x = 0;
  const glyphs = [...text].map((c) => {
    const g = NUMERALS[Number(c)]!;
    const at = x;
    x += g.w - TIGHT;
    return { d: g.d, at };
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
