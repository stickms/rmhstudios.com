/** The bar over the live game: where the player is, what the test plays, and picking a panel to edit. */

import { Code2, Crosshair, Expand, LogOut, SkipForward, Sparkles } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { findTf2LocalMap } from '@/lib/tf2-game/data/maps';
import { MVM_PHASES } from '@/lib/tf2-game/client/mvm-test';
import type { HudMvmPhase } from '@/lib/tf2-game/client/hud-state';
import { Btn, IconBtn, SelectField } from '../ui';
import { STAGE_ASPECTS, type StageAspect } from './LiveStage';

export interface LiveBarProps {
  status: string;
  waiting: readonly string[];
  /** The wait can be skipped now (in a queue, or a match is ready). */
  onSkip?: () => void;
  onLeave?: () => void;
  maps: readonly string[];
  map: string;
  onMap: (map: string) => void;
  aspect: StageAspect;
  onAspect: (aspect: StageAspect) => void;
  /** A Mann vs. Machine test is running: the part of the mission it stays on (null: all of it). */
  phase?: HudMvmPhase | null;
  onPhase: (phase: HudMvmPhase | null) => void;
  picking: boolean;
  onPick: () => void;
  picked: string | null;
  onCode: () => void;
  onAsk: () => void;
  onFullscreen?: () => void;
}

export default function LiveBar(p: LiveBarProps) {
  const { t } = useTranslation('c-tf2-hud');
  const phases: Record<HudMvmPhase, string> = {
    setup: t('live-phase-setup', { defaultValue: 'Before a wave' }),
    wave: t('live-phase-wave', { defaultValue: 'Wave' }),
    tank: t('live-phase-tank', { defaultValue: 'Tank' }),
    complete: t('live-phase-complete', { defaultValue: 'Wave complete' }),
  };
  return (
    <div className="shrink-0 border-b border-app-border bg-app-bg-subtle">
      <div className="flex flex-wrap items-center gap-2 px-3 py-2">
        <Btn size="sm" variant={p.picking ? 'primary' : 'secondary'} icon={Crosshair} aria-pressed={p.picking} onClick={p.onPick}>
          {t('live-pick', { defaultValue: 'Pick a panel' })}
        </Btn>
        {p.picked ? (
          <span className="flex min-w-0 items-center gap-1">
            <span className="max-w-40 truncate font-mono text-xs text-app-text" title={p.picked}>
              {p.picked}
            </span>
            <IconBtn icon={Code2} label={t('show-in-code', { defaultValue: 'Show in code' })} onClick={p.onCode} />
            <IconBtn
              icon={Sparkles}
              label={t('ask-ai-panel', { defaultValue: 'Ask the assistant about this panel' })}
              onClick={p.onAsk}
            />
          </span>
        ) : null}
        <span role="status" className="min-w-0 text-xs text-app-text-muted">
          {p.status}
        </span>
        {p.onSkip ? (
          <Btn size="sm" icon={SkipForward} onClick={p.onSkip}>
            {t('live-skip', { defaultValue: 'Skip the wait' })}
          </Btn>
        ) : null}
        <div className="ms-auto flex flex-wrap items-center gap-2">
          {p.phase !== undefined ? (
            <SelectField
              aria-label={t('live-phase', { defaultValue: 'Part of the mission' })}
              value={p.phase ?? ''}
              onChange={(e) => p.onPhase((e.target.value || null) as HudMvmPhase | null)}
              className="w-32 sm:w-40"
            >
              <option value="">{t('live-phase-all', { defaultValue: 'Whole mission' })}</option>
              {MVM_PHASES.map((x) => (
                <option key={x} value={x}>
                  {phases[x]}
                </option>
              ))}
            </SelectField>
          ) : null}
          <SelectField
            aria-label={t('live-map', { defaultValue: 'Test map' })}
            value={p.map}
            onChange={(e) => p.onMap(e.target.value)}
            className="w-32 sm:w-40"
          >
            <option value="">{t('live-map-auto', { defaultValue: 'Automatic map' })}</option>
            {p.maps.map((m) => (
              <option key={m} value={m}>
                {findTf2LocalMap(m)?.title ?? m}
              </option>
            ))}
          </SelectField>
          <SelectField
            aria-label={t('live-aspect', { defaultValue: 'Screen shape' })}
            value={p.aspect}
            onChange={(e) => p.onAspect(e.target.value as StageAspect)}
            className="w-28"
          >
            {STAGE_ASPECTS.map((a) => (
              <option key={a} value={a}>
                {a}
              </option>
            ))}
            <option value="fill">{t('live-aspect-fill', { defaultValue: 'Fill the pane' })}</option>
          </SelectField>
          {p.onFullscreen ? (
            <IconBtn icon={Expand} label={t('live-fullscreen', { defaultValue: 'Full screen' })} onClick={p.onFullscreen} />
          ) : null}
          {p.onLeave ? (
            <IconBtn icon={LogOut} label={t('live-leave', { defaultValue: 'Back to the main menu' })} onClick={p.onLeave} />
          ) : null}
        </div>
      </div>
      {p.waiting.length ? (
        <p role="status" className="border-t border-app-border px-3 py-1.5 text-xs text-app-warning">
          {t('live-waiting', {
            defaultValue: '{{files}} has a syntax error. The game keeps the last version that worked.',
            files: p.waiting.map((f) => f.slice(f.lastIndexOf('/') + 1)).join(', '),
          })}
        </p>
      ) : null}
    </div>
  );
}
