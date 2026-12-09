import { describe, expect, it } from 'vitest';
import { typeset, type MathNode } from '@/lib/rmhcalculator/typeset';

// The two invisible operators, spelled out so the source shows them.
const APPLY = String.fromCharCode(0x2061);
const INV = String.fromCharCode(0x2062);

/** The tree as compact text, so a case reads as the markup it becomes. */
function show(n: MathNode | null): string | null {
  if (n === null) return null;
  switch (n.t) {
    case 'mn':
    case 'mi':
    case 'mo':
      return `${n.t}(${n.v})`;
    case 'mrow':
      return `[${n.c.map(show).join(' ')}]`;
    case 'mfrac':
      return `frac(${show(n.n)}, ${show(n.d)})`;
    case 'msup':
      return `sup(${show(n.b)}, ${show(n.e)})`;
    case 'msqrt':
      return `sqrt(${show(n.c)})`;
  }
}

describe('typeset: what the keypad writes, as MathML', () => {
  it('sets numbers, names and the four operators in the order typed, with true minus and times signs', () => {
    expect(show(typeset('2 + 3 * x - 1'))).toBe('[mn(2) mo(+) [mn(3) mo(×) mi(x)] mo(−) mn(1)]');
  });

  it('sets pi as the letter and keeps e a name', () => {
    expect(show(typeset('2pi'))).toBe(`[mn(2) mo(${INV}) mi(π)]`);
    expect(show(typeset('e^x'))).toBe('sup(mi(e), mi(x))');
  });

  it('makes a fraction when both sides of / are single groups, dropping the brackets the bar replaces', () => {
    expect(show(typeset('1/x'))).toBe('frac(mn(1), mi(x))');
    expect(show(typeset('(x+1)/(x-1)'))).toBe('frac([mi(x) mo(+) mn(1)], [mi(x) mo(−) mn(1)])');
    expect(show(typeset('sqrt(144) / 4 + 6'))).toBe('[frac(sqrt(mn(144)), mn(4)) mo(+) mn(6)]');
  });

  it('keeps / as a sign when one side is not a single group', () => {
    expect(show(typeset('-x/2'))).toBe('[[mo(−) mi(x)] mo(/) mn(2)]');
  });

  it('sets powers right-associatively, the exponent without its brackets', () => {
    expect(show(typeset('2^3^2'))).toBe('sup(mn(2), sup(mn(3), mn(2)))');
    expect(show(typeset('e^(-x/4)'))).toBe('sup(mi(e), [[mo(−) mi(x)] mo(/) mn(4)])');
    expect(show(typeset('(x+1)^2'))).toBe('sup([mo(() [mi(x) mo(+) mn(1)] mo())], mn(2))');
  });

  it('sets the functions: names upright with function application, inverses as a -1 power, sqrt and abs', () => {
    expect(show(typeset('sin(x)'))).toBe(`[mi(sin) mo(${APPLY}) [mo(() mi(x) mo())]]`);
    expect(show(typeset('asin(1)'))).toBe(`[sup(mi(sin), [mo(−) mn(1)]) mo(${APPLY}) [mo(() mn(1) mo())]]`);
    expect(show(typeset('sqrt(2) * pi'))).toBe('[sqrt(mn(2)) mo(×) mi(π)]');
    expect(show(typeset('abs(-3)'))).toBe('[mo(|) [mo(−) mn(3)] mo(|)]');
  });

  it('sets factorial and percent as postfix signs', () => {
    expect(show(typeset('5!'))).toBe('[mn(5) mo(!)]');
    expect(show(typeset('50%'))).toBe('[mn(50) mo(%)]');
  });

  it('never evaluates or simplifies: 2+2 stays 2+2', () => {
    expect(show(typeset('2+2'))).toBe('[mn(2) mo(+) mn(2)]');
  });

  it('returns null on any doubt', () => {
    expect(typeset('')).toBeNull();
    expect(typeset('integrate x^2 dx from 0 to 3')).toBeNull(); // words
    expect(typeset('(1 + 2')).toBeNull(); // unbalanced
    expect(typeset('1 + 2)')).toBeNull();
    expect(typeset('x2')).toBeNull(); // a number after a name
    expect(typeset('2 = 2')).toBeNull(); // outside the grammar
    expect(typeset('1 +')).toBeNull();
    expect(typeset('1\n+ 2')).toBeNull(); // a second line
    expect(typeset('1+'.repeat(100) + '1')).toBeNull(); // over 200 characters
  });
});
