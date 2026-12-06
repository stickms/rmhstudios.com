import { Sparkles, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { Switch } from '@/components/ui/switch';
import type { Mjify } from './useMjify';

export function Controls({ mj }: { mj: Mjify }) {
  const { t } = useTranslation('mjify');
  const ready = mj.state === 'ready';
  const ids = mj.engine?.presets.BUILTIN_PRESETS ?? [];
  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-1.5">
        <Label htmlFor="mjify-preset">{t('preset', { defaultValue: 'Preset' })}</Label>
        <div className="flex items-center gap-2">
          <Select
            id="mjify-preset"
            data-testid="mjify-preset"
            containerClassName="min-w-0 flex-1"
            disabled={!ready}
            value={mj.current?.id ?? ''}
            onChange={(e) => void mj.selectPreset(e.target.value)}
          >
            {mj.current === null ? <option value="">{t('loading', { defaultValue: 'Loading…' })}</option> : null}
            {ids.map((ref) => (
              <option key={ref.id} value={ref.id}>
                {ref.name}
              </option>
            ))}
            {mj.userPresets.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </Select>
          {mj.current && !mj.current.builtin ? (
            <IconButton
              icon={Trash2}
              label={t('delete', { defaultValue: 'Delete preset' })}
              disabled={!ready}
              onClick={() => void mj.deleteSelected()}
              data-testid="mjify-delete"
            />
          ) : null}
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-4">
        <Button variant="primary" disabled={!ready} onClick={mj.play} data-testid="mjify-play">
          {t('play', { defaultValue: 'Play' })}
        </Button>
        <span className="flex items-center gap-2">
          <Switch
            id="mjify-reverse-switch"
            aria-labelledby="mjify-reverse-label"
            checked={mj.reverse}
            disabled={!ready}
            onCheckedChange={mj.setReverse}
            data-testid="mjify-reverse"
          />
          <span id="mjify-reverse-label" className="text-sm font-medium text-site-text">
            {t('reverse', { defaultValue: 'Reverse' })}
          </span>
        </span>
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <Button disabled={!ready} onClick={() => void mj.saveGif()} data-testid="mjify-gif">
          {t('saveGif', { defaultValue: 'Save GIF' })}
        </Button>
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <Button disabled={!ready} onClick={mj.openDialog} data-testid="mjify-new">
          {t('newImage', { defaultValue: 'MJify an image' })}
        </Button>
        {mj.firstUse && ready ? (
          <Badge>
            <Sparkles aria-hidden />
            {t('tryIt', { defaultValue: 'Try it' })}
          </Badge>
        ) : null}
        <Button disabled={!ready} onClick={mj.startDraw} data-testid="mjify-draw">
          {t('draw.button', { defaultValue: 'Draw' })}
        </Button>
      </div>
    </div>
  );
}
