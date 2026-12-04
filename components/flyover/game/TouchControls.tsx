import { ArrowDown, ArrowLeft, ArrowRight, ChevronsUp } from 'lucide-react';
import type { ReactNode } from 'react';
import { Button } from '@/components/ui/button';
import type { Action } from '@/lib/flyover/game/keys';
import type { Labels } from '@/lib/flyover/game/ui';

type TouchAction = Exclude<Action, 'quit'>;

/**
 * The four on-screen controls for a coarse pointer (Sprint 16, feature 22, FR-6): steer left and right in the lower start
 * corner, hop and brake in the upper end corner under the mute and close buttons, each 44 px (the Button's touch size). They
 * are held, not clicked: a press sets the flag, a lift or a cancel clears it. The globe's and the pill's lanes are outside
 * these corners (`game.css`).
 */
export function TouchControls({
  labels,
  onTouch,
}: {
  labels: Labels;
  onTouch: (action: TouchAction, down: boolean) => void;
}) {
  const L = (key: string, fallback: string): string => labels[key] ?? fallback;
  const hold = (action: TouchAction, label: string, icon: ReactNode) => (
    <Button
      type="button"
      size="icon"
      className="fly-game-hold"
      aria-label={label}
      onPointerDown={(e) => {
        e.preventDefault();
        e.currentTarget.setPointerCapture(e.pointerId);
        onTouch(action, true);
      }}
      onPointerUp={() => onTouch(action, false)}
      onPointerCancel={() => onTouch(action, false)}
      onLostPointerCapture={() => onTouch(action, false)}
      onContextMenu={(e) => e.preventDefault()}
    >
      {icon}
    </Button>
  );
  return (
    <>
      <div className="fly-game-steer" data-fly-box="2">
        {hold('left', L('game-touch-left', 'Steer left'), <ArrowLeft aria-hidden="true" />)}
        {hold('right', L('game-touch-right', 'Steer right'), <ArrowRight aria-hidden="true" />)}
      </div>
      <div className="fly-game-act" data-fly-box="3">
        {hold('hop', L('game-touch-hop', 'Hop'), <ChevronsUp aria-hidden="true" />)}
        {hold('brake', L('game-touch-brake', 'Brake'), <ArrowDown aria-hidden="true" />)}
      </div>
    </>
  );
}
