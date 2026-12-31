/**
 * Saves the open HUD to the account. The dialog, Ctrl+S and the autosave all come here, one after the other: two at
 * once could put an older state over a newer one, and two first saves would make two HUDs.
 */

import { api } from './api';
import type { HudDetail, Visibility } from './api-types';
import { saveExisting, saveNew, type Progress } from './cloud';
import { useEditor } from './store';

let last: Promise<unknown> = Promise.resolve();
let running = 0;

/** A save is under way, or waits for one. */
export const isSaving = (): boolean => running > 0;

function inTurn<T>(job: () => Promise<T>): Promise<T> {
  running++;
  const mine = last.then(job).finally(() => {
    running--;
  });
  // The caller hears of a failure; the next save only waits for the end of this one.
  last = Promise.allSettled([mine]);
  return mine;
}

export interface SaveOptions {
  autosave?: boolean;
  /** Nothing is sent when the save before this one has taken all there is. */
  onlyIfChanged?: boolean;
  message?: string;
  /** What the author chose. Without it a HUD that is saved keeps its own, and a new one is private. */
  visibility?: Visibility;
  onProgress?: (p: Progress) => void;
}

/** Null when there was nothing to save. Throws what the server or the network says. */
export function saveToAccount(opts: SaveOptions = {}): Promise<HudDetail | null> {
  // The project it was asked for: another may be open by the time it is its turn.
  const { draftId } = useEditor.getState();
  return inTurn(async () => {
    const own = () => useEditor.getState().draftId === draftId;
    const { meta, overlay, remoteId, forkOfId, baseIndex, saveState } = useEditor.getState();
    if (!own() || (opts.onlyIfChanged && saveState === 'saved')) return null;
    useEditor.getState().setSaveState('saving');
    let detail: HudDetail;
    try {
      detail = remoteId
        ? await saveExisting(remoteId, meta, overlay, opts.message, opts.onProgress, opts.autosave)
        : await saveNew(
            meta,
            overlay,
            baseIndex?.source.commit ?? '',
            { visibility: opts.visibility ?? 'PRIVATE', forkOfId, message: opts.message },
            opts.onProgress,
          );
    } catch (error) {
      if (own()) useEditor.getState().setSaveState('error');
      throw error;
    }
    if (own()) {
      const now = useEditor.getState();
      now.markSaved({ id: detail.id, slug: detail.slug });
      // What was edited meanwhile, its name included, is still to be saved.
      if (now.overlay !== overlay || now.meta !== meta) now.setSaveState('dirty');
    }
    // The files are saved by now, whatever becomes of this.
    if (opts.visibility && opts.visibility !== detail.visibility)
      return api.update(detail.id, { visibility: opts.visibility });
    return detail;
  });
}
