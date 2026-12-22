/** What a button of the matchmaking screens is called: its own words, or what it does when it is a picture. */

import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { MVM_MISSIONS, MVM_TOURS } from '@/lib/tf2-game/client/flow/flow-state';
import type { FlowTarget } from '@/lib/tf2-game/client/flow/flow-scene';
import { findTf2Map, type Tf2Mode } from '@/lib/tf2-game/data/maps';

export function useFlowLabel(): (target: FlowTarget) => string {
  const { t } = useTranslation('c-tf2-game');
  return useCallback(
    (target) => {
      const a = target.action;
      // "View Maps" is written under every mode: say which.
      if (a.kind !== 'unfold' && /\p{L}{2,}/u.test(target.label)) return target.label;
      const modes: Record<Tf2Mode, string> = {
        cp_ad: t('flow_mode_ad', { defaultValue: 'Attack / Defense' }),
        cp: t('flow_mode_cp', { defaultValue: 'Control Points' }),
        ctf: t('flow_mode_ctf', { defaultValue: 'Capture the Flag' }),
        koth: t('flow_mode_koth', { defaultValue: 'King of the Hill' }),
        pl: t('flow_mode_payload', { defaultValue: 'Payload' }),
        arena: t('flow_mode_arena', { defaultValue: 'Arena' }),
      };
      switch (a.kind) {
        case 'find':
          return t('menu_find', { defaultValue: 'Find a game' });
        case 'open':
          return a.panel === 'casual'
            ? t('flow_casual', { defaultValue: 'Casual' })
            : t('flow_mvm', { defaultValue: 'Mann vs. Machine' });
        case 'mvm-mode':
          return a.mannUp ? t('flow_mann_up', { defaultValue: 'Mann Up' }) : t('flow_boot_camp', { defaultValue: 'Boot Camp' });
        case 'mvm-step':
          return a.step === 'missions' ? t('flow_next', { defaultValue: 'Next' }) : t('flow_back', { defaultValue: 'Back' });
        case 'tour':
          return MVM_TOURS[a.index]?.name ?? '';
        case 'mission':
          return MVM_MISSIONS[a.index]?.name ?? '';
        case 'mode':
          return a.mode === 'all' ? t('flow_modes_all', { defaultValue: 'Core game modes' }) : modes[a.mode];
        case 'map':
          return findTf2Map(a.map)?.title ?? a.map;
        case 'late':
          return t('flow_join_late', { defaultValue: 'Join a game in progress' });
        case 'unfold':
          return t('flow_view_maps', { defaultValue: 'View maps: {{mode}}', mode: modes[a.mode] });
        case 'scroll':
          return /up$/i.test(target.name) ? t('flow_scroll_up', { defaultValue: 'Scroll up' }) : t('flow_scroll_down', { defaultValue: 'Scroll down' });
        case 'save-maps':
          return t('flow_save_modes', { defaultValue: 'Save this selection' });
        case 'restore-maps':
          return t('flow_restore_modes', { defaultValue: 'Restore the saved selection' });
        case 'help':
          return a.index === null
            ? t('menu_close', { defaultValue: 'Close' })
            : /prev/i.test(target.name)
              ? t('flow_help_previous', { defaultValue: 'Previous tip' })
              : /next/i.test(target.name)
                ? t('flow_next', { defaultValue: 'Next' })
                : t('flow_help', { defaultValue: 'What is this?' });
        case 'queue':
          return t('flow_start_search', { defaultValue: 'Start searching' });
        case 'leave-queue':
          return t('flow_leave_queue', { defaultValue: 'Leave the queue' });
        case 'join':
          return t('flow_join_now', { defaultValue: 'Join now' });
        case 'close':
          return t('menu_close', { defaultValue: 'Close' });
        case 'return':
          return t('flow_back', { defaultValue: 'Back' });
        case 'command':
          return target.label || target.name;
        case 'started':
        case 'tick':
          return '';
        case 'request':
          switch (a.request) {
            case 'quit':
              return t('menu_quit', { defaultValue: 'Quit' });
            case 'resume':
              return t('resume', { defaultValue: 'Resume game' });
            case 'disconnect':
              return t('disconnect', { defaultValue: 'Disconnect' });
            case 'continue':
              return t('flow_continue', { defaultValue: 'Continue' });
            case 'back':
              return t('flow_back', { defaultValue: 'Back' });
            case 'unavailable':
              return t('flow_unavailable_name', { defaultValue: 'Not part of the test' });
          }
      }
    },
    [t],
  );
}
