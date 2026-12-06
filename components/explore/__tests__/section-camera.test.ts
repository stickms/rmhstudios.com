/**
 * The camera behind Explore's sections (components/explore/web/draw.ts, `sectionCamera`): scroll positions in, camera
 * and lit hub out. It must start on the whole web, arrive on each hub at the sections' zoom as its section reaches the
 * top, light the hub from the middle on, and move continuously from one hub to the next.
 */
import { describe, expect, it } from 'vitest';
import { sectionCamera, wholeCamera } from '../web/draw';
import { SECTION_ZOOM, layoutExploreIndex } from '@/lib/explore-index';

const leaf = (k: string) => [{ key: k, title: k, href: `/${k}` }];
const model = layoutExploreIndex([
  { id: 'games', href: '/games', leaves: leaf('a') },
  { id: 'apps', href: '/apps', leaves: leaf('b') },
  { id: 'people', href: '/people', leaves: leaf('c') },
]);
const H = 750;
const [games, apps] = model.hubs;

describe('sectionCamera', () => {
  it('shows the whole web before the first section arrives', () => {
    expect(sectionCamera(model, [H + 10, 2 * H, 3 * H], H)).toEqual({ camera: wholeCamera('wide'), lit: null });
    expect(sectionCamera(model, [H, 2 * H, 3 * H], H).camera).toEqual(wholeCamera('wide'));
  });

  it('arrives on the hub, centred at the sections’ zoom, as its section reaches the top', () => {
    expect(sectionCamera(model, [0, H, 2 * H], H)).toEqual({
      camera: { x: games!.wide.x, y: games!.wide.y, scale: SECTION_ZOOM },
      lit: 'games',
    });
    // And stays there while the section's cards go by.
    expect(sectionCamera(model, [-900, H + 50, 2 * H], H).camera.scale).toBe(SECTION_ZOOM);
  });

  it('lights a section’s hub once its top crosses the middle, and the one before it until then', () => {
    expect(sectionCamera(model, [-2000, H / 2 + 1, H * 2], H).lit).toBe('games');
    expect(sectionCamera(model, [-2000, H / 2, H * 2], H).lit).toBe('apps');
    expect(sectionCamera(model, [H / 2 + 1, H * 2, H * 3], H).lit).toBeNull();
  });

  it('flies between hubs without a jump, pulling back midway', () => {
    let prev = sectionCamera(model, [-2000, H, 3 * H], H).camera;
    let lowest = Infinity;
    for (let top = H; top >= 0; top -= 5) {
      const { camera } = sectionCamera(model, [-2000, top, 3 * H], H);
      expect(Math.abs(camera.x - prev.x)).toBeLessThan(10);
      expect(Math.abs(camera.scale - prev.scale)).toBeLessThan(0.1);
      lowest = Math.min(lowest, camera.scale);
      prev = camera;
    }
    expect(prev).toEqual({ x: apps!.wide.x, y: apps!.wide.y, scale: SECTION_ZOOM });
    expect(lowest).toBeCloseTo(1.3, 1);
  });
});
