/**
 * Roman numerals for the section numbers of the reports that kept the old folio sheet
 * (`components/covid/CovidPage.tsx`, `components/optimization/`).
 */

/** I, II, III … */
export function roman(n: number): string {
  const table: [number, string][] = [
    [1000, 'M'], [900, 'CM'], [500, 'D'], [400, 'CD'], [100, 'C'], [90, 'XC'],
    [50, 'L'], [40, 'XL'], [10, 'X'], [9, 'IX'], [5, 'V'], [4, 'IV'], [1, 'I'],
  ];
  let out = '';
  let left = Math.max(0, Math.floor(n));
  for (const [v, s] of table) {
    while (left >= v) {
      out += s;
      left -= v;
    }
  }
  return out;
}
