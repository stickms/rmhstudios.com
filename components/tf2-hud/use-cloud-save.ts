/**
 * Saving a signed-in HUD to the account: the explicit save (Ctrl+S) and the
 * background autosave share one code path (`lib/tf2-hud/cloud-save.ts`) so they cannot
 * disagree about what is dirty. Autosaves are marked so the server folds them into one history
 * entry instead of burying real versions under hundreds of keystroke saves.
 */

import { useCallback, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { useSession } from '@/components/Providers';
import { ApiError } from '@/lib/tf2-hud/api';
import { validateForCloud } from '@/lib/tf2-hud/cloud';
import { isSaving, saveToAccount } from '@/lib/tf2-hud/cloud-save';
import { useTf2HudPrefs } from '@/lib/tf2-hud/prefs';
import { useEditor } from '@/lib/tf2-hud/store';

const AUTOSAVE_DELAY = 4000;
const RETRY_DELAY = 15000;

export function useCloudSave() {
  const { t } = useTranslation('c-tf2-hud');
  const { data: session } = useSession();
  const signedIn = Boolean(session);

  /** Save the open HUD now. Returns false when there is nowhere to save to yet. */
  const save = useCallback(
    async (autosave: boolean): Promise<boolean> => {
      const s = useEditor.getState();
      if (!signedIn || !s.remoteId) return false;
      const problem = validateForCloud(s.overlay);
      if (problem) {
        if (!autosave) toast.error(problem);
        s.setSaveState('error');
        return true;
      }
      try {
        await saveToAccount({ autosave, onlyIfChanged: autosave || isSaving() });
        if (!autosave) toast.success(t('saved-account', { defaultValue: 'Saved to your account' }));
      } catch (e) {
        if (!autosave) {
          toast.error(
            e instanceof ApiError ? e.message : t('save-failed', { defaultValue: 'Could not save. Try again.' }),
          );
        }
      }
      return true;
    },
    [signedIn, t],
  );

  const enabled = useTf2HudPrefs((p) => p.cloudAutosave);
  const saveState = useEditor((s) => s.saveState);
  const overlay = useEditor((s) => s.overlay);
  const meta = useEditor((s) => s.meta);
  const remoteId = useEditor((s) => s.remoteId);

  useEffect(() => {
    if (!enabled || !signedIn || !remoteId) return;
    if (saveState !== 'dirty' && saveState !== 'error') return;
    const timer = setTimeout(() => void save(true), saveState === 'error' ? RETRY_DELAY : AUTOSAVE_DELAY);
    return () => clearTimeout(timer);
    // Every edit restarts the timer, so a save happens once typing pauses.
  }, [enabled, signedIn, remoteId, saveState, overlay, meta, save]);

  return {
    save,
    canQuickSave: signedIn && Boolean(remoteId),
  };
}
