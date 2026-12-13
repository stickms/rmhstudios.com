/**
 * The PDF viewer's chunk (it carries pdf.js), loaded when a page first needs it rather than with the page. Held in
 * state, not behind a Suspense boundary, so the page keeps drawing its own placeholder until the viewer is in, and the
 * viewer fades its pages in itself once the document is open (useArrival in PdfViewer).
 */
import { useEffect, useState, type ComponentType } from 'react';
import type { PdfViewerProps } from './PdfViewer';

type Viewer = ComponentType<PdfViewerProps>;

let loaded: Viewer | null = null;

export function usePdfViewer(): { Viewer: Viewer | null; failed: boolean; retry: () => void } {
  const [Viewer, setViewer] = useState<Viewer | null>(() => loaded);
  const [failed, setFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (Viewer) return;
    let live = true;
    setFailed(false);
    import('./PdfViewer').then(
      (m) => {
        loaded = m.default;
        if (live) setViewer(() => m.default);
      },
      () => {
        if (live) setFailed(true);
      },
    );
    return () => {
      live = false;
    };
  }, [Viewer, attempt]);
  return { Viewer, failed, retry: () => setAttempt((n) => n + 1) };
}
