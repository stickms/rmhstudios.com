/**
 * What draws a PDF's page: a list of operators, each after what it works on. Each is kept with its place in the bytes,
 * so that one can be changed and the rest of the page left exactly as it was.
 */
export type Operand =
  | { kind: 'number'; value: number }
  | { kind: 'name'; value: string }
  | { kind: 'string'; bytes: Uint8Array }
  | { kind: 'array'; items: readonly Operand[] }
  /** A dictionary, as written. */
  | { kind: 'dict'; start: number; end: number; entries: ReadonlyMap<string, Operand> }
  | { kind: 'other' };

export interface Operator {
  /** `Tj`, `cm`, `Do`. A picture written into the page (`BI … ID … EI`) is one operator, `BI`. */
  name: string;
  operands: readonly Operand[];
  /** Where the first operand starts, and where the operator ends. */
  start: number;
  end: number;
}

const SPACE = new Set([0, 9, 10, 12, 13, 32]);
const DELIMITER = new Set(Array.from('()<>[]{}/%', (c) => c.charCodeAt(0)));
const ESCAPES: Readonly<Record<number, number>> = { 110: 10, 114: 13, 116: 9, 98: 8, 102: 12 };
const isOctal = (c: number | undefined) => c !== undefined && c >= 48 && c <= 55;
const hexValue = (c: number) => (c >= 48 && c <= 57 ? c - 48 : c >= 65 && c <= 70 ? c - 55 : c >= 97 && c <= 102 ? c - 87 : -1);

/** Arrays in arrays deeper than this are damage. */
const DEEPEST = 32;

class Reader {
  at = 0;
  constructor(readonly b: Uint8Array) {}

  skipSpace(): void {
    for (;;) {
      while (this.at < this.b.length && SPACE.has(this.b[this.at]!)) this.at++;
      if (this.b[this.at] !== 37) return;
      while (this.at < this.b.length && this.b[this.at] !== 10 && this.b[this.at] !== 13) this.at++;
    }
  }

  word(): string {
    const from = this.at;
    while (this.at < this.b.length && !SPACE.has(this.b[this.at]!) && !DELIMITER.has(this.b[this.at]!)) this.at++;
    return String.fromCharCode(...this.b.subarray(from, this.at));
  }

  private literal(): Uint8Array {
    const { b } = this;
    const out: number[] = [];
    let open = 1;
    this.at++;
    while (this.at < b.length) {
      const c = b[this.at++]!;
      if (c === 41 && --open === 0) break;
      if (c === 40) open++;
      if (c !== 92) {
        out.push(c);
        continue;
      }
      const next = b[this.at++];
      if (next === undefined) break;
      if (isOctal(next)) {
        let n = next - 48;
        for (let k = 0; k < 2 && isOctal(b[this.at]); k++) n = n * 8 + b[this.at++]! - 48;
        out.push(n & 255);
      } else if (next === 13) {
        if (b[this.at] === 10) this.at++;
      } else if (next !== 10) out.push(ESCAPES[next] ?? next);
    }
    return Uint8Array.from(out);
  }

  private hex(): Uint8Array {
    const digits: number[] = [];
    this.at++;
    while (this.at < this.b.length) {
      const c = this.b[this.at++]!;
      if (c === 62) break;
      const v = hexValue(c);
      if (v >= 0) digits.push(v);
    }
    const out = new Uint8Array(Math.ceil(digits.length / 2));
    digits.forEach((v, i) => (out[i >> 1]! |= i % 2 ? v : v << 4));
    return out;
  }

  /** Dictionary entries up to `end`: `>>`, or `ID` for a picture's. */
  entries(end: '>>' | 'ID', depth: number): Map<string, Operand> {
    const out = new Map<string, Operand>();
    for (;;) {
      this.skipSpace();
      const c = this.b[this.at];
      if (c === undefined) return out;
      if (end === '>>' && c === 62) {
        this.at += 2;
        return out;
      }
      const key = this.value(depth + 1);
      if (typeof key === 'string') {
        if (end === 'ID' && key === 'ID') return out;
        continue;
      }
      this.skipSpace();
      if (end === '>>' && this.b[this.at] === 62) continue;
      const value = this.value(depth + 1);
      if (key.kind === 'name' && typeof value !== 'string') out.set(key.value, value);
    }
  }

  /** The value here, or the operator's name when it is one. */
  value(depth = 0): Operand | string {
    const { b } = this;
    const c = b[this.at]!;
    if (c === 47) {
      this.at++;
      return { kind: 'name', value: this.word().replace(/#([\da-f]{2})/gi, (_, h: string) => String.fromCharCode(parseInt(h, 16))) };
    }
    if (c === 40) return { kind: 'string', bytes: this.literal() };
    if (c === 60 && b[this.at + 1] === 60) {
      const start = this.at;
      this.at += 2;
      const entries = this.entries('>>', depth);
      return { kind: 'dict', start, end: this.at, entries };
    }
    if (c === 60) return { kind: 'string', bytes: this.hex() };
    if (c === 91 && depth < DEEPEST) {
      const items: Operand[] = [];
      this.at++;
      for (;;) {
        this.skipSpace();
        if (this.at >= b.length) break;
        if (b[this.at] === 93) {
          this.at++;
          break;
        }
        const item = this.value(depth + 1);
        if (typeof item !== 'string') items.push(item);
      }
      return { kind: 'array', items };
    }
    if (DELIMITER.has(c)) {
      this.at++;
      return { kind: 'other' };
    }
    const word = this.word();
    // "--5" and "5-3" are both seen in the wild. Readers take the first number in them.
    const number = /^[+-]*(\d+\.?\d*|\.\d+)/.exec(word);
    if (number) return { kind: 'number', value: (word.startsWith('-') ? -1 : 1) * Number(number[1]) };
    if (/^[+-.]+$/.test(word)) return { kind: 'number', value: 0 };
    return word === 'true' || word === 'false' || word === 'null' ? { kind: 'other' } : word;
  }

  /** Past the data of a picture in the page, and the `EI` after it, which its bytes may also hold. */
  skipPicture(): void {
    const { b } = this;
    for (let i = this.at + 1; i < b.length - 1; i++) {
      if (b[i] !== 69 || b[i + 1] !== 73 || !SPACE.has(b[i - 1]!)) continue;
      const after = b.subarray(i + 2, i + 18);
      if (after.length && !SPACE.has(after[0]!)) continue;
      if (!after.every((c) => SPACE.has(c) || (c >= 32 && c < 127))) continue;
      this.at = i + 2;
      return;
    }
    this.at = b.length;
  }
}

export function readOperators(bytes: Uint8Array): Operator[] {
  const reader = new Reader(bytes);
  const out: Operator[] = [];
  let operands: Operand[] = [];
  let start = -1;
  for (;;) {
    reader.skipSpace();
    if (reader.at >= bytes.length) return out;
    if (start < 0) start = reader.at;
    const value = reader.value();
    if (typeof value !== 'string') {
      operands.push(value);
      continue;
    }
    if (value === 'BI') {
      const from = reader.at;
      const entries = reader.entries('ID', 0);
      operands = [{ kind: 'dict', start: from, end: reader.at, entries }];
      reader.skipPicture();
    }
    out.push({ name: value, operands, start, end: reader.at });
    operands = [];
    start = -1;
  }
}

/** Numbers as PDF takes them, with no exponent, to a ten thousandth of a point. */
export const num = (n: number): string => (Number.isFinite(n) ? String(Number(n.toFixed(4))) : '0');
export const hexString = (bytes: Uint8Array): string => `<${Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('')}>`;
/** A name with the characters PDF does not allow in one written as their codes. */
export const nameToken = (name: string): string => `/${name.replace(/[^\w.:+-]/g, (c) => `#${(c.charCodeAt(0) & 255).toString(16).padStart(2, '0')}`)}`;
