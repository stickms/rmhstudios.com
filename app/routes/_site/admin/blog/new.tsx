/**
 * New Blog Post Route
 */

import { lazy } from 'react';
import { createFileRoute } from '@tanstack/react-router';
import { MDXEditorPending } from '@/components/admin/MDXEditorPending';
import { ArrivalSuspense } from '@/components/ui/arrive';

// The MDX editor bundles a markdown editor, live preview, and react-markdown —
// heavy and admin-only, so code-split it out of the shared bundle.
const MDXEditor = lazy(() => import('@/components/admin/MDXEditor').then((m) => ({ default: m.MDXEditor })));

// Admin gating lives once, in `/_site/admin/route.tsx`.
export const Route = createFileRoute('/_site/admin/blog/new')({
  head: () => ({
    meta: [{ title: 'Create Blog Post | Admin | RMH Studios' }],
  }),
  component: NewBlogPostPage,
});

function NewBlogPostPage() {
  return (
    <ArrivalSuspense
      fallback={<MDXEditorPending />}
    >
      <MDXEditor />
    </ArrivalSuspense>
  );
}
