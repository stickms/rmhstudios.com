import { describe, expect, it, vi } from 'vitest';
import { Route as ArcadeRoute } from '@/app/routes/arcade';
import { EXCLUDED_ROUTES, STATIC_ROUTES } from '@/lib/sitemap';

// The loader's reads open the database at import; the route's shape is all this checks.
vi.mock('@/lib/arcade/page.server', () => ({ getArcadePage: vi.fn() }));
vi.mock('@/lib/auth-session.server', () => ({ getRequestSession: vi.fn() }));

describe('/arcade', () => {
  it('/arcade renders a page of its own and is listed in the sitemap', () => {
    // The Ranked summary, Arcade Pass and party bar live here, outside the
    // Steam-style library; it must not be a redirect any more.
    expect(ArcadeRoute.options.component).toBeTypeOf('function');
    expect(STATIC_ROUTES.map((r) => r.loc)).toContain('/arcade');
    expect(Object.keys(EXCLUDED_ROUTES)).not.toContain('/arcade');
  });
});
