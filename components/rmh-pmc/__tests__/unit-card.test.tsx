// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k }),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { UnitCard } = await import('../UnitCard');

describe('UnitCard', () => {
  it('puts both faces in server HTML, unflipped and without a toggle', () => {
    const html = renderToString(
      createElement('ul', null, createElement(UnitCard, {
        unit: { id: 'blade', name: '1st Regiment', line: 'Direct Action', body: 'Owns the door.', media: 'u-blade' },
      })),
    );
    expect(html).toContain('1st Regiment');
    expect(html).toContain('Direct Action');
    expect(html).toContain('Owns the door.');
    expect(html).toContain('<img');
    expect(html).not.toContain('is-3d');
    expect(html).not.toContain('aria-pressed');
  });

  it('hands the back face its poster as --unit-img', () => {
    const html = renderToString(
      createElement('ul', null, createElement(UnitCard, {
        unit: { id: 'blade', name: '1st Regiment', line: 'Direct Action', body: 'Owns the door.', media: 'u-blade' },
      })),
    );
    expect(html).toMatch(/unit-back" style="[^"]*--unit-img:url\([^"]*\)/);
  });
});
