/**
 * A small calculator with named values, evaluated line by line. A hand-written parser, never
 * `eval`: numbers, `+ - * / ^ %`, parentheses, functions and constants, `x = 5` to name a value,
 * `ans` for the line above and `20% of 150` for percentages.
 */

export type CalcError = 'syntax' | 'unknown-name' | 'divide-by-zero' | 'bad-argument' | 'not-finite';

export type LineResult =
  | { kind: 'blank' }
  | { kind: 'comment'; text: string }
  | { kind: 'value'; value: number; name?: string }
  | { kind: 'error'; error: CalcError; detail?: string };

type Token = { t: 'num'; v: number } | { t: 'id'; v: string } | { t: 'op'; v: string };

class CalcFailure extends Error {
  constructor(
    readonly error: CalcError,
    readonly detail?: string,
  ) {
    super(error);
  }
}

function tokenize(src: string): Token[] {
  const tokens: Token[] = [];
  let i = 0;
  while (i < src.length) {
    const c = src[i] as string;
    if (/\s/.test(c)) {
      i++;
    } else if (/[0-9.]/.test(c)) {
      const m = /^(?:\d[\d_]*\.?\d*|\.\d+)(?:e[-+]?\d+)?/i.exec(src.slice(i));
      if (!m) throw new CalcFailure('syntax');
      tokens.push({ t: 'num', v: Number(m[0].replace(/_/g, '')) });
      i += m[0].length;
    } else if (/[A-Za-z_π]/.test(c)) {
      const m = /^[A-Za-z_π][A-Za-z_0-9]*/.exec(src.slice(i)) as RegExpExecArray;
      tokens.push({ t: 'id', v: m[0].toLowerCase() });
      i += m[0].length;
    } else if ('+-*/^%(),=×÷'.includes(c)) {
      tokens.push({ t: 'op', v: c === '×' ? '*' : c === '÷' ? '/' : c });
      i++;
    } else {
      throw new CalcFailure('syntax', c);
    }
  }
  return tokens;
}

const CONSTANTS: Record<string, number> = { pi: Math.PI, π: Math.PI, e: Math.E, tau: Math.PI * 2 };

const FUNCTIONS: Record<string, { arity: number | 'any'; fn: (...a: number[]) => number }> = {
  sqrt: { arity: 1, fn: Math.sqrt },
  cbrt: { arity: 1, fn: Math.cbrt },
  abs: { arity: 1, fn: Math.abs },
  sin: { arity: 1, fn: Math.sin },
  cos: { arity: 1, fn: Math.cos },
  tan: { arity: 1, fn: Math.tan },
  asin: { arity: 1, fn: Math.asin },
  acos: { arity: 1, fn: Math.acos },
  atan: { arity: 1, fn: Math.atan },
  ln: { arity: 1, fn: Math.log },
  log: { arity: 1, fn: Math.log10 },
  log2: { arity: 1, fn: Math.log2 },
  exp: { arity: 1, fn: Math.exp },
  floor: { arity: 1, fn: Math.floor },
  ceil: { arity: 1, fn: Math.ceil },
  round: { arity: 'any', fn: (x, places = 0) => Math.round(x * 10 ** places) / 10 ** places },
  min: { arity: 'any', fn: Math.min },
  max: { arity: 'any', fn: Math.max },
  pow: { arity: 2, fn: Math.pow },
  mod: { arity: 2, fn: (a, b) => a % b },
};

class Parser {
  private pos = 0;
  constructor(
    private readonly tokens: Token[],
    private readonly vars: Map<string, number>,
  ) {}

  private peek(): Token | undefined {
    return this.tokens[this.pos];
  }
  private isOp(v: string): boolean {
    const t = this.peek();
    return t?.t === 'op' && t.v === v;
  }
  private take(): Token {
    const t = this.tokens[this.pos++];
    if (!t) throw new CalcFailure('syntax');
    return t;
  }

  parseAll(): number {
    const v = this.expr();
    if (this.pos < this.tokens.length) throw new CalcFailure('syntax');
    return v;
  }

  private expr(): number {
    let left = this.term();
    for (;;) {
      if (this.isOp('+')) {
        this.pos++;
        left += this.term();
      } else if (this.isOp('-')) {
        this.pos++;
        left -= this.term();
      } else return left;
    }
  }

  private term(): number {
    let left = this.unary();
    for (;;) {
      if (this.isOp('*')) {
        this.pos++;
        left *= this.unary();
      } else if (this.isOp('/')) {
        this.pos++;
        const right = this.unary();
        if (right === 0) throw new CalcFailure('divide-by-zero');
        left /= right;
      } else if (this.peek()?.t === 'id' && (this.peek() as { v: string }).v === 'of') {
        this.pos++;
        left *= this.unary();
      } else if (this.isOp('%') && this.nextStartsOperand()) {
        // `10 % 3` is a remainder when an operand follows; a trailing `%` is a percentage (handled in `postfix`).
        this.pos++;
        const right = this.unary();
        if (right === 0) throw new CalcFailure('divide-by-zero');
        left %= right;
      } else return left;
    }
  }

  private nextStartsOperand(): boolean {
    const t = this.tokens[this.pos + 1];
    if (!t) return false;
    if (t.t === 'num') return true;
    if (t.t === 'id') return t.v !== 'of';
    return t.v === '(' || t.v === '-';
  }

  private unary(): number {
    if (this.isOp('-')) {
      this.pos++;
      return -this.unary();
    }
    if (this.isOp('+')) {
      this.pos++;
      return this.unary();
    }
    return this.power();
  }

  private power(): number {
    const base = this.postfix();
    if (this.isOp('^')) {
      this.pos++;
      // Right-associative, and the exponent may carry its own sign.
      return base ** this.unary();
    }
    return base;
  }

  private postfix(): number {
    let v = this.primary();
    while (this.isOp('%') && !this.nextStartsOperand()) {
      this.pos++;
      v /= 100;
    }
    return v;
  }

  private primary(): number {
    const t = this.take();
    if (t.t === 'num') return t.v;
    if (t.t === 'op' && t.v === '(') {
      const v = this.expr();
      if (!this.isOp(')')) throw new CalcFailure('syntax');
      this.pos++;
      return v;
    }
    if (t.t === 'id') {
      if (this.isOp('(')) {
        const spec = Object.hasOwn(FUNCTIONS, t.v) ? FUNCTIONS[t.v] : undefined;
        if (!spec) throw new CalcFailure('unknown-name', t.v);
        this.pos++;
        const args: number[] = [];
        if (!this.isOp(')')) {
          args.push(this.expr());
          while (this.isOp(',')) {
            this.pos++;
            args.push(this.expr());
          }
        }
        if (!this.isOp(')')) throw new CalcFailure('syntax');
        this.pos++;
        if ((spec.arity !== 'any' && args.length !== spec.arity) || args.length === 0) throw new CalcFailure('bad-argument', t.v);
        return spec.fn(...args);
      }
      const value = this.vars.get(t.v) ?? (Object.hasOwn(CONSTANTS, t.v) ? CONSTANTS[t.v] : undefined);
      if (value === undefined) throw new CalcFailure('unknown-name', t.v);
      return value;
    }
    throw new CalcFailure('syntax');
  }
}

/** Evaluate each line in turn, sharing named values and `ans` between lines. */
export function evaluateLines(text: string): LineResult[] {
  const vars = new Map<string, number>();
  return text.split(/\r?\n/).map((raw): LineResult => {
    const line = raw.trim();
    if (line === '') return { kind: 'blank' };
    if (line.startsWith('#') || line.startsWith('//')) return { kind: 'comment', text: line.replace(/^(#|\/\/)\s*/, '') };
    try {
      const tokens = tokenize(line);
      let name: string | undefined;
      let body = tokens;
      const first = tokens[0];
      const second = tokens[1];
      if (first?.t === 'id' && second?.t === 'op' && second.v === '=') {
        if (Object.hasOwn(CONSTANTS, first.v) || Object.hasOwn(FUNCTIONS, first.v) || first.v === 'ans' || first.v === 'of') throw new CalcFailure('syntax', first.v);
        name = first.v;
        body = tokens.slice(2);
      }
      const value = new Parser(body, vars).parseAll();
      if (!Number.isFinite(value)) throw new CalcFailure('not-finite');
      vars.set('ans', value);
      if (name) vars.set(name, value);
      return { kind: 'value', value, ...(name ? { name } : {}) };
    } catch (err) {
      if (err instanceof CalcFailure) return { kind: 'error', error: err.error, ...(err.detail ? { detail: err.detail } : {}) };
      throw err;
    }
  });
}

/** Ten significant digits, no trailing noise (0.1 + 0.2 is 0.3). */
export function formatResult(value: number, locale = 'en'): string {
  return new Intl.NumberFormat(locale, { maximumSignificantDigits: 10, useGrouping: true }).format(Number(value.toPrecision(12)));
}
