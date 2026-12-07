/**
 * A post that cannot load or render over the world (its chunk failed after a deploy, a reader gone offline, a throw in
 * the thread) shows an error inside the panel, with Try again and Close, under its own boundary: the error never
 * reaches the world's boundary (WorldHost), so the world and the post's entry stay. The repo has no DOM library, so the
 * catch is checked on the boundary itself and the wiring by its source.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k }),
}));
vi.mock('@/lib/client-errors', () => ({ reportClientError: vi.fn() }));

const { SilentErrorBoundary } = await import('@/components/errors/SilentErrorBoundary');
const { WorldPostError } = await import('../WorldPost');
const { reportClientError } = await import('@/lib/client-errors');

describe('a post that fails over the world', () => {
  it('shows the error inside the panel, with Try again and Close', () => {
    const html = renderToString(<WorldPostError onRetry={() => {}} onClose={() => {}} />);
    expect(html).toContain('role="alert"');
    expect(html).toContain('Could not load this post');
    expect(html).toContain('Try again');
    expect(html).toContain('Close');
  });

  it('is caught by the panel’s own boundary, reported, and drawn in its place', () => {
    const onRetry = vi.fn();
    const fallback = <WorldPostError onRetry={onRetry} onClose={() => {}} />;
    const boundary = new SilentErrorBoundary({ children: null, label: 'world-post', fallback });
    boundary.state = SilentErrorBoundary.getDerivedStateFromError();
    expect(boundary.render()).toBe(fallback);
    boundary.componentDidCatch(new Error('chunk failed'), { componentStack: '' });
    expect(reportClientError).toHaveBeenCalledWith(expect.any(Error), expect.objectContaining({ source: 'silent-boundary:world-post' }));
  });

  it('wraps the post page inside the panel, and Try again imports the chunk afresh under a new boundary', () => {
    const src = readFileSync(join(__dirname, '../WorldPost.tsx'), 'utf8');
    expect(src).toMatch(
      /<SilentErrorBoundary\s+key=\{attempt\}\s+label="world-post"\s+fallback=\{<WorldPostError onRetry=\{retry\} onClose=\{onClose\} \/>\}\s*>\s*<ArrivalSuspense[\s\S]*<PostDetail/,
    );
    expect(src).toMatch(/const retry = useCallback\(\(\) => \{\s*PostDetail = lazy\(loadPostDetail\);\s*setAttempt\(\(n\) => n \+ 1\);/);
  });
});
