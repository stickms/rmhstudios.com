import { describe, expect, it } from 'vitest';
import { compileRegex, findMatches } from '@/lib/toolbox/regex';
import { explainRegex } from '@/lib/toolbox/regex-explain';
import {
  BLOCKS,
  RECIPES,
  exportPattern,
  insertAt,
  needsUnicodeFlag,
  suggestFromExamples,
} from '@/lib/toolbox/regex-build';
import { REGEX_AI_LIMITS, RegexAiAnswerError, parseRegexAiAnswer } from '@/lib/toolbox/regex-ai';

describe('explainRegex', () => {
  it('reads a dated pattern piece by piece', () => {
    const rows = explainRegex('^(?<year>\\d{4})-\\d+$');
    expect(rows.map((r) => [r.kind, r.token, r.depth])).toEqual([
      ['start', '^', 0],
      ['named-group', '(?<year>', 0],
      ['digit', '\\d', 1],
      ['exactly', '{4}', 1],
      ['literal', '-', 0],
      ['digit', '\\d', 0],
      ['one-or-more', '+', 0],
      ['end', '$', 0],
    ]);
    expect(rows[1]).toMatchObject({ arg: 'year', index: 1 });
    expect(rows[3]).toMatchObject({ min: 4 });
  });

  it('quantifies only the last character of a literal run', () => {
    const rows = explainRegex('abc+');
    expect(rows.map((r) => [r.kind, r.token])).toEqual([
      ['literal', 'ab'],
      ['literal', 'c'],
      ['one-or-more', '+'],
    ]);
  });

  it('handles sets, lazy quantifiers, ranges and lookarounds', () => {
    const rows = explainRegex('[^a-z]{2,5}?(?=x)(?:y)|\\bz\\b');
    expect(rows.map((r) => r.kind)).toEqual([
      'not-set',
      'between',
      'lookahead',
      'literal',
      'non-capturing',
      'literal',
      'or',
      'word-boundary',
      'literal',
      'word-boundary',
    ]);
    expect(rows[1]).toMatchObject({ min: 2, max: 5, lazy: true });
    expect(rows[0]).toMatchObject({ arg: 'a-z' });
  });

  it('treats a lone brace as a literal and survives a broken pattern', () => {
    expect(explainRegex('a{b').map((r) => r.kind)).toEqual(['literal']);
    expect(() => explainRegex('[abc')).not.toThrow();
    expect(() => explainRegex('(\\')).not.toThrow();
  });
});

describe('recipes and blocks', () => {
  it('every recipe compiles and matches its own sample', () => {
    for (const recipe of RECIPES) {
      const compiled = compileRegex(recipe.pattern, recipe.flags);
      expect(compiled.ok, recipe.id).toBe(true);
      if (compiled.ok) expect(findMatches(compiled.regex, recipe.sample).matches.length, recipe.id).toBeGreaterThan(0);
    }
  });

  it('every block is balanced, so inserting it keeps a pattern valid when completed', () => {
    for (const block of BLOCKS) expect(block.cursorBack).toBeLessThanOrEqual(block.snippet.length);
  });

  it('inserts at the cursor and replaces a selection', () => {
    expect(insertAt('ab', 1, 1, '\\d')).toEqual({ text: 'a\\db', cursor: 3 });
    expect(insertAt('abc', 1, 2, '()', 1)).toEqual({ text: 'a()c', cursor: 2 });
    expect(insertAt('x', 99, 99, '+')).toEqual({ text: 'x+', cursor: 2 });
  });
});

describe('suggestFromExamples', () => {
  const matchesAll = (pattern: string, flags: string, samples: string[]) => {
    const c = compileRegex(pattern, flags);
    expect(c.ok).toBe(true);
    if (c.ok) for (const s of samples) expect(c.regex.test(s), `${pattern} vs ${s}`).toBe(true);
  };

  it('generalises one example to exact counts', () => {
    expect(suggestFromExamples('555-1234')).toBe('^\\d{3}-\\d{4}$');
  });

  it('turns differing lengths into a range, and keeps case sets', () => {
    const input = 'ab-12\nabcd-345';
    const pattern = suggestFromExamples(input) as string;
    expect(pattern).toBe('^[a-z]{2,4}-\\d{2,3}$');
    matchesAll(pattern, '', input.split('\n'));
  });

  it('gives up when the examples have different shapes, or none', () => {
    expect(suggestFromExamples('a-1\nb_2')).toBeNull();
    expect(suggestFromExamples('abc\nabc def')).toBeNull();
    expect(suggestFromExamples('  \n ')).toBeNull();
  });

  it('escapes special characters and flags unicode classes', () => {
    const pattern = suggestFromExamples('é.x') as string;
    expect(needsUnicodeFlag(pattern)).toBe(true);
    matchesAll(pattern, 'u', ['é.x']);
  });
});

describe('exportPattern', () => {
  it('writes a JavaScript literal, escaping slashes outside sets', () => {
    expect(exportPattern('a/b[/]', 'ig', 'js-literal')).toBe('/a\\/b[/]/gi');
    expect(exportPattern('', '', 'js-literal')).toBe('/(?:)/');
  });

  it('writes a constructor call', () => {
    expect(exportPattern('\\d+"', 'gi', 'js-constructor')).toBe('new RegExp("\\\\d+\\"", "gi")');
    expect(exportPattern('x', '', 'js-constructor')).toBe('new RegExp("x")');
  });

  it('writes Python, with named groups and flags translated', () => {
    expect(exportPattern('(?<y>\\d+)\\k<y>', 'gim', 'python')).toBe(
      're.compile(r"(?P<y>\\d+)(?P=y)", re.IGNORECASE | re.MULTILINE)',
    );
    expect(exportPattern('say "hi"', '', 'python')).toBe("re.compile(r'say \"hi\"')");
  });
});

describe('parseRegexAiAnswer', () => {
  it('accepts a good answer and tidies it', () => {
    expect(parseRegexAiAnswer({ pattern: '\\d{3}', flags: 'gg i x', explanation: ' Three digits. ' })).toEqual({
      pattern: '\\d{3}',
      flags: 'gi',
      explanation: 'Three digits.',
    });
  });

  it('unwraps a literal and merges its flags', () => {
    expect(parseRegexAiAnswer({ pattern: '/ab+/i', flags: 'g' })).toMatchObject({ pattern: 'ab+', flags: 'gi' });
  });

  it('rejects empty, uncompilable and oversized patterns', () => {
    for (const bad of [{}, { pattern: '  ' }, { pattern: '(' }, { pattern: 'a'.repeat(REGEX_AI_LIMITS.pattern + 1) }]) {
      expect(() => parseRegexAiAnswer(bad)).toThrow(RegexAiAnswerError);
    }
    expect(() => parseRegexAiAnswer(null)).toThrow(RegexAiAnswerError);
  });
});
