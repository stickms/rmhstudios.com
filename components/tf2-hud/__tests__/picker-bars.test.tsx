import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? '' }),
}));

import { EMPTY_SCHEME } from '@/lib/tf2-hud/scheme/scheme';
import { PickerBody } from '../ColorPicker';

it('the bars run with their colours in every language, and the opacity bar is one gradient', () => {
  const html = renderToStaticMarkup(<PickerBody value="10 20 30 40" scheme={EMPTY_SCHEME} onChange={() => {}} />);
  const bars = html.match(/<input type="range"[^>]*>/g)!;
  expect(bars).toHaveLength(2);
  for (const bar of bars) expect(bar).toContain('dir="ltr"');
  expect(bars[1]).not.toContain('tf2hud-checker"');
  expect(bars[1]).not.toMatch(/class="[^"]*tf2hud-checker/);
});
