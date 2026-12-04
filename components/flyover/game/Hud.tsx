import { Volume2, VolumeX, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import type { Labels } from '@/lib/flyover/game/ui';

/**
 * The run's hud (Sprint 16, feature 22, FR-6; E27): the timer top-start, the square mute and close buttons top-end, each
 * 16 px plus the safe area off its edge (`game.css`). The timer's text is written straight to its node by the run, ten times
 * a second, so no render happens in the game's frames; `time` supplies the text a fresh mount starts with.
 */
export function Hud({
  labels,
  muted,
  time,
  onMute,
  onClose,
}: {
  labels: Labels;
  muted: boolean;
  time: () => string;
  onMute: () => void;
  onClose: () => void;
}) {
  const L = (key: string, fallback: string): string => labels[key] ?? fallback;
  return (
    <>
      <div className="fly-game-time t-label" data-fly-box="0">
        <span
          role="timer"
          aria-label={L('game-time', 'Time')}
          dir="ltr"
          data-fly-game="time"
          ref={(el) => {
            if (el) el.textContent = time();
          }}
        />
      </div>
      <div className="fly-game-tools" data-fly-box="1">
        <Button
          type="button"
          size="icon"
          aria-label={muted ? L('game-unmute', 'Unmute') : L('game-mute', 'Mute')}
          aria-pressed={muted}
          onClick={onMute}
        >
          {muted ? <VolumeX aria-hidden="true" /> : <Volume2 aria-hidden="true" />}
        </Button>
        <Button type="button" size="icon" aria-label={L('game-close', 'Close')} onClick={onClose}>
          <X aria-hidden="true" />
        </Button>
      </div>
    </>
  );
}
