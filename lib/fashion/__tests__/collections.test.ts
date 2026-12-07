import { describe, expect, it } from 'vitest';
import {
  ALL_LOOKS,
  COLLECTIONS,
  COLLECTION_IDS,
  findLook,
  isCollectionId,
  outfitForLook,
} from '@/lib/fashion/collections';
import { FIGURE_LIMITS } from '@/lib/fashion/figure';
import { getGarment } from '@/lib/fashion/garments';
import { FIGURE_TONES, isSwatch } from '@/lib/fashion/palette';
import { defaultOutfit, wear, type Outfit } from '@/lib/fashion/wardrobe';
import { fashionSitemapRoutes } from '@/lib/fashion/sitemap';
import { isSalonId } from '@/lib/fashion/salons';

describe('the collections table', () => {
  it('has the four collections in order, four looks each, with unique look ids', () => {
    expect(COLLECTION_IDS).toEqual(['galerie-des-glaces', 'petit-trianon', 'fetes-de-nuit', 'orangerie']);
    expect(COLLECTIONS.map((c) => c.id)).toEqual(COLLECTION_IDS);
    for (const c of COLLECTIONS) expect(c.looks, c.id).toHaveLength(4);
    const ids = ALL_LOOKS.map((l) => l.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const id of ids) expect(id).toMatch(/^[a-z0-9-]{1,40}$/);
  });

  it('dresses every look from the real wardrobe: known garments, known dyes, a figure in range', () => {
    for (const look of ALL_LOOKS) {
      expect(FIGURE_TONES, look.id).toContain(look.tone);
      expect(look.figure.height).toBeGreaterThanOrEqual(FIGURE_LIMITS.height.min);
      expect(look.figure.height).toBeLessThanOrEqual(FIGURE_LIMITS.height.max);
      for (const v of [look.figure.build, look.figure.taper]) {
        expect(v).toBeGreaterThanOrEqual(0);
        expect(v).toBeLessThanOrEqual(1);
      }
      for (const w of look.worn) {
        expect(getGarment(w.garment), `${look.id}: ${w.garment}`).toBeDefined();
        expect(isSwatch(w.swatch), `${look.id}: ${w.swatch}`).toBe(true);
      }
    }
  });

  it('never puts two garments in one slot, so the studio wears every piece of a look', () => {
    for (const look of ALL_LOOKS) {
      let dressed: Outfit = { ...defaultOutfit(), worn: [] };
      for (const w of look.worn) dressed = wear(dressed, w.garment);
      expect(dressed.worn.map((x) => x.garment).sort(), look.id).toEqual(look.worn.map((x) => x.garment).sort());
    }
  });

  it('opens the studio in a look, or in the default outfit for an unknown id', () => {
    const o = outfitForLook('nuit-02');
    expect(o.worn.map((w) => w.garment)).toContain('face-mask');
    expect(o.figure.height).toBe(1.85);
    // A copy: changing the outfit never edits the table.
    o.worn[0]!.swatch = 'moss';
    expect(findLook('nuit-02')!.look.worn[0]!.swatch).toBe('bone');
    expect(outfitForLook('no-such-look')).toEqual(defaultOutfit());
    expect(outfitForLook(undefined)).toEqual(defaultOutfit());
  });

  it('validates route params', () => {
    expect(isCollectionId('orangerie')).toBe(true);
    expect(isCollectionId('Orangerie')).toBe(false);
    expect(isCollectionId('constructor')).toBe(false);
    expect(isSalonId('trianon')).toBe(true);
    expect(isSalonId('versailles')).toBe(false);
    expect(isSalonId(3)).toBe(false);
  });

  it('lists every collection page in the sitemap', () => {
    expect(fashionSitemapRoutes().map((r) => r.loc)).toEqual(COLLECTION_IDS.map((id) => `/rmh-fashion/collections/${id}`));
  });
});
