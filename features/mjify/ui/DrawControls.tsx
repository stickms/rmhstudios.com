import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { DRAW_COLORS } from '../engine/constants';

interface DrawControlsProps {
  color: number;
  onColor: (index: number) => void;
  onReset: () => void;
  onBack: () => void;
}

export function DrawControls({ color, onColor, onReset, onBack }: DrawControlsProps) {
  const { t } = useTranslation('mjify');
  const names = [
    t('draw.black', { defaultValue: 'Black' }),
    t('draw.sky', { defaultValue: 'Sky' }),
    t('draw.charcoal', { defaultValue: 'Charcoal' }),
    t('draw.skin', { defaultValue: 'Skin' }),
    t('draw.brown', { defaultValue: 'Brown' }),
  ];
  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm text-site-text-muted">
        {t('draw.hint', { defaultValue: 'Draw on the canvas. Keys 1 to 5 pick the color.' })}
      </p>
      <div className="flex flex-wrap gap-3" role="group" aria-label={t('draw.colors', { defaultValue: 'Brush color' })}>
        {DRAW_COLORS.map((hex, index) => (
          <IconButton
            key={hex}
            variant="default"
            label={`${names[index]} (${index + 1})`}
            aria-pressed={color === index}
            onClick={() => onColor(index)}
            style={{ backgroundColor: `#${hex.toString(16).padStart(6, '0')}` }}
            className="aria-pressed:outline-2 aria-pressed:outline-offset-2 aria-pressed:outline-site-text"
            data-testid={`mjify-swatch-${index + 1}`}
          >
            <span className="sr-only">{names[index]}</span>
          </IconButton>
        ))}
      </div>
      <div className="flex flex-wrap gap-3">
        <Button onClick={onReset} data-testid="mjify-draw-reset">
          {t('draw.reset', { defaultValue: 'Reset' })}
        </Button>
        <Button onClick={onBack} data-testid="mjify-draw-back">
          {t('draw.back', { defaultValue: 'Back' })}
        </Button>
      </div>
    </div>
  );
}
