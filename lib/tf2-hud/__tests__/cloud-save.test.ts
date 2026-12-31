import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { HudDetail } from '../api-types';

const calls = vi.hoisted(() => ({ create: vi.fn(), update: vi.fn(), checkBlobs: vi.fn(), saveDraft: vi.fn() }));
vi.mock('../api', () => ({ api: calls }));
vi.mock('../local-drafts', () => ({
  DRAFT_CHANNEL: 'x',
  saveDraft: calls.saveDraft,
  loadTfAssets: async () => new Map(),
}));

import { isSaving, saveToAccount } from '../cloud-save';
import { startLocalAutosave, useEditor } from '../store';

const st = () => useEditor.getState();
const hud = (id: string, visibility = 'PUBLIC') => ({ id, slug: id, visibility }) as HudDetail;
const meta = { name: 'Flat', description: '', author: '', tags: ['dark'] };
/** An answer that comes when the test says so. */
function later<T>() {
  let give!: (v: T) => void;
  const promise = new Promise<T>((resolve) => (give = resolve));
  return { promise, give };
}

beforeEach(() => {
  vi.resetAllMocks();
  calls.checkBlobs.mockResolvedValue({ missing: [] });
  st().loadProject({ remoteId: 'h1', slug: 'h1', meta, overlay: new Map() });
  st().writeText('resource/ui/a.res', '"a" {}');
});

describe('saving to the account', () => {
  it('leaves who can see a HUD as it is, unless the author chose', async () => {
    calls.update.mockResolvedValue(hud('h1'));
    await saveToAccount();
    expect(calls.update).toHaveBeenCalledOnce();
    expect(calls.update.mock.calls[0]![1]).not.toHaveProperty('visibility');
    await saveToAccount({ visibility: 'UNLISTED' });
    expect(calls.update).toHaveBeenLastCalledWith('h1', { visibility: 'UNLISTED' });
  });

  it('a name changed while it saves is still to be saved', async () => {
    const answer = later<HudDetail>();
    calls.update.mockReturnValueOnce(answer.promise);
    const save = saveToAccount();
    await vi.waitFor(() => expect(calls.update).toHaveBeenCalled());
    st().setMeta({ name: 'Flatter' });
    answer.give(hud('h1'));
    await save;
    expect(st().saveState).toBe('dirty');
  });

  it('saves go one after the other, and the second sends nothing when the first had it all', async () => {
    const answer = later<HudDetail>();
    calls.update.mockReturnValueOnce(answer.promise);
    const first = saveToAccount({ message: 'mine' });
    const auto = saveToAccount({ autosave: true, onlyIfChanged: true });
    await vi.waitFor(() => expect(calls.update).toHaveBeenCalledOnce());
    expect(isSaving()).toBe(true);
    answer.give(hud('h1'));
    await first;
    expect(await auto).toBeNull();
    expect(calls.update).toHaveBeenCalledOnce();
    expect(isSaving()).toBe(false);
  });

  it('two first saves make one HUD', async () => {
    st().loadProject({ meta, overlay: new Map() });
    calls.create.mockResolvedValue(hud('new', 'PRIVATE'));
    calls.update.mockResolvedValue(hud('new', 'PRIVATE'));
    await Promise.all([saveToAccount(), saveToAccount()]);
    expect(calls.create).toHaveBeenCalledOnce();
    expect(calls.update.mock.calls[0]![0]).toBe('new');
  });

  it('an answer does not name another project that was opened meanwhile', async () => {
    const answer = later<HudDetail>();
    calls.update.mockReturnValueOnce(answer.promise);
    const save = saveToAccount();
    const waiting = saveToAccount();
    await vi.waitFor(() => expect(calls.update).toHaveBeenCalled());
    st().loadProject({ meta, overlay: new Map() });
    answer.give(hud('h1'));
    await save;
    expect(await waiting).toBeNull();
    expect(st().remoteId).toBeUndefined();
    expect(st().saveState).toBe('local');
  });

  it('a save that fails says so, and the next one goes', async () => {
    calls.update.mockRejectedValueOnce(new Error('503')).mockResolvedValue(hud('h1'));
    await expect(saveToAccount()).rejects.toThrow('503');
    expect(st().saveState).toBe('error');
    await saveToAccount({ onlyIfChanged: true });
    expect(st().saveState).toBe('saved');
  });

  it('files that are saved stay saved when only who sees them could not be set', async () => {
    calls.update.mockResolvedValueOnce(hud('h1')).mockRejectedValueOnce(new Error('409'));
    await expect(saveToAccount({ visibility: 'PRIVATE' })).rejects.toThrow('409');
    expect(st().saveState).toBe('saved');
  });

  it('the draft on this device learns which HUD it is', async () => {
    vi.useFakeTimers();
    vi.stubGlobal('document', { addEventListener() {}, removeEventListener() {} });
    vi.stubGlobal('window', { addEventListener() {}, removeEventListener() {} });
    st().loadProject({ draftId: 'd1', meta, overlay: new Map() });
    const stop = startLocalAutosave();
    try {
      st().markSaved({ id: 'h9' });
      await vi.advanceTimersByTimeAsync(1500);
      expect(calls.saveDraft).toHaveBeenCalledWith('d1', meta, expect.anything(), 'h9');
    } finally {
      stop();
      vi.unstubAllGlobals();
      vi.useRealTimers();
    }
  });
});

it('a new file does not empty the one that is there', () => {
  expect(st().createFile('resource/ui/a.res', '')).toBeNull();
  expect(st().readText('resource/ui/a.res')).toBe('"a" {}');
  st().deletePath('resource/ui/a.res');
  expect(st().createFile('resource/ui/a.res', 'x')).toBe('resource/ui/a.res');
});
