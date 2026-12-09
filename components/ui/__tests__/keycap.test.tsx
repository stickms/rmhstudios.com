import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Keycap } from '../keycap';

describe('Keycap: one key of a keypad', () => {
  it('is a typed button with its tone, digit by default', () => {
    const html = renderToStaticMarkup(<Keycap aria-label="Seven">7</Keycap>);
    expect(html).toMatch(/^<button type="button" data-slot="keycap" data-tone="digit"/);
    expect(html).toContain('keycap--digit');
    expect(renderToStaticMarkup(<Keycap tone="signal">=</Keycap>)).toContain('keycap--signal');
    expect(renderToStaticMarkup(<Keycap span={2}>0</Keycap>)).toContain('keycap--span-2');
  });

  it('shows a keyboard echo without announcing it, and a latch with aria-pressed', () => {
    const echoed = renderToStaticMarkup(<Keycap pressed>7</Keycap>);
    expect(echoed).toContain('data-pressed=""');
    expect(echoed).not.toContain('aria-pressed');
    expect(renderToStaticMarkup(<Keycap toggle pressed>2nd</Keycap>)).toContain('aria-pressed="true"');
    const off = renderToStaticMarkup(<Keycap toggle>2nd</Keycap>);
    expect(off).toContain('aria-pressed="false"');
    expect(off).not.toContain('data-pressed');
  });
});
