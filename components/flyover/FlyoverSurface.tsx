import type { ReactNode } from 'react';
import type { SurfaceKind } from '@/lib/flyover/types';

/**
 * Marks a list that is not a spine as a flyover surface (plan §How a surface opts in, step 1): a `div` carrying
 * `data-flyover-surface` and nothing else. The attribute has no style outside the lazy flyover sheet, so it changes no
 * pixel; a wrapper can still change `>` and `:first-child` selectors and flex or grid items, so a surface uses it only
 * where it has no root of its own to mark, and proves it layout-neutral (V-27). On a spine, use `<Spine flyover>`.
 */
export function FlyoverSurface({ kind, children }: { kind: SurfaceKind; children: ReactNode }) {
  return <div data-flyover-surface={kind}>{children}</div>;
}
