/**
 * typeset: an expression as the keypad writes it, turned into a MathML Core tree for `MathEcho` (spec
 * docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md section 5.6).
 *
 * A syntax-to-markup transform and nothing more: it never evaluates, simplifies or reorders, so what is typeset is what
 * was typed, drawn as mathematics. The grammar is the keypad's: numbers, single-letter names, `pi` and `e`, the
 * operators `+ - * / ^ ! %`, brackets, and the functions `sin cos tan asin acos atan ln log sqrt abs`. A `/` between
 * two single groups (a number, a name, a call, a bracketed group) becomes a fraction; `^` a superscript; `sqrt` a
 * radical; `abs` a pair of bars. On any doubt (a word, an unbalanced bracket, a character outside the grammar, more
 * than 200 characters) it returns null and the echo stays empty, because a wrong typesetting is worse than none.
 *
 * Pure and client-safe; tested by `__tests__/typeset.product.test.ts`.
 */

export type MathNode =
  | { t: 'mn'; v: string }
  | { t: 'mi'; v: string }
  | { t: 'mo'; v: string; fence?: boolean }
  | { t: 'mrow'; c: MathNode[] }
  | { t: 'mfrac'; n: MathNode; d: MathNode }
  | { t: 'msup'; b: MathNode; e: MathNode }
  | { t: 'msqrt'; c: MathNode };

export const TYPESET_MAX_LENGTH = 200;

const FUNCTIONS = new Set(['sin', 'cos', 'tan', 'asin', 'acos', 'atan', 'ln', 'log', 'sqrt', 'abs']);
const INVERSE: Record<string, string> = { asin: 'sin', acos: 'cos', atan: 'tan' };
const MINUS = String.fromCharCode(0x2212); // the minus sign, not the hyphen
const TIMES = String.fromCharCode(0x00d7);
const APPLY = String.fromCharCode(0x2061); // function application, invisible
const INVISIBLE_TIMES = String.fromCharCode(0x2062);

type Token =
  | { k: 'num'; v: string }
  | { k: 'name'; v: string }
  | { k: 'fn'; v: string }
  | { k: 'op'; v: string }
  | { k: '('; v: '(' }
  | { k: ')'; v: ')' };

/** Thrown inside the parser on any doubt; `typeset` turns it into null. */
class Doubt extends Error {}

function tokenize(src: string): Token[] {
  const out: Token[] = [];
  let i = 0;
  while (i < src.length) {
    const ch = src[i];
    if (ch === ' ' || ch === '\t') {
      i++;
      continue;
    }
    const num = /^(?:\d+(?:\.\d+)?|\.\d+)/.exec(src.slice(i));
    if (num) {
      out.push({ k: 'num', v: num[0] });
      i += num[0].length;
      continue;
    }
    const word = /^[A-Za-z]+/.exec(src.slice(i));
    if (word) {
      const w = word[0];
      if (FUNCTIONS.has(w)) out.push({ k: 'fn', v: w });
      else if (w === 'pi') out.push({ k: 'name', v: String.fromCharCode(0x03c0) });
      else if (w.length === 1) out.push({ k: 'name', v: w });
      else throw new Doubt(); // a word: a question in prose, not an expression
      i += w.length;
      continue;
    }
    if ('+-*/^!%'.includes(ch)) {
      out.push({ k: 'op', v: ch });
      i++;
      continue;
    }
    if (ch === '(' || ch === ')') {
      out.push(ch === '(' ? { k: '(', v: '(' } : { k: ')', v: ')' });
      i++;
      continue;
    }
    throw new Doubt();
  }
  return out;
}

/** A node that reads as one group (a fraction may take it whole): a leaf, a bracket, a call, bars, a power. */
function isSingle(n: MathNode): boolean {
  if (n.t !== 'mrow' || n.c.length <= 1 || isBracketed(n)) return true;
  const first = n.c[0];
  const second = n.c[1];
  const last = n.c[n.c.length - 1];
  if (second.t === 'mo' && second.v === APPLY) return true;
  if (first.t === 'mo' && first.v === '|' && last.t === 'mo' && last.v === '|') return true;
  if (n.c.length === 2 && last.t === 'mo' && (last.v === '!' || last.v === '%')) return isSingle(first);
  return false;
}
function isBracketed(n: MathNode): boolean {
  if (n.t !== 'mrow' || n.c.length < 3) return false;
  const first = n.c[0];
  const last = n.c[n.c.length - 1];
  return first.t === 'mo' && first.fence === true && first.v === '(' && last.t === 'mo' && last.v === ')';
}
/** A bracketed group's inside: a fraction bar or a superscript groups by itself, so the brackets go. */
function unbracket(n: MathNode): MathNode {
  if (n.t !== 'mrow' || !isBracketed(n)) return n;
  const inner = n.c.slice(1, -1);
  return inner.length === 1 ? inner[0] : { t: 'mrow', c: inner };
}
function row(c: MathNode[]): MathNode {
  return c.length === 1 ? c[0] : { t: 'mrow', c };
}

class Parser {
  private i = 0;
  constructor(private readonly toks: Token[]) {}

  parse(): MathNode {
    if (this.toks.length === 0) throw new Doubt();
    const n = this.sum();
    if (this.i !== this.toks.length) throw new Doubt();
    return n;
  }

  private peek(): Token | undefined {
    return this.toks[this.i];
  }
  private take(): Token {
    const t = this.toks[this.i++];
    if (!t) throw new Doubt();
    return t;
  }

  // sum := product (('+' | '-') product)*
  private sum(): MathNode {
    const parts: MathNode[] = [this.product()];
    for (let t = this.peek(); t?.k === 'op' && (t.v === '+' || t.v === '-'); t = this.peek()) {
      this.i++;
      parts.push({ t: 'mo', v: t.v === '-' ? MINUS : '+' }, this.product());
    }
    return row(parts);
  }

  // product := unary (('*' | '/' | juxtaposition) unary)*, with `a / b` set as a fraction when both are single groups
  private product(): MathNode {
    const parts: MathNode[] = [this.unary()];
    for (;;) {
      const t = this.peek();
      if (t?.k === 'op' && (t.v === '*' || t.v === '/')) {
        this.i++;
        const right = this.unary();
        const left = parts[parts.length - 1];
        if (t.v === '/' && isSingle(left) && isSingle(right)) {
          parts[parts.length - 1] = { t: 'mfrac', n: unbracket(left), d: unbracket(right) };
        } else {
          parts.push({ t: 'mo', v: t.v === '*' ? TIMES : '/' }, right);
        }
        continue;
      }
      // Juxtaposition (`2x`, `3(x+1)`, `2 sin(x)`): drawn side by side with an invisible times. A number after
      // anything (`x2`, `(1)2`) is not something the keypad writes, so it is a doubt.
      if (t && (t.k === 'name' || t.k === 'fn' || t.k === '(')) {
        parts.push({ t: 'mo', v: INVISIBLE_TIMES }, this.unary());
        continue;
      }
      if (t?.k === 'num') throw new Doubt();
      return row(parts);
    }
  }

  // unary := ('-' | '+') unary | power
  private unary(): MathNode {
    const t = this.peek();
    if (t?.k === 'op' && (t.v === '-' || t.v === '+')) {
      this.i++;
      return { t: 'mrow', c: [{ t: 'mo', v: t.v === '-' ? MINUS : '+' }, this.unary()] };
    }
    return this.power();
  }

  // power := postfix ('^' unary)?   (right-associative through unary -> power)
  private power(): MathNode {
    const base = this.postfix();
    const t = this.peek();
    if (t?.k === 'op' && t.v === '^') {
      this.i++;
      return { t: 'msup', b: base, e: unbracket(this.unary()) };
    }
    return base;
  }

  // postfix := primary ('!' | '%')*
  private postfix(): MathNode {
    let n = this.primary();
    for (let t = this.peek(); t?.k === 'op' && (t.v === '!' || t.v === '%'); t = this.peek()) {
      this.i++;
      n = { t: 'mrow', c: [n, { t: 'mo', v: t.v }] };
    }
    return n;
  }

  private group(): MathNode[] {
    if (this.take().k !== '(') throw new Doubt();
    const inner = this.sum();
    if (this.take().k !== ')') throw new Doubt();
    return [inner];
  }

  private primary(): MathNode {
    const t = this.take();
    if (t.k === 'num') return { t: 'mn', v: t.v };
    if (t.k === 'name') return { t: 'mi', v: t.v };
    if (t.k === '(') {
      this.i--;
      const [inner] = this.group();
      return { t: 'mrow', c: [{ t: 'mo', v: '(', fence: true }, inner, { t: 'mo', v: ')', fence: true }] };
    }
    if (t.k === 'fn') {
      const [inner] = this.group();
      if (t.v === 'sqrt') return { t: 'msqrt', c: inner };
      if (t.v === 'abs') {
        return { t: 'mrow', c: [{ t: 'mo', v: '|', fence: true }, inner, { t: 'mo', v: '|', fence: true }] };
      }
      const inverse = INVERSE[t.v];
      const name: MathNode = inverse
        ? {
            t: 'msup',
            b: { t: 'mi', v: inverse },
            e: {
              t: 'mrow',
              c: [
                { t: 'mo', v: MINUS },
                { t: 'mn', v: '1' },
              ],
            },
          }
        : { t: 'mi', v: t.v };
      return {
        t: 'mrow',
        c: [
          name,
          { t: 'mo', v: APPLY },
          { t: 'mrow', c: [{ t: 'mo', v: '(', fence: true }, inner, { t: 'mo', v: ')', fence: true }] },
        ],
      };
    }
    throw new Doubt();
  }
}

/** The expression as a MathML tree, or null when it is not one the keypad's grammar can set with confidence. */
export function typeset(src: string): MathNode | null {
  const s = src.trim();
  if (!s || s.length > TYPESET_MAX_LENGTH || s.includes('\n')) return null;
  try {
    return new Parser(tokenize(s)).parse();
  } catch (e) {
    if (e instanceof Doubt) return null;
    throw e;
  }
}
