import type { ReactNode } from 'react';
import { cn } from '@/lib/utils';
import './orbit-stand.css';

/**
 * The orbit field (orbit-stand.css) for the pages outside the site shell (/reset-password, /offline): the page's <main>,
 * which brings the stylesheet with it, since a route file never imports one itself (route-css-imports.test.ts).
 */
export function OrbitStand({ className, children }: { className?: string; children: ReactNode }) {
  return <main className={cn('orbit-stand', className)}>{children}</main>;
}
