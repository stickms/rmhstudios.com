/** How wide a letter of the heading face is, in ems, near enough. As in web-rs's `crates/ui/src/layout.rs`. */
export function em(letter: string): number {
  const code = letter.codePointAt(0)!;
  if (code >= 0x2e80) return 1.02;
  if (code >= 0x0400 && code < 0x0530) return 0.64;
  if ("iIjltfr.' ".includes(letter)) return 0.36;
  return letter !== letter.toLowerCase() ? 0.71 : 0.57;
}

/** Scripts whose letters join, or sit on one another (Arabic, Hindi): a line of them stays in one piece. */
export const joined = (text: string): boolean => /[\u0590-\u0dff]/.test(text);

/**
 * How wide a title is, in ems. The stylesheet gives the title the largest size at which it fits its column
 * (`--w`, components/feed/feed/base.css), in the server's HTML, before a script or a font is here.
 */
export function titleEms(text: string): number {
  if (joined(text)) return [...text].length * 0.5;
  return [...text].reduce((sum, letter) => sum + em(letter), 0);
}
