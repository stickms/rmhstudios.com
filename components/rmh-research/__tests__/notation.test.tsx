// @vitest-environment node
/**
 * The notation's two honesty rules (FINAL.md sections 2 and 3), which a researcher reads numbers through:
 *  - a count nobody has read is never drawn as a length (an invented number, design.md section 6), and
 *  - counts that should agree and do not are marked as differing in a sign and in words, never by colour alone.
 * A regression in either silently misstates the literature on every page that draws a count, which is the research
 * analogue of corrupting a reader's data (docs/testing.md, "Writing a test").
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string; [k: string]: unknown }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));

const { Measure, Witnesses, measureRatio, figureLocale } = await import('@/components/rmh-research/notation');

const html = (el: Parameters<typeof renderToString>[0]) => renderToString(el);
/** The text a screen reader gets: tags gone, aria-hidden subtrees kept out. */
function spoken(markup: string): string {
  let out = markup;
  // drop aria-hidden elements (the notation nests none inside one another's hidden spans)
  for (let i = 0; i < 6; i++) out = out.replace(/<(\w+)[^>]*aria-hidden="true"[^>]*>(?:(?!<\1[\s>])[\s\S])*?<\/\1>/g, '');
  return out
    .replace(/<[^>]+>/g, ' ')
    .replace(/&#x27;/g, "'")
    .replace(/\s+/g, ' ')
    .trim();
}

describe('Measure: a length only for a number that was read', () => {
  it('draws the stub and says "not yet counted" for null, with no --v and no stroke length', () => {
    const out = html(createElement(Measure, { value: null, base: 437_875, label: 'in Medicine' }));
    expect(out).toContain('class="rr-stub"');
    expect(out).toContain('data-state="uncounted"');
    expect(out).toContain('not yet counted');
    expect(spoken(out)).toBe('in Medicine, not yet counted');
    expect(out).not.toContain('--v');
    expect(out).not.toContain('rr-measure__v');
  });

  it('keeps the caller words beside the stub ("counted on search") and reads them', () => {
    const out = html(createElement(Measure, { value: null, base: 10, label: 'open access', uncounted: 'counted on search' }));
    expect(spoken(out)).toBe('open access, counted on search');
    expect(out).not.toContain('--v');
  });

  it('maps value over base to --v on one linear scale, and writes the count as text', () => {
    const out = html(createElement(Measure, { value: 104_257, base: 437_875, label: 'in Medicine' }));
    expect(out).toContain('--v:0.2381');
    expect(out).toContain('data-state="counted"');
    expect(spoken(out)).toBe('in Medicine, 104,257');
    // the same base keeps two strokes in proportion
    const half = html(createElement(Measure, { value: 218_937.5, base: 437_875, label: 'half' }));
    expect(half).toContain('--v:0.5');
  });

  it('holds --v to the track and keeps a nonzero count visible', () => {
    expect(measureRatio(500, 100)).toBe(1);
    expect(measureRatio(-3, 100)).toBe(0);
    expect(measureRatio(0, 100)).toBe(0);
    expect(measureRatio(3, 437_875)).toBe(0);
    const tiny = html(createElement(Measure, { value: 3, base: 437_875, label: '2012' }));
    expect(tiny).toContain('data-nonzero');
    const none = html(createElement(Measure, { value: 0, base: 437_875, label: '2011' }));
    expect(none).not.toContain('data-nonzero');
  });

  it('says still open and dated outside its time in words, not only in the dash', () => {
    expect(spoken(html(createElement(Measure, { value: 22_663, base: 30_069, state: 'open', label: '2026' })))).toBe(
      '2026, 22,663, still open',
    );
    expect(spoken(html(createElement(Measure, { value: 4, base: 30_069, state: 'outside', label: '2013' })))).toBe(
      '2013, 4, dated outside its time',
    );
  });

  it('writes Western digits on Arabic pages', () => {
    expect(figureLocale('ar')).toBe('ar-u-nu-latn');
    expect(figureLocale('en')).toBe('en');
  });
});

describe('Witnesses: disagreement in a sign and words, never colour', () => {
  const readAt = '2026-12-13T14:02:00Z';
  const witnesses = [
    { siglum: 'A', value: 132_066, source: 'on its OpenAlex record', readAt },
    { siglum: 'B', value: 128_188, source: 'in the OpenAlex citations index', readAt },
    { siglum: 'C', value: 132_066, source: 'summed from its counts by year', readAt },
  ];

  it('marks the reading that differs with ≠ and "differs from A", and only that one', () => {
    const out = html(createElement(Witnesses, { witnesses }));
    expect(out.match(/class="rr-differs"/g)).toHaveLength(1);
    expect(out).toMatch(/id="rr-wit-B" data-differs=""/);
    expect(out).not.toMatch(/id="rr-wit-C" data-differs/);
    const text = spoken(out);
    expect(text).toContain('witness B in the OpenAlex citations index differs from A 128,188');
    expect(text).toContain('witness C summed from its counts by year 132,066');
    expect(text).toContain('The source does not say why they differ.');
    expect(text).toContain('Read December 13, 2026 at 14:02 UTC.');
  });

  it('sets no colour of its own: the sign and the words carry the state', () => {
    const out = html(createElement(Witnesses, { witnesses }));
    expect(out).not.toMatch(/style="[^"]*colou?r/);
    expect(out).not.toMatch(/(?:fill|stroke)="#/);
    expect(out).toMatch(/<svg[^>]*stroke="currentColor"/);
  });

  it('says they agree when they do, and never compares a reading that failed', () => {
    const agree = spoken(
      html(
        createElement(Witnesses, {
          witnesses: [
            { siglum: 'A', value: 50, source: 'on the record' },
            { siglum: 'B', value: 50, source: 'listed' },
            { siglum: 'C', value: null, source: 'summed by year' },
          ],
        }),
      ),
    );
    expect(agree).not.toContain('differs');
    expect(agree).toContain('witness C summed by year not read');
    expect(agree).toContain('They agree.');
  });
});
