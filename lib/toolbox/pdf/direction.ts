/** Hebrew, Arabic and the scripts beside them. */
const RTL = /[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufeff]/;
export const isRtl = (text: string): boolean => (text.match(new RegExp(RTL, 'g'))?.length ?? 0) * 2 > text.replace(/[^\p{L}]/gu, '').length;

/** Letters as they stand from the left, in the order they are read, or the other way about. Numbers and Latin words keep theirs. */
export function turnRtl(text: string): string {
  const pieces = text.match(/[\p{Script=Latin}\p{Nd}][\p{Script=Latin}\p{Nd}.,:/@%'’-]*(?<=[\p{Script=Latin}\p{Nd}])|[^]/gu) ?? [];
  const mirrored: Readonly<Record<string, string>> = { '(': ')', ')': '(', '[': ']', ']': '[', '«': '»', '»': '«' };
  return pieces.reverse().map((p) => mirrored[p] ?? p).join('');
}
