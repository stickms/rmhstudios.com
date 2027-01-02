/** Lowercase a-z and 0-9 with single hyphens between, or '' when nothing is left. Accented letters are dropped, not folded. */
export const asciiSlug = (text: string): string =>
  text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
