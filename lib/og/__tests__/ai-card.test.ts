import { describe, expect, it } from 'vitest';
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { AI_PALETTE, aiCardGround, aiCardModel, aiInks, renderAiCard } from '@/lib/og/ai-card.server';
import { STATIC_CARDS, staticCardFor } from '@/lib/og/static-cards';
import { AI_CARD_VERSION, cardVersionFor, isAiCardPath } from '@/lib/og/static-card-index';
import { MODEL_IDS } from '@/lib/adaptive-intelligence/models';
import { SIMULATION_IDS } from '@/lib/adaptive-intelligence/simulations';
import { ogCardPath } from '@/lib/seo';

const AI_CARDS = STATIC_CARDS.filter((c) => isAiCardPath(c.path));

/** WCAG relative luminance contrast of two `#rrggbb` colours. */
function contrast(a: string, b: string): number {
  const lum = (hex: string) => {
    const [r, g, bl] = [1, 3, 5].map((i) => {
      const c = parseInt(hex.slice(i, i + 2), 16) / 255;
      return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r! + 0.7152 * g! + 0.0722 * bl!;
  };
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
}

/**
 * The microsite's pages as its registry lists them, read as text: lib/ may not import components/ (lint ratchet,
 * boundaries/lib-imports-components), and the registry is plain data with one entry per line.
 */
const AI_PAGES = [
  ...readFileSync('components/rmhtech/registry.ts', 'utf8').matchAll(
    /\{ id: '([\w-]+)', to: (?:BASE|`\$\{BASE\}([^`]*)`), ground: '(\w+)'/g,
  ),
].map((m) => ({ id: m[1]!, to: `/adaptive-intelligence${m[2] ?? ''}`, ground: m[3]! }));

describe('the Adaptive Intelligence cards', () => {
  it('reads the registry', () => {
    expect(AI_PAGES.length).toBeGreaterThanOrEqual(17);
    expect(AI_PAGES[0]).toEqual({ id: 'index', to: '/adaptive-intelligence', ground: 'paper' });
  });

  it('gives every page of the microsite a card of its own, on the ground the page is written on', () => {
    for (const page of AI_PAGES) {
      const card = staticCardFor(page.to);
      expect(card?.path, page.id).toBe(page.to);
      expect(aiCardGround(card!.file), page.id).toBe(page.ground === 'screen' ? 'screen' : 'paper');
    }
  });

  it('gives every model and every study its own card, which its route names', () => {
    for (const id of MODEL_IDS)
      expect(
        STATIC_CARDS.some((c) => c.file === `ai-model-${id}`),
        id,
      ).toBe(true);
    for (const id of SIMULATION_IDS)
      expect(
        STATIC_CARDS.some((c) => c.file === `ai-sim-${id}`),
        id,
      ).toBe(true);
    expect(ogCardPath('section', 'ai-model-lif')).toBe(`/api/og/section/ai-model-lif?v=${AI_CARD_VERSION}`);
  });

  it('carries its own version on every card file', () => {
    for (const c of AI_CARDS) expect(cardVersionFor(c.file), c.file).toBe(AI_CARD_VERSION);
    expect(cardVersionFor('library')).not.toBe(AI_CARD_VERSION);
  });

  it('draws only pictures that are on disk', () => {
    for (const c of AI_CARDS.filter((x) => x.art)) {
      expect(existsSync(resolve(process.cwd(), 'public', c.art!.slice(1))), c.file).toBe(true);
    }
  });

  it('keeps the copy to the words rules: no em dash, no exclamation mark', () => {
    for (const c of AI_CARDS) {
      for (const text of [c.eyebrow, c.title, c.subtitle]) {
        expect(text, c.file).not.toMatch(/[—!]/);
      }
    }
  });

  it('sets the second sentence of a title as the grey turn', () => {
    const m = aiCardModel({
      file: 'ai-fly',
      eyebrow: 'e',
      title: 'Fly brain. Spiking in your browser.',
      subtitle: 's',
      path: '/x',
    });
    expect([m.head, m.turn, m.ground]).toEqual(['Fly brain.', 'Spiking in your browser.', 'screen']);
    expect(aiCardModel({ file: 'ai-lab', eyebrow: 'e', title: 'One line.', subtitle: 's', path: '/x' }).turn).toBe('');
  });

  it('holds the palette equal to shell.css', () => {
    const css = readFileSync('components/rmhtech/shell.css', 'utf8').toLowerCase();
    const vars: Record<string, string> = {
      paper: '--ai-paper',
      ink: '--ai-ink',
      ink2: '--ai-ink-2',
      meta: '--ai-meta',
      accent: '--ai-indigo',
      onScreen: '--ai-on-screen',
      muted: '--ai-muted',
      accentScreen: '--ai-peri',
    };
    for (const [key, name] of Object.entries(vars)) {
      expect(css, key).toContain(`${name}: ${AI_PALETTE[key as keyof typeof AI_PALETTE]}`);
    }
  });

  it('holds every text pair to 4.5:1 on both grounds', () => {
    for (const ground of ['paper', 'screen'] as const) {
      const inks = aiInks(ground);
      for (const ink of [inks.ink, inks.ink2, inks.turn, inks.meta, inks.accent]) {
        expect(contrast(ink, inks.bg), `${ink} on ${inks.bg}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it('renders a 1200 wide PNG, with its picture and without', async () => {
    for (const file of ['ai-ethics', 'ai-fly']) {
      const c = AI_CARDS.find((x) => x.file === file)!;
      const png = await renderAiCard({ ...c, art: c.art ?? null });
      expect(png.subarray(1, 4).toString()).toBe('PNG');
      expect(png.readUInt32BE(16)).toBe(1200);
      expect(png.readUInt32BE(20)).toBe(630);
    }
  }, 30000);
});
