// @vitest-environment node
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { Aperture } = await import('../motion/Aperture');

describe('Aperture', () => {
  it('renders its picture whole in server HTML: no clip, no scale', () => {
    const html = renderToString(
      <Aperture fill>
        <img src="/x.jpg" alt="A harbour" />
      </Aperture>,
    );
    expect(html).toContain('<img');
    expect(html).toContain('alt="A harbour"');
    expect(html).toContain('ap-fill');
    expect(html).not.toContain('clip-path');
    expect(html).not.toContain('style=');
  });
});
