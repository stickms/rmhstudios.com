// @vitest-environment node
/**
 * A device without WebGL is an expected condition, not an error to report (components/world/WorldOverlay.tsx): the
 * world steps aside or says so, and `world:start` reports only what really broke. The strings are three's own
 * (`WebGLRenderer`, three 0.187).
 */
import { describe, expect, it, vi } from 'vitest';

vi.mock('../world.css', () => ({}));
vi.mock('@/lib/client-errors', () => ({ reportClientError: vi.fn() }));

import { isNoWebGL } from '../WorldOverlay';

describe('isNoWebGL', () => {
  it("matches three's errors for a device with no usable WebGL", () => {
    expect(isNoWebGL(new Error('Error creating WebGL context.'))).toBe(true);
    expect(isNoWebGL(new Error('Error creating WebGL context with your selected attributes.'))).toBe(true);
    expect(isNoWebGL(new Error('THREE.WebGLRenderer: WebGL 1 is not supported since r163.'))).toBe(true);
  });
  it('leaves every other failure to be reported', () => {
    expect(isNoWebGL(new Error('Failed to fetch dynamically imported module'))).toBe(false);
    expect(isNoWebGL(new TypeError("Cannot read properties of undefined (reading 'x')"))).toBe(false);
    expect(isNoWebGL('Error creating WebGL context.')).toBe(false);
    expect(isNoWebGL(undefined)).toBe(false);
  });
});
