// @vitest-environment node
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { APPLY_TRACKS, BUSINESS_IDS, DEAL_IDS, INSIGHT_SLUGS, isBusinessId, isDealId, isInsightSlug } from '@/lib/rmh-capital/ids';
import { capitalHead } from '@/lib/rmh-capital/meta';
import { capitalSitemapRoutes } from '@/lib/rmh-capital/sitemap';
import { getBusiness, businessName } from '../content/businesses';
import { getDeal } from '../content/deals';
import { INSIGHT_CATEGORIES, categoryLabel, getInsight } from '../content/insights';
import { INQUIRY_TYPES, inquiryLabel, isInquiryType } from '../ContactPage';
import type { CapT } from '../content/t';

/** A `t` that records every key it is asked for and answers with the English default. */
function recorder() {
  const calls: { key: string; ns: unknown; value: string }[] = [];
  const t: CapT = (key, o) => {
    calls.push({ key, ns: o.ns, value: o.defaultValue });
    let out = o.defaultValue;
    for (const [k, v] of Object.entries(o)) out = out.replaceAll(`{{${k}}}`, String(v));
    return out;
  };
  return { t, calls };
}

describe('the checked-in tables', () => {
  it('has a page of content for every business, with a name, figures, capabilities and a named leader', () => {
    const { t } = recorder();
    for (const id of BUSINESS_IDS) {
      const b = getBusiness(t, id);
      expect(b.id).toBe(id);
      expect(b.name).toBe(businessName(t, id));
      expect(b.short.split(' ').length).toBeLessThanOrEqual(12);
      for (const c of b.capabilities) {
        expect(c.name).not.toContain('&');
        expect(c.name.split(' ').length).toBeLessThanOrEqual(8);
        expect(c.line.split(' ').length).toBeLessThanOrEqual(15);
      }
      expect(b.capabilities.length).toBeGreaterThan(0);
      expect(b.leader.name).not.toBe('');
      expect(b.leader.quote).not.toBe('');
    }
    expect(new Set(BUSINESS_IDS.map((id) => getBusiness(t, id).ordinal)).size).toBe(BUSINESS_IDS.length);
  });

  it('has a tombstone and terms for every transaction', () => {
    const { t } = recorder();
    for (const id of DEAL_IDS) {
      const d = getDeal(t, id);
      expect(d.id).toBe(id);
      expect(d.tomb.parties).not.toBe('');
      expect(d.terms.length).toBeGreaterThan(0);
      expect(d.body.length).toBeGreaterThan(0);
    }
  });

  it('has an article for every slug, dated, filed on a known shelf, with sections and an author', () => {
    const { t } = recorder();
    for (const slug of INSIGHT_SLUGS) {
      const a = getInsight(t, slug);
      expect(a.slug).toBe(slug);
      expect(a.iso).toMatch(/^\d{4}-\d{2}-\d{2}$/);
      expect(INSIGHT_CATEGORIES).toContain(a.category);
      expect(categoryLabel(t, a.category)).not.toBe('');
      expect(a.sections.length).toBeGreaterThan(0);
      expect(a.sections.every((s) => s.paras.length > 0)).toBe(true);
      expect(a.author.name).not.toBe('');
      expect(a.minutes).toBeGreaterThan(0);
      if (a.related) expect(a.related.kind === 'deal' ? isDealId(a.related.id) : isBusinessId(a.related.id)).toBe(true);
    }
  });

  it('asks for every key in the c-rmh-capital namespace, with English text, and never one key with two texts', () => {
    const { t, calls } = recorder();
    for (const id of BUSINESS_IDS) getBusiness(t, id);
    for (const id of DEAL_IDS) getDeal(t, id);
    for (const slug of INSIGHT_SLUGS) getInsight(t, slug);
    for (const x of INQUIRY_TYPES) inquiryLabel(t, x);
    expect(calls.length).toBeGreaterThan(300);
    const seen = new Map<string, string>();
    for (const c of calls) {
      expect(c.ns, c.key).toBe('c-rmh-capital');
      expect(c.value.trim(), c.key).not.toBe('');
      const before = seen.get(c.key);
      if (before !== undefined) expect(c.value, c.key).toBe(before);
      seen.set(c.key, c.value);
    }
  });

  it('keeps every key it uses in the English catalog with the same text', () => {
    const catalog = JSON.parse(readFileSync(join(process.cwd(), 'locales/en/c-rmh-capital.json'), 'utf8')) as Record<
      string,
      string
    >;
    const { t, calls } = recorder();
    for (const id of BUSINESS_IDS) getBusiness(t, id);
    for (const id of DEAL_IDS) getDeal(t, id);
    for (const slug of INSIGHT_SLUGS) getInsight(t, slug);
    for (const c of calls) {
      // A new `ax-` key reaches the catalog with the next `pnpm i18n:extract`; until then only its absence is allowed.
      if (c.key.startsWith('ax-') && !(c.key in catalog)) continue;
      expect(catalog[c.key], c.key).toBe(c.value);
    }
  });

  it('dates every transaction in ISO form, the same day its tombstone prints', () => {
    for (const id of DEAL_IDS) {
      const d = getDeal(recorder().t, id);
      expect(d.iso, id).toMatch(/^\d{4}-\d{2}-\d{2}$/);
      const printed = new Date(`${d.tomb.date} 00:00 UTC`);
      expect(printed.toISOString().slice(0, 10), id).toBe(d.iso);
    }
  });
});

describe('route params', () => {
  it('accepts exactly the checked-in ids', () => {
    for (const id of BUSINESS_IDS) expect(isBusinessId(id)).toBe(true);
    for (const id of DEAL_IDS) expect(isDealId(id)).toBe(true);
    for (const slug of INSIGHT_SLUGS) expect(isInsightSlug(slug)).toBe(true);
    for (const bad of ['', 'nope', 'INVESTMENT-BANKING', '../firm', 'constructor', '__proto__', 'toString']) {
      expect(isBusinessId(bad)).toBe(false);
      expect(isDealId(bad)).toBe(false);
      expect(isInsightSlug(bad)).toBe(false);
    }
  });

  it('gives every page its own head copy and path, and throws notFound for anything else', () => {
    const titles = new Set<string>();
    for (const [kind, ids, base] of [
      ['business', BUSINESS_IDS, '/rmh-capital/businesses/'],
      ['deal', DEAL_IDS, '/rmh-capital/deals/'],
      ['insight', INSIGHT_SLUGS, '/rmh-capital/insights/'],
    ] as const) {
      for (const id of ids) {
        const head = capitalHead(kind, id);
        expect(head.path).toBe(`${base}${id}`);
        expect(head.description.length).toBeGreaterThan(40);
        titles.add(head.title);
      }
      expect(() => capitalHead(kind, 'no-such-page')).toThrow();
    }
    expect(titles.size).toBe(BUSINESS_IDS.length + DEAL_IDS.length + INSIGHT_SLUGS.length);
    // A business id is not a deal.
    expect(() => capitalHead('deal', BUSINESS_IDS[0])).toThrow();
  });

  it('lists every $param page in the sitemap once', () => {
    const locs = capitalSitemapRoutes().map((r) => r.loc);
    expect(new Set(locs).size).toBe(locs.length);
    expect(locs.length).toBe(BUSINESS_IDS.length + DEAL_IDS.length + INSIGHT_SLUGS.length + APPLY_TRACKS.length);
  });

  it('preselects only a known inquiry type from ?type=', () => {
    expect(isInquiryType('Investment Banking')).toBe(true);
    expect(isInquiryType('investment banking')).toBe(false);
    expect(isInquiryType(undefined)).toBe(false);
  });

  it('has a route file for each $param family that validates its param before rendering', () => {
    const dir = join(process.cwd(), 'app/routes/rmh-capital');
    const files = ['businesses/$id.tsx', 'deals/$id.tsx', 'insights/$slug.tsx'];
    for (const f of files) {
      const src = readFileSync(join(dir, f), 'utf8');
      expect(src).toMatch(/import\('@\/lib\/rmh-capital\/meta'\)/);
      expect(src).toMatch(/is(Business|Deal)Id\(id\)|isInsightSlug\(slug\)/);
      // No borrowed card: each page's is drawn from the page (docs/open-graph.md section 0).
      expect(src).toContain('buildMeta({');
      expect(src).not.toContain('ogCardPath');
    }
    expect(readdirSync(join(dir, 'businesses'))).toEqual(expect.arrayContaining(['index.tsx', '$id.tsx']));
  });
});
