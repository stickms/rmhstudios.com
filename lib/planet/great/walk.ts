/** How the keys go about the great tree, and how typed letters find a place: pure, so that both can be tested without a page. */

/** A place, one of the small names under it, or one of the roots. */
export type Spot = { of: number; nth?: number } | { root: number };
/** How many places there are, how many small names each has, and how many roots. */
export interface Tree {
  places: number;
  under: readonly number[];
  roots: number;
}

/**
 * Where an arrow leads: up and down along one side of the trunk, out along a limb through its small names, and in again and
 * over to the other side. Under the lowest are the roots. Where nothing is it stays.
 */
export function walk(tree: Tree, at: Spot, key: 'up' | 'down' | 'left' | 'right'): Spot {
  const { places, under, roots } = tree;
  if ('root' in at) {
    if (key === 'down') return at;
    if (key !== 'up')
      return {
        root: Math.max(0, Math.min(roots - 1, at.root + (key === 'left' ? -1 : 1))),
      };
    const side = at.root * 2 < roots ? 0 : 1;
    const last = places - 1;
    return { of: Math.max(0, last % 2 === side ? last : last - 1) };
  }
  const { of, nth } = at;
  const right = of % 2 === 1;
  if (key === 'up' || key === 'down') {
    const next = of + (key === 'up' ? -2 : 2);
    if (next < 0) return nth === undefined ? at : { of };
    if (next < places) return { of: next };
    return roots ? { root: right ? roots - 1 : 0 } : at;
  }
  if ((key === 'right') === right) {
    const out = nth === undefined ? 0 : nth + 1;
    return out < (under[of] ?? 0) ? { of, nth: out } : at;
  }
  if (nth !== undefined) return nth ? { of, nth: nth - 1 } : { of };
  const over = right ? of - 1 : of + 1;
  return over < places ? { of: over } : at;
}

const plain = (word: string) => word.normalize('NFD').replace(/\p{M}/gu, '').toLocaleLowerCase();

/** The first of `words` that begins with what was typed, then one with a word that does, then one that has it anywhere. */
export function find(words: readonly string[], typed: string): number {
  const want = plain(typed).trim();
  if (!want) return -1;
  const all = words.map(plain);
  const tests = [
    (word: string) => word.startsWith(want),
    (word: string) => word.split(/[\s&/-]+/).some((one) => one.startsWith(want)),
    (word: string) => word.includes(want),
  ];
  for (const test of tests) {
    const at = all.findIndex(test);
    if (at >= 0) return at;
  }
  return -1;
}
