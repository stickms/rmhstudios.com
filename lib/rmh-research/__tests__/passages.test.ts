import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { findPassages, markAbstract, pageText, quoteKey, type PageItem, type Passage } from '../passages';
import { CAP_ELIGIBLE } from '../passages/rank';
import { splitSentences } from '../passages/sentences';
import { cueOf } from '../passages/cues';

/**
 * The passages engine (PR3, F1) on three real papers, all CC BY 4.0 (fixtures/passages/CREDITS.md): a law essay and an
 * arts essay as pdf.js read them, and a medicine paper's text laid out as synthetic pages.
 */
const FIX = join(__dirname, 'fixtures', 'passages');
const load = (name: string): PageItem[][] => JSON.parse(readFileSync(join(FIX, `${name}.json`), 'utf8'));
const law = load('law');
const arts = load('arts');
const medicine = load('medicine');
const reports = { law: findPassages(law, 'passages'), arts: findPassages(arts, 'passages'), medicine: findPassages(medicine, 'passages') };
const pagesOf = { law, arts, medicine };

/** The raw text a passage points at, across pages if it ever spans them. */
function rawOf(pages: PageItem[][], p: Passage): string {
  if (p.page === p.endPage) return pageText(pages[p.page - 1]!).slice(p.start, p.end);
  let s = pageText(pages[p.page - 1]!).slice(p.start);
  for (let n = p.page + 1; n < p.endPage; n++) s += pageText(pages[n - 1]!);
  return s + pageText(pages[p.endPage - 1]!).slice(0, p.end);
}

/** A synthetic page set: each string is one line, ten lines a paragraph, forty lines a page. */
function synthetic(lines: string[]): PageItem[][] {
  const pages: PageItem[][] = [[]];
  let y = 760;
  lines.forEach((s, i) => {
    if (i > 0 && i % 40 === 0) {
      pages.push([]);
      y = 760;
    }
    if (i % 10 === 0) y -= 14;
    pages[pages.length - 1]!.push({ s: `${s} `, x: 72, y, w: s.length * 5, h: 10, f: 'body', eol: true });
    y -= 12;
  });
  return pages;
}

describe('passages: the honesty invariant', () => {
  for (const name of ['law', 'arts', 'medicine'] as const) {
    it(`every passage on the ${name} fixture is the page's own words, at the offsets it gives`, () => {
      const r = reports[name];
      expect(r.status).toBe('ok');
      const all = [...r.key, ...r.limitations];
      expect(all.length).toBeGreaterThan(0);
      for (const p of all) expect(quoteKey(p.text), p.text).toBe(quoteKey(rawOf(pagesOf[name], p)));
    });
  }
});

describe('passages: what is chosen', () => {
  it('returns key passages in document order, between 4 and 10 of them', () => {
    for (const r of Object.values(reports)) {
      expect(r.key.length).toBeGreaterThanOrEqual(4);
      expect(r.key.length).toBeLessThanOrEqual(10);
      const order = r.key.map((p) => p.page * 1e6 + p.start);
      expect(order).toEqual([...order].sort((a, b) => a - b));
    }
  });

  it('keeps "et al.", "Fig. 2", "J. Smith", "3.5" and "2.1" inside one sentence', () => {
    const text =
      'Smith et al. reported this in Fig. 2 of their paper. J. Smith measured 3.5 units in section 2.1 of the report. A third sentence follows.';
    expect(splitSentences(text).map(([a, b]) => text.slice(a, b))).toEqual([
      'Smith et al. reported this in Fig. 2 of their paper.',
      'J. Smith measured 3.5 units in section 2.1 of the report.',
      'A third sentence follows.',
    ]);
  });

  it('never offers a caption, a numeric row, or a sentence with an e-mail address or URL', () => {
    const filler = Array.from({ length: 24 }, (_, i) => `Paragraph sentence ${i} describes the river delta and its seasonal sediment movement in some detail.`);
    const bad = [
      'Figure 3. A block diagram of the network with its generator and discriminator shown side by side here.',
      '12.5 13.7 14.2 15.9 16.1 17.3 18.8 19.0 20.4 21.6 22.2 23.9 24.1 and 25.5 in total.',
      'Write to the corresponding author at author@example.org for the data used in this whole study.',
      'The full data set can be downloaded from https://example.org/data for anyone who wishes to check it.',
    ];
    const r = findPassages(synthetic([...filler.slice(0, 10), ...bad, ...filler.slice(10)]), 'passages');
    expect(r.status).toBe('ok');
    for (const p of r.key) for (const b of bad) expect(p.text).not.toBe(b);
  });

  it('drops running heads and cuts the text after the references', () => {
    const r = reports.law;
    for (const p of r.key) expect(p.text).not.toMatch(/Life Sciences, Society and Policy \(2017\)/);
    // the last fixture page is the endnotes: nothing is taken from it
    for (const p of [...r.key, ...r.limitations]) expect(p.page).toBeLessThan(law.length);
    expect(r.headings.at(-1)?.text).toBe('Endnotes');
  });

  it('counts a cue only where it governs the clause', () => {
    expect(cueOf('Artificial intelligence opens up possibilities (and limitations) for artists of every kind.')).toBeNull();
    expect(cueOf('A limitation of this study is the small sample drawn from one city.')).toBe('limitation');
    expect(cueOf('Measures of appetite were not included in the overnight protocol.')).toBe('limitation');
    expect(cueOf('There is no reason why such data could not be covered by existing privacy law.')).toBeNull();
    expect(cueOf('We could not be certain that every participant fasted.')).toBe('limitation');
  });

  it('finds the limitations the medicine paper states', () => {
    const texts = reports.medicine.limitations.map((p) => p.text);
    expect(texts.some((t) => t.startsWith('Measures of appetite were not included'))).toBe(true);
    expect(texts.some((t) => t.startsWith('Future studies need to examine'))).toBe(true);
    // the discussion's limitations come before the methods'
    const kinds = reports.medicine.limitations.map((p) => p.section);
    expect(kinds[0]).toBe('Discussion');
  });

  it('never offers the arts essay sentence that runs into a figure caption', () => {
    for (const p of [...reports.arts.key, ...reports.arts.limitations]) {
      expect(p.text).not.toMatch(/as a\s+Figure 3/);
      expect(p.text).not.toMatch(/masters as a$/);
    }
  });

  it('finds headings in the text: the law essay by type, the arts essay by number', () => {
    const lawHeads = findPassages(law, 'headings').headings.map((h) => h.text);
    expect(lawHeads).toEqual(expect.arrayContaining(['Abstract', 'Introduction', 'The neurotechnology revolution', 'Conclusions']));
    const artsHeads = findPassages(arts, 'headings').headings.map((h) => h.text);
    expect(artsHeads).toEqual(expect.arrayContaining(['1. AI-Art: GAN, a New Wave of Generative Art']));
    // an affiliation is not a numbered heading
    expect(artsHeads.some((h) => /Department of/.test(h))).toBe(false);
  });
});

describe('passages: when there is too little to read', () => {
  it('says too-little-text below 15 eligible sentences and no-text below 200 characters', () => {
    const few = synthetic(Array.from({ length: 10 }, (_, i) => `Short paper sentence number ${i} says something about soil chemistry here.`));
    expect(findPassages(few, 'passages').status).toBe('too-little-text');
    const scan = [[{ s: 'Page 1', x: 72, y: 700, w: 30, h: 10, f: 'body', eol: true }]];
    expect(findPassages(scan, 'passages').status).toBe('no-text');
  });

  it('ranks within each section first above the cap, never more than the cap at once', () => {
    const words = ['river', 'delta', 'sediment', 'flood', 'channel', 'basin', 'estuary', 'tide', 'marsh', 'levee', 'silt', 'current'];
    const lines = Array.from({ length: 3300 }, (_, i) => {
      // every line a different mix of words, or the running-head rule would rightly drop them as repeats
      const w = (k: number) => words[Math.floor(i / words.length ** (k - 1)) % words.length];
      return `Observation ${i} links the ${w(1)} to the ${w(2)} and the ${w(3)} across the ${w(4)} near site ${i % 97}.`;
    });
    const r = findPassages(synthetic(lines), 'passages');
    expect(r.stats.eligible).toBeGreaterThan(CAP_ELIGIBLE);
    expect(r.stats.capped).toBe(true);
    expect(r.stats.rankedAtOnce).toBeLessThanOrEqual(CAP_ELIGIBLE);
    expect(r.key.length).toBeGreaterThanOrEqual(4);
  });

  it('gives the same output for the same input', () => {
    expect(findPassages(medicine, 'passages')).toEqual(reports.medicine);
  });

  it('reads Arabic text and says the English cues do not apply', () => {
    const lines = Array.from(
      { length: 40 },
      (_, i) => `تناقش هذه الفقرة رقم ${i} أثر النوم القصير على الشهية والوزن عند البالغين في المدينة.`,
    );
    const r = findPassages(synthetic(lines), 'passages');
    expect(r.status).toBe('ok');
    expect(r.stats.cuesApply).toBe(false);
    expect(r.limitations).toEqual([]);
    for (const p of r.key) expect(quoteKey(p.text)).toBe(quoteKey(rawOf(synthetic(lines), p)));
  });
});

describe('markAbstract', () => {
  const abstract =
    'The potential role of metabolic hormones in this association is unknown. Participants underwent nocturnal polysomnography. A U-shaped curvilinear association between sleep duration and BMI was observed. Short sleep was associated with low leptin.';

  it('puts the abstract back together exactly', () => {
    expect(markAbstract(abstract).map((s) => s.text).join('')).toBe(abstract);
  });

  it('marks the sentences that state findings, and the one that says what is unknown', () => {
    const marks = markAbstract(abstract).map((s) => [s.text.trim(), s.cue]);
    expect(marks).toEqual([
      ['The potential role of metabolic hormones in this association is unknown.', 'uncertain'],
      ['Participants underwent nocturnal polysomnography.', null],
      ['A U-shaped curvilinear association between sleep duration and BMI was observed.', 'finding'],
      ['Short sleep was associated with low leptin.', 'finding'],
    ]);
  });
});
