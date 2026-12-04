import { Button } from '@/components/ui/button';
import type { Labels, ResultView } from '@/lib/flyover/game/ui';

/**
 * The finish card (Sprint 16, feature 22, FR-6; E27): after a finish the time, the grade, the breakdown line and the best
 * time on this device; after a fall the words "Fell in a hole". "Again" is the one ink primary and takes focus when the card
 * arrives; "Close" and Escape end the game's turn and give focus back. It is an overlay (the only raised surface, R1), in
 * the hud layer, so it is neither inert nor hidden.
 */
export function FinishCard({
  labels,
  result,
  onAgain,
  onClose,
}: {
  labels: Labels;
  result: ResultView;
  onAgain: () => void;
  onClose: () => void;
}) {
  const L = (key: string, fallback: string): string => labels[key] ?? fallback;
  return (
    <div
      className="fly-game-card surface-overlay"
      role="group"
      aria-label={result.fell ? L('game-fell', 'Fell in a hole') : L('game-title', 'Spine Run')}
      onKeyDown={(e) => {
        if (e.key !== 'Escape') return;
        e.preventDefault();
        onClose();
      }}
    >
      {result.fell ? (
        <p className="t-heading">{L('game-fell', 'Fell in a hole')}</p>
      ) : (
        <>
          <p className="fly-game-grade t-title" aria-label={`${L('game-grade', 'Grade')} ${result.grade}`}>
            {result.grade}
          </p>
          <p className="t-label">
            {L('game-result-time', 'Time')} <span dir="ltr">{result.time}</span>
          </p>
          <p className="t-body">{result.breakdown}</p>
          <p className="t-meta">{result.newBest ? L('game-new-best', 'New best') : result.best}</p>
        </>
      )}
      <div className="fly-game-actions">
        <Button type="button" variant="primary" autoFocus onClick={onAgain}>
          {L('game-again', 'Again')}
        </Button>
        <Button type="button" onClick={onClose}>
          {L('game-close', 'Close')}
        </Button>
      </div>
    </div>
  );
}
