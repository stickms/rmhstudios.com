import { ArrowUp } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { isStartKey } from '@/lib/flyover/game/keys';
import type { BarProps } from '@/lib/flyover/game/ui';

/**
 * The control bar lying on the run-out's pad (Sprint 16, feature 22, FR-6; E27): the keys, the speed and the distance to
 * the finish, and the one ink primary of the view, Start. Real buttons in the `hud` plane posed with the pad (the drawing
 * layers are inert). While the start button has focus "faster" (Arrow Up, W) starts too, as the reference's "start up"
 * does: the game's other keys are bound only once a run is on. Strings arrive translated, in `labels`.
 */
export function StartBar({ labels, finish, speed, onStart }: BarProps) {
  const L = (key: string, fallback: string): string => labels[key] ?? fallback;
  return (
    <div className="fly-game-bar" role="group" aria-label={L('game-title', 'Spine Run')}>
      <ul className="fly-game-keys t-meta">
        <li>
          <kbd>{L('game-key-space', 'Space')}</kbd>
          <span>{L('game-key-hop', 'Hop')}</span>
        </li>
        <li>
          <kbd>{'← → A D'}</kbd>
          <span>{L('game-steer', 'Steer')}</span>
        </li>
        <li>
          <kbd>{'↑ W'}</kbd>
          <span>{L('game-key-faster', 'Faster')}</span>
        </li>
        <li>
          <kbd>{'↓ S'}</kbd>
          <span>{L('game-key-brake', 'Brake')}</span>
        </li>
      </ul>
      <p className="fly-game-stats t-meta">
        <span>{speed}</span>
        <span>{finish}</span>
      </p>
      <Button
        type="button"
        variant="primary"
        data-fly-game="start"
        aria-keyshortcuts="ArrowUp W"
        onClick={onStart}
        onKeyDown={(e) => {
          if (e.repeat || !isStartKey(e)) return;
          e.preventDefault();
          onStart();
        }}
      >
        <ArrowUp aria-hidden="true" />
        {L('game-start', 'Start')}
      </Button>
    </div>
  );
}
