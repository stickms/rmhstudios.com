import { describe, expect, it } from 'vitest';
import { locateQuote, quoteKey, reanchor, textQuote } from '../passages/anchor';

/** Finding a quote in a page's text again (PR3, F1 and F2). */
describe('anchor', () => {
  it('finds a quote across whitespace, soft hyphens and accents', () => {
    const hay = 'The café re­sults were   clear and the effect was large.';
    const at = locateQuote(hay, 'cafe results were clear');
    expect(at).not.toBeNull();
    expect(quoteKey(hay.slice(...at!))).toBe(quoteKey('cafe results were clear'));
  });

  it('takes the occurrence nearest the hint', () => {
    const hay = 'sleep matters. Later on, sleep matters again.';
    expect(locateQuote(hay, 'sleep matters', 30)).toEqual([25, 38]);
    expect(locateQuote(hay, 'sleep matters', 0)).toEqual([0, 13]);
  });

  it('breaks a tie by the text around the quote', () => {
    const hay = 'first: the rate rose. second: the rate rose.';
    const q = textQuote(hay, 30, 43);
    expect(q.exact).toBe('the rate rose');
    expect(reanchor(hay, { exact: q.exact, prefix: q.prefix, suffix: q.suffix })).toEqual([30, 43]);
  });

  it('returns null when the quote is not there', () => {
    expect(locateQuote('nothing to see', 'something else')).toBeNull();
    expect(reanchor('nothing to see', { exact: 'gone', prefix: '', suffix: '' })).toBeNull();
  });

  it('ignores hyphens on both sides', () => {
    expect(quoteKey('neuro-technology')).toBe(quoteKey('neurotechnology'));
    expect(quoteKey('well‐known')).toBe('wellknown');
  });
});
