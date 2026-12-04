/**
 * `rounded-site` and `rounded-site-sm` are theme radii tailwind-merge does not know, so `cn()` must have them
 * registered (lib/utils.ts). Unregistered, `cn('rounded-site-sm', 'rounded-full')` kept both classes and the
 * stylesheet's order won: every round `<Skeleton>` (avatars, discs) drew as a rounded square.
 */
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { SITE_RADIUS_STEPS, cn } from '@/lib/utils';
import { readCss } from './css-source';

const css = readCss(join(process.cwd(), 'app', 'globals', 'comfort-suite.css'));

describe('site radii stay registered with tailwind-merge', () => {
  it('lists exactly the --radius-site* tokens', () => {
    const steps = [...css.matchAll(/--radius-(site[a-z0-9-]*):/g)].map((m) => m[1]);
    expect([...SITE_RADIUS_STEPS].sort()).toEqual([...new Set(steps)].sort());
  });

  it('a later radius replaces a site radius, and the other way round', () => {
    expect(cn('rounded-site-sm bg-site-bg-subtle', 'size-10 rounded-full')).toBe('bg-site-bg-subtle size-10 rounded-full');
    expect(cn('rounded-full', 'rounded-site')).toBe('rounded-site');
    expect(cn('rounded-site', 'rounded-site-sm')).toBe('rounded-site-sm');
  });
});
