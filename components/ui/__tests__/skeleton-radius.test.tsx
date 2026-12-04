import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Skeleton } from '@/components/ui/skeleton';

/**
 * A round placeholder must be round. `cn()` cannot see that `rounded-site-sm` is a radius, so the default and a
 * caller's `rounded-full` both survived and the stylesheet's order drew every avatar placeholder as a rounded square.
 */
describe('Skeleton radius', () => {
  it('uses the site radius by default', () => {
    expect(renderToStaticMarkup(<Skeleton className="h-4 w-9" />)).toContain('rounded-site-sm');
  });

  it("drops the default when the caller names a radius", () => {
    const html = renderToStaticMarkup(<Skeleton className="size-7 shrink-0 rounded-full" />);
    expect(html).toContain('rounded-full');
    expect(html).not.toContain('rounded-site-sm');
    expect(renderToStaticMarkup(<Skeleton className="size-9 rounded-site" />)).not.toContain('rounded-site-sm');
  });
});
