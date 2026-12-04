/**
 * The flyover's surface marker and the overscan hook with the flyover absent (Sprint 16, plan §How a surface opts in). The marker must be an
 * attribute and nothing else, and with the flyover absent the stubs must change nothing on the page.
 */
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { FlyoverSurface } from '../FlyoverSurface';
import { useFlyoverOverscan } from '../useFlyoverOverscan';

describe('FlyoverSurface', () => {
  it('is a div carrying data-flyover-surface and its children, and nothing else', () => {
    expect(
      renderToStaticMarkup(
        <FlyoverSurface kind="reading">
          <p>a</p>
        </FlyoverSurface>,
      ),
    ).toBe('<div data-flyover-surface="reading"><p>a</p></div>');
  });
});

describe('useFlyoverOverscan with the flyover absent', () => {
  // The hook reads the bridge, so it is called inside a component now (01 replaced the Wave 0 stub that returned 0).
  function Probe() {
    return <span data-overscan={useFlyoverOverscan()} />;
  }
  it('a windowed list gets no extra overscan', () => {
    expect(renderToStaticMarkup(<Probe />)).toBe('<span data-overscan="0"></span>');
  });
});
