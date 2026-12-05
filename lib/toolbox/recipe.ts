/**
 * Scale a recipe. Each line that starts with a quantity (`2`, `1 1/2`, `3/4`, `½`, `1.5`, or a
 * range like `2-3`) has it multiplied; the rest of the line, and any line with no leading
 * quantity, is left exactly as written. Results come back as the fractions a cook reads:
 * quarters, thirds and eighths when close, a short decimal otherwise.
 */

const VULGAR: Record<string, number> = {
  '¼': 1 / 4,
  '½': 1 / 2,
  '¾': 3 / 4,
  '⅓': 1 / 3,
  '⅔': 2 / 3,
  '⅛': 1 / 8,
  '⅜': 3 / 8,
  '⅝': 5 / 8,
  '⅞': 7 / 8,
};

const NUMBER = String.raw`(?:\d+\s+\d+\/\d+|\d+\/\d+|\d+(?:\.\d+)?\s*[¼½¾⅓⅔⅛⅜⅝⅞]|[¼½¾⅓⅔⅛⅜⅝⅞]|\d+(?:\.\d+)?)`;
const LINE = new RegExp(String.raw`^(\s*)(${NUMBER})(?:(\s*(?:-|–|to)\s*)(${NUMBER}))?(?=\s|$)(.*)$`, 'su');

/** Parse "1 1/2", "3/4", "½", "1½" or "2.5". Null when it is not a quantity. */
export function parseQuantity(text: string): number | null {
  const s = text.trim();
  let m = /^(\d+)\s+(\d+)\/(\d+)$/.exec(s);
  if (m) return Number(m[1]) + Number(m[2]) / Number(m[3]);
  m = /^(\d+)\/(\d+)$/.exec(s);
  if (m) return Number(m[2]) === 0 ? null : Number(m[1]) / Number(m[2]);
  m = /^(\d+(?:\.\d+)?)?\s*([¼½¾⅓⅔⅛⅜⅝⅞])$/u.exec(s);
  if (m) return Number(m[1] ?? 0) + (VULGAR[m[2] as string] as number);
  if (/^\d+(?:\.\d+)?$/.test(s)) return Number(s);
  return null;
}

const NICE: [number, string][] = [
  [0, ''],
  [1 / 8, '1/8'],
  [1 / 4, '1/4'],
  [1 / 3, '1/3'],
  [3 / 8, '3/8'],
  [1 / 2, '1/2'],
  [5 / 8, '5/8'],
  [2 / 3, '2/3'],
  [3 / 4, '3/4'],
  [7 / 8, '7/8'],
  [1, ''],
];

/** Write a quantity the way a recipe does: `2`, `1 1/2`, `2/3`, or `0.35` when no fraction is close. */
export function formatQuantity(n: number): string {
  if (!Number.isFinite(n) || n < 0) return String(n);
  const whole = Math.floor(n);
  const frac = n - whole;
  let best: [number, string] = NICE[0] as [number, string];
  for (const candidate of NICE) if (Math.abs(candidate[0] - frac) < Math.abs(best[0] - frac)) best = candidate;
  if (Math.abs(best[0] - frac) <= 0.02) {
    const carry = best[0] === 1 ? 1 : 0;
    const label = best[1];
    const w = whole + carry;
    if (!label) return String(w);
    return w === 0 ? label : `${w} ${label}`;
  }
  return String(Number(n.toFixed(n < 10 ? 2 : 1)));
}

export function scaleRecipe(text: string, factor: number): string {
  if (!Number.isFinite(factor) || factor <= 0) return text;
  return text
    .split('\n')
    .map((line) => {
      const m = LINE.exec(line);
      if (!m) return line;
      const [, indent = '', first = '', joiner, second, rest = ''] = m;
      const a = parseQuantity(first);
      if (a === null) return line;
      const b = second === undefined ? null : parseQuantity(second);
      const scaled = formatQuantity(a * factor) + (joiner && b !== null ? `${joiner}${formatQuantity(b * factor)}` : '');
      return `${indent}${scaled}${rest}`;
    })
    .join('\n');
}
