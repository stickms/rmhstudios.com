// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k }),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { Cylinder } = await import('../motion/Cylinder');

describe('Cylinder', () => {
  it('renders every face as a plain list item in server HTML, not yet a cylinder', () => {
    const items = ['a', 'b', 'c'].map((id) => ({ id, node: createElement('a', { href: `/x/${id}` }, id) }));
    const html = renderToString(createElement(Cylinder, { items, listClassName: 'cap-grid' }));
    expect(html.match(/<li /g)).toHaveLength(3);
    expect(html).toContain('href="/x/a"');
    expect(html).toContain('href="/x/c"');
    expect(html).toContain('cap-grid');
    expect(html).not.toContain('is-cylinder');
    expect(html).not.toContain('data-cursor');
  });
});
