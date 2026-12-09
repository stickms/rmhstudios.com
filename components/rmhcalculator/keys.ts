/**
 * The Scientific keypad as data (spec docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md section 5.3).
 *
 * One table of keys, and one matrix per layout. A matrix is both the visual layout (its rows become the toolbar's
 * `grid-template-areas`, so CSS places each key by name) and the arrow-key order (`keyMove`), so what a reader sees
 * and where an arrow goes can never disagree.
 *
 *  - From 720px: the functions are 3 by 5 beside the main block's 4 by 5, one 7 by 5 block.
 *  - Below 720px: the functions are 6 by 2 with a second-function layer (`2nd`): with it on, `sin cos tan √` become
 *    `sin⁻¹ cos⁻¹ tan⁻¹ n!` (their legends and names change, and so does what they type), and it turns off after the
 *    next function key, as on a hand calculator. The four inverse keys and `n!` are not in the narrow matrix and are
 *    hidden there; `2nd` is not in the wide one and is hidden from 720px.
 *  - The main block is 4 by 5 at both, with `0` two cells wide.
 *
 * Pure: no React, no i18n (Keypad.tsx names each key through `t()`).
 */

export type KeyTone = 'membrane' | 'digit' | 'op' | 'signal';

export type KeyId =
  | 'second'
  | 'sin'
  | 'cos'
  | 'tan'
  | 'asin'
  | 'acos'
  | 'atan'
  | 'ln'
  | 'log'
  | 'sqrt'
  | 'pow'
  | 'pi'
  | 'e'
  | 'open'
  | 'close'
  | 'fact'
  | 'clear'
  | 'back'
  | 'percent'
  | 'divide'
  | 'multiply'
  | 'minus'
  | 'plus'
  | 'point'
  | 'equals'
  | 'k0'
  | 'k1'
  | 'k2'
  | 'k3'
  | 'k4'
  | 'k5'
  | 'k6'
  | 'k7'
  | 'k8'
  | 'k9';

/** What a key's face shows: text with an optional superscript, or a glyph Geist Mono does not carry. */
export type Legend = { text: string; sup?: string } | { glyph: 'pi' | 'sqrt' | 'back' };

export interface KeyDef {
  id: KeyId;
  tone: KeyTone;
  legend: Legend;
  /** What the key types at the field's caret. */
  insert?: string;
  /** A key that acts instead of typing. */
  action?: 'clear' | 'back' | 'equals' | 'second';
  /** A function key (the `2nd` layer turns off after one of these). */
  fn?: boolean;
  /** Heavier legend (AC and backspace). */
  strong?: boolean;
  /** Two cells wide. */
  span?: 2;
}

/** U+2212, the minus sign: Geist Mono's Latin subset carries it, and it is the width of `+`. */
const MINUS = '−';

const digit = (n: number): KeyDef => ({
  id: `k${n}` as KeyId,
  tone: 'digit',
  legend: { text: String(n) },
  insert: String(n),
  span: n === 0 ? 2 : undefined,
});

export const KEYS: Readonly<Record<KeyId, KeyDef>> = {
  second: { id: 'second', tone: 'membrane', legend: { text: '2nd' }, action: 'second' },
  sin: { id: 'sin', tone: 'membrane', legend: { text: 'sin' }, insert: 'sin(', fn: true },
  cos: { id: 'cos', tone: 'membrane', legend: { text: 'cos' }, insert: 'cos(', fn: true },
  tan: { id: 'tan', tone: 'membrane', legend: { text: 'tan' }, insert: 'tan(', fn: true },
  asin: { id: 'asin', tone: 'membrane', legend: { text: 'sin', sup: `${MINUS}1` }, insert: 'asin(', fn: true },
  acos: { id: 'acos', tone: 'membrane', legend: { text: 'cos', sup: `${MINUS}1` }, insert: 'acos(', fn: true },
  atan: { id: 'atan', tone: 'membrane', legend: { text: 'tan', sup: `${MINUS}1` }, insert: 'atan(', fn: true },
  ln: { id: 'ln', tone: 'membrane', legend: { text: 'ln' }, insert: 'ln(', fn: true },
  log: { id: 'log', tone: 'membrane', legend: { text: 'log' }, insert: 'log(', fn: true },
  sqrt: { id: 'sqrt', tone: 'membrane', legend: { glyph: 'sqrt' }, insert: 'sqrt(', fn: true },
  pow: { id: 'pow', tone: 'membrane', legend: { text: 'x', sup: 'y' }, insert: '^', fn: true },
  pi: { id: 'pi', tone: 'membrane', legend: { glyph: 'pi' }, insert: 'pi', fn: true },
  e: { id: 'e', tone: 'membrane', legend: { text: 'e' }, insert: 'e', fn: true },
  open: { id: 'open', tone: 'membrane', legend: { text: '(' }, insert: '(', fn: true },
  close: { id: 'close', tone: 'membrane', legend: { text: ')' }, insert: ')', fn: true },
  fact: { id: 'fact', tone: 'membrane', legend: { text: 'n!' }, insert: '!', fn: true },
  clear: { id: 'clear', tone: 'membrane', legend: { text: 'AC' }, action: 'clear', strong: true },
  back: { id: 'back', tone: 'membrane', legend: { glyph: 'back' }, action: 'back', strong: true },
  percent: { id: 'percent', tone: 'op', legend: { text: '%' }, insert: '%' },
  divide: { id: 'divide', tone: 'op', legend: { text: '÷' }, insert: '/' },
  multiply: { id: 'multiply', tone: 'op', legend: { text: '×' }, insert: '*' },
  minus: { id: 'minus', tone: 'op', legend: { text: MINUS }, insert: '-' },
  plus: { id: 'plus', tone: 'op', legend: { text: '+' }, insert: '+' },
  point: { id: 'point', tone: 'digit', legend: { text: '.' }, insert: '.' },
  equals: { id: 'equals', tone: 'signal', legend: { text: '=' }, action: 'equals' },
  k0: digit(0),
  k1: digit(1),
  k2: digit(2),
  k3: digit(3),
  k4: digit(4),
  k5: digit(5),
  k6: digit(6),
  k7: digit(7),
  k8: digit(8),
  k9: digit(9),
};

export type KeyMatrix = readonly (readonly KeyId[])[];

/** The functions from 720px: 3 by 5. */
export const FN_WIDE: KeyMatrix = [
  ['sin', 'cos', 'tan'],
  ['asin', 'acos', 'atan'],
  ['ln', 'log', 'sqrt'],
  ['pow', 'pi', 'e'],
  ['open', 'close', 'fact'],
];

/** The functions below 720px: 6 by 2, with the `2nd` layer. */
export const FN_NARROW: KeyMatrix = [
  ['second', 'sin', 'cos', 'tan', 'ln', 'log'],
  ['sqrt', 'pow', 'open', 'close', 'pi', 'e'],
];

/** The main block at every width: 4 by 5, `0` two cells wide. */
export const MAIN: KeyMatrix = [
  ['clear', 'back', 'percent', 'divide'],
  ['k7', 'k8', 'k9', 'multiply'],
  ['k4', 'k5', 'k6', 'minus'],
  ['k1', 'k2', 'k3', 'plus'],
  ['k0', 'k0', 'point', 'equals'],
];

/** Every key in the function toolbar, in DOM order (the wide matrix, then the narrow-only `2nd`). */
export const FN_KEYS: readonly KeyId[] = ['second', ...FN_WIDE.flat()];
/** Every key in the main toolbar, in DOM order. */
export const MAIN_KEYS: readonly KeyId[] = [...new Set(MAIN.flat())];

/** With `2nd` on (below 720px), these four keys become their second function. */
export const SECOND_LAYER: Partial<Record<KeyId, KeyId>> = {
  sin: 'asin',
  cos: 'acos',
  tan: 'atan',
  sqrt: 'fact',
};

/** The breakpoint where the functions go from 6 by 2 to 3 by 5 (spec 5.3). */
export const WIDE_KEYS_QUERY = '(min-width: 720px)';

/** A matrix as `grid-template-areas`: each key's id is its area, so CSS places it from the same table. */
export function gridAreas(matrix: KeyMatrix): string {
  return matrix.map((row) => `"${row.join(' ')}"`).join(' ');
}

/** The row each key sits on in a matrix (for the arrival stagger). */
export function rowOf(matrix: KeyMatrix, id: KeyId): number {
  return matrix.findIndex((row) => row.includes(id));
}

/**
 * Where an arrow, Home or End moves focus in a toolbar's matrix (the WAI-ARIA toolbar pattern, in two dimensions):
 * Left and Right along the row (a key two cells wide is one stop), Up and Down along the column, Home and End to the
 * row's ends, Ctrl+Home and Ctrl+End to the block's first and last key. Null when the key is not the toolbar's or the
 * move would leave the block. The keypad is left to right in every language, so there is no right-to-left swap.
 */
export function keyMove(matrix: KeyMatrix, from: KeyId, key: string, ctrl = false): KeyId | null {
  const r = matrix.findIndex((row) => row.includes(from));
  if (r < 0) return null;
  const row = matrix[r]!;
  const first = row.indexOf(from);
  const last = row.lastIndexOf(from);
  switch (key) {
    case 'ArrowRight':
      return row[last + 1] ?? null;
    case 'ArrowLeft':
      return first > 0 ? row[first - 1]! : null;
    case 'ArrowDown':
      return matrix[r + 1]?.[first] ?? null;
    case 'ArrowUp':
      return r > 0 ? (matrix[r - 1]?.[first] ?? null) : null;
    case 'Home':
      return ctrl ? matrix[0]![0]! : row[0]!;
    case 'End': {
      if (ctrl) {
        const end = matrix[matrix.length - 1]!;
        return end[end.length - 1]!;
      }
      return row[row.length - 1]!;
    }
    default:
      return null;
  }
}

/**
 * The on-screen key a typed character presses (the keystroke echo, spec 6.4): digits, the point, the operators, the
 * brackets and the keys that act (Enter is `=`, Backspace is `⌫`, Escape is AC). Letters are left alone: an `e` in a
 * worded question is not Euler's number.
 */
export function keyForInput(key: string): KeyId | null {
  if (/^[0-9]$/.test(key)) return `k${key}` as KeyId;
  switch (key) {
    case '.':
      return 'point';
    case '+':
      return 'plus';
    case '-':
    case MINUS:
      return 'minus';
    case '*':
    case '×':
      return 'multiply';
    case '/':
    case '÷':
      return 'divide';
    case '%':
      return 'percent';
    case '^':
      return 'pow';
    case '(':
      return 'open';
    case ')':
      return 'close';
    case '!':
      return 'fact';
    case 'Enter':
      return 'equals';
    case 'Backspace':
      return 'back';
    case 'Escape':
      return 'clear';
    default:
      return null;
  }
}
