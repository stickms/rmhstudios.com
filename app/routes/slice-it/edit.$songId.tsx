import { createFileRoute } from '@tanstack/react-router';
import { lazy, Suspense } from 'react';
import { EditorFrame } from '@features/slice-it/ui/editor/EditorFrame';
import { noindexHead } from '@/lib/seo';

/**
 * The Slice It chart editor.
 *
 * Design doc: `docs/slice-it-chart-editor.md` §2.
 *
 * Nested under `app/routes/slice-it.tsx`, which is a top-level layout route and
 * therefore full-screen — pages under `_site/` get the radial shell, and an
 * editor is not a page you read. That layout already supplies the `.slice-theme`
 * wrapper (the scoped `--slice-*` palette), the Outfit face and the toaster, so
 * this route supplies neither a second time.
 *
 * The editor is lazy because it is a canvas renderer plus a command stack that
 * nobody browsing the library needs in their entry chunk — the same reason
 * `/discord/*` keeps the Discord SDK out of the shared bundle.
 */
const ChartEditor = lazy(() =>
  import('@features/slice-it/ui/editor/ChartEditor').then((m) => ({ default: m.ChartEditor })),
);

export const Route = createFileRoute('/slice-it/edit/$songId')({
  // Auth-gated and unindexed. The song's own title is not used here: it would
  // need a loader on a route whose entire content is a client-side editor, and
  // the tab is for the person who opened it, not for a crawler.
  head: () => noindexHead('Chart editor — Slice It!'),
  component: EditorPage,
});

function EditorPage() {
  const { songId } = Route.useParams();
  return (
    // The editor's own frame (header, difficulty tabs, rail, toolbar) while the chunk lands. ChartEditor draws the same
    // frame while the song loads, so the two waits are one shape and nothing fades between them; the editor fades in
    // when the song is ready (ChartEditor's useArrival).
    <Suspense fallback={<EditorFrame />}>
      <ChartEditor songId={songId} />
    </Suspense>
  );
}
