import type { TFunction } from 'i18next';

/**
 * Spine Run's strings (Sprint 16, 22; namespace `flyover-game`, keys `game-…`), in the labels pattern: literal `t()` keys with
 * an English default, handed to the engine as `ctx.labels` by `boot.ts`; the game's components take them as props. The
 * templates (`{{time}}`, `{{px}}`, …) are filled by the game with numbers in the page's locale. The key names (Space, the
 * arrows, W A S D) are glyphs on the bar and are not strings.
 */
export function gameLabels(t: TFunction): Record<string, string> {
  const ns = 'flyover-game';
  return {
    'game-title': t('game-title', { ns, defaultValue: 'Spine Run' }),
    'game-start': t('game-start', { ns, defaultValue: 'Start' }),
    'game-steer': t('game-steer', { ns, defaultValue: 'Steer' }),
    'game-key-space': t('game-key-space', { ns, defaultValue: 'Space' }),
    'game-key-hop': t('game-key-hop', { ns, defaultValue: 'Hop' }),
    'game-key-left': t('game-key-left', { ns, defaultValue: 'Steer left' }),
    'game-key-right': t('game-key-right', { ns, defaultValue: 'Steer right' }),
    'game-key-faster': t('game-key-faster', { ns, defaultValue: 'Faster' }),
    'game-key-brake': t('game-key-brake', { ns, defaultValue: 'Brake' }),
    'game-key-quit': t('game-key-quit', { ns, defaultValue: 'End the run' }),
    'game-speed': t('game-speed', { ns, defaultValue: 'Speed {{speed}} px/s' }),
    'game-finish': t('game-finish', { ns, defaultValue: '{{px}} to the finish' }),
    'game-mute': t('game-mute', { ns, defaultValue: 'Mute' }),
    'game-unmute': t('game-unmute', { ns, defaultValue: 'Unmute' }),
    'game-close': t('game-close', { ns, defaultValue: 'Close' }),
    'game-again': t('game-again', { ns, defaultValue: 'Again' }),
    'game-time': t('game-time', { ns, defaultValue: 'Time' }),
    'game-started': t('game-started', { ns, defaultValue: 'Spine Run started' }),
    'game-fell': t('game-fell', { ns, defaultValue: 'Fell in a hole' }),
    'game-finished': t('game-finished', { ns, defaultValue: 'Finished in {{time}}. Grade {{grade}}.' }),
    'game-grade': t('game-grade', { ns, defaultValue: 'Grade' }),
    'game-result-time': t('game-result-time', { ns, defaultValue: 'Time' }),
    'game-best': t('game-best', { ns, defaultValue: 'Best {{time}}' }),
    'game-new-best': t('game-new-best', { ns, defaultValue: 'New best' }),
    'game-breakdown': t('game-breakdown', {
      ns,
      defaultValue: '{{nodes}} nodes + {{words}} words + {{jumps}} for jumps',
    }),
    'game-touch-left': t('game-touch-left', { ns, defaultValue: 'Steer left' }),
    'game-touch-right': t('game-touch-right', { ns, defaultValue: 'Steer right' }),
    'game-touch-hop': t('game-touch-hop', { ns, defaultValue: 'Hop' }),
    'game-touch-brake': t('game-touch-brake', { ns, defaultValue: 'Brake' }),
  };
}
