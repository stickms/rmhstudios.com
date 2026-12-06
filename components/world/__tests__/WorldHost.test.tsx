// @vitest-environment node
/**
 * The world's error boundary (components/world/WorldHost.tsx): a world chunk that fails to load or render closes the
 * world and leaves the flat page, never the route's error page. The catch path itself needs a client renderer, which
 * this node suite has none of, so these lock the parts that can regress: transparent when nothing threw, nothing
 * rendered once it caught, and the error handed to the host (which reports it and closes).
 */
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';

vi.mock('@/lib/client-errors', () => ({ reportClientError: vi.fn() }));

import { WorldBoundary } from '../WorldHost';

describe('WorldBoundary', () => {
  it('renders its children when nothing threw', () => {
    const html = renderToString(
      <WorldBoundary onError={() => {}}>
        <div>the world</div>
      </WorldBoundary>,
    );
    expect(html).toContain('the world');
  });

  it('renders nothing once it caught, and hands the error to the host', () => {
    expect(WorldBoundary.getDerivedStateFromError()).toEqual({ failed: true });
    const onError = vi.fn();
    const boundary = new WorldBoundary({ onError, children: <div>the world</div> });
    const error = new Error('Failed to fetch dynamically imported module');
    boundary.componentDidCatch(error);
    expect(onError).toHaveBeenCalledWith(error);
    boundary.state = { failed: true };
    expect(boundary.render()).toBeNull();
  });
});
