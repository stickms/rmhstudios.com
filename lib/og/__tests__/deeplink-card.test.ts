import { describe, expect, it } from 'vitest';
import { DEEPLINK_PALETTE, deeplinkCardModel, renderDeeplinkCard } from '../deeplink-card.server';
import { STATIC_CARDS } from '../static-cards';
import { readFileSync } from 'node:fs';

describe('the RMH Deeplink card', () => {
  const card = STATIC_CARDS.find((c) => c.file === 'deeplink')!;

  it('says what the front page says, with the eyebrow in capitals', () => {
    const m = deeplinkCardModel(card);
    expect(m.title).toBe('Cyberware, designed and built in one building.');
    expect(m.eyebrow).toBe('RMH DEEPLINK');
  });

  it('holds the palette equal to deeplink.css', () => {
    const css = readFileSync('components/deeplink/deeplink.css', 'utf8');
    for (const [name, hex] of Object.entries({
      ground: DEEPLINK_PALETTE.ground,
      accent: DEEPLINK_PALETTE.accent,
      ink: DEEPLINK_PALETTE.ink,
    })) {
      expect(css.toLowerCase(), name).toContain(hex);
    }
  });

  it('renders a 1200 wide PNG', async () => {
    const png = await renderDeeplinkCard({ eyebrow: card.eyebrow, title: card.title, subtitle: card.subtitle });
    expect(png.subarray(1, 4).toString()).toBe('PNG');
    expect(png.readUInt32BE(16)).toBe(1200);
  }, 30000);
});
