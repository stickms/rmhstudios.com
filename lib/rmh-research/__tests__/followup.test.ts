/**
 * F6, later papers that use a limitation's words: the matcher run on the real citers of Taheri et al. 2004
 * (W2130357926), read from OpenAlex on 13 Dec 2026 and kept as stems only (fixtures/cosci/oa-citers-taheri-stems.json).
 * The sentences are the paper's own stated limitations.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { citerText, contentWords, type CiterText, FOLLOWUP_MATCHES, matchFollowups } from '../cosci/followup';

const fixture = JSON.parse(readFileSync(join(__dirname, 'fixtures/cosci/oa-citers-taheri-stems.json'), 'utf8')) as {
  readOn: string;
  seed: string;
  citers: CiterText[];
};
const citers = fixture.citers;

const MISCLASSIFICATION =
  'While these data are more comprehensive than previous studies on this topic, some misclassification error may exist because of intra-person variability or limitations of polysomnographic measurement.';
const STABILITY =
  'Little is known about the stability of self-reported sleep duration and polysomnographic measures of sleep duration over time.';
const APPETITE =
  'Measures of appetite were not included in the Wisconsin Sleep Cohort Study overnight protocol; therefore, a direct examination of the relationship between the observed hormone changes with sleep duration and alterations in appetite was not possible.';
const FOOD =
  'Future studies need to examine the effect of regular short sleeping hours on appetite, food intake, and obesity.';

describe('contentWords', () => {
  it('keeps subject words and drops function, academic and everyday words', () => {
    const words = contentWords('Little is known about the stability of self-reported appetite over time.').map(([, w]) => w);
    expect(words).toContain('appetite');
    for (const w of ['little', 'known', 'time', 'about', 'the']) expect(words).not.toContain(w);
  });

  it('gives each stem once, with the first surface form', () => {
    const words = contentWords('Hormones and hormone levels').filter(([s]) => s.startsWith('hormon'));
    expect(words).toHaveLength(1);
    expect(words[0]![1]).toBe('hormones');
  });

  it('skips words outside the Latin script', () => {
    expect(contentWords('النوم sleep')).toEqual([[expect.any(String), 'sleep']]);
  });
});

describe('citerText', () => {
  it('says whether an abstract was read', () => {
    const row = { id: 'W1', title: 'Sleep and appetite', year: 2010, citedBy: 3 };
    expect(citerText(row, ['ghrelin'], null).from).toBe('title-keywords');
    expect(citerText(row, [], 'Leptin falls.').from).toBe('abstract');
  });
});

describe('matchFollowups on the real citers', () => {
  it('reads all 100 citers', () => {
    expect(citers).toHaveLength(100);
  });

  it('matches the appetite limitation to W2118088202 on appetite and hormone', () => {
    const [matches] = matchFollowups([APPETITE], citers);
    const hit = matches!.find((m) => m.work.id === 'W2118088202');
    expect(hit?.words).toEqual(expect.arrayContaining(['appetite', 'hormone']));
  });

  it('matches the food intake limitation to W2118088202 first', () => {
    const [matches] = matchFollowups([FOOD], citers);
    expect(matches![0]!.work.id).toBe('W2118088202');
    expect(matches![0]!.words).toEqual(expect.arrayContaining(['appetite', 'food', 'intake']));
  });

  it('returns none for the misclassification limitation', () => {
    expect(matchFollowups([MISCLASSIFICATION], citers)).toEqual([[]]);
  });

  it('returns none for the self-reported stability limitation, now that "time" is a function word', () => {
    expect(matchFollowups([STABILITY], citers)).toEqual([[]]);
  });

  it('never shows a seed-topic word', () => {
    const all = matchFollowups([MISCLASSIFICATION, STABILITY, APPETITE, FOOD], citers).flat();
    for (const m of all) for (const w of m.words) expect(['sleep', 'duration', 'obesity']).not.toContain(w);
    expect(all.every((m) => m.words.length >= 2)).toBe(true);
  });

  it('caps each answer and orders it the same way twice', () => {
    const a = matchFollowups([APPETITE, FOOD], citers);
    const b = matchFollowups([APPETITE, FOOD], [...citers].reverse());
    expect(a).toEqual(b);
    for (const list of a) expect(list.length).toBeLessThanOrEqual(FOLLOWUP_MATCHES);
  });

  it('returns nothing when there are no citers', () => {
    expect(matchFollowups([FOOD], [])).toEqual([[]]);
  });
});
