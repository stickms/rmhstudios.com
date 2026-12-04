import { Suspense } from 'react';
import { LazyComposeModal } from '@/components/feed/compose-modal-chunk';

// The composer loads only when a signed-in viewer presses Post.
const ComposeModal = LazyComposeModal;

/** The feed composer with a vibe already attached (pinned to a version). Mount it to open it. */
export function VibePostComposer({
  vibe,
  onClose,
  onPosted,
}: {
  vibe: {
    slug: string;
    versionId: string;
    title: string;
  };
  onClose: () => void;
  onPosted?: () => void;
}) {
  return (
    <Suspense fallback={null}>
      <ComposeModal open initialVibe={vibe} onClose={onClose} onPosted={onPosted} />
    </Suspense>
  );
}
