import { useQueryClient } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { useSession } from '@/components/Providers';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { api } from '@/lib/contract/client';
import { HttpError } from '@/lib/http';
import { BINGO_LIMITS, newSeed, type BingoSetup } from '@/lib/toolbox/bingo';
import {
  bingoSetApi,
  bingoSetsApi,
  createBingoSetApi,
  deleteBingoSetApi,
  leaveBingoSetApi,
  publicBingoSetsApi,
} from '@/lib/toolbox/bingo-sets.contract';
import { setName } from './bingo-labels';
import { addDeviceSet, deleteDeviceSet, deviceSets, isDeviceSet } from './bingo-library';

/** What can be done with a whole set, from its tile and from its page. Each says so when it could not be done. */
export function useSetActions() {
  const { t } = useTranslation('toolbox');
  const { data: session } = useSession();
  const confirm = useConfirm();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const refresh = async () => {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: [bingoSetsApi.path] }),
      queryClient.invalidateQueries({ queryKey: [publicBingoSetsApi.path] }),
    ]);
  };

  /** A new set, on the account when there is one and on this device otherwise. */
  const add = async (setup: BingoSetup): Promise<string | null> => {
    try {
      const id = session ? (await api(createBingoSetApi, { body: { setup } })).id : addDeviceSet(setup);
      if (id) {
        void refresh();
        return id;
      }
      toast.error(
        t('bingo-device-full', { defaultValue: 'This device has no room for another set. Delete one first.' }),
      );
    } catch (error) {
      toast.error(
        error instanceof HttpError && error.status === 409
          ? t('bingo-account-full', { defaultValue: 'Your account has no room for another set. Delete one first.' })
          : t('bingo-add-failed', { defaultValue: 'The set could not be made. Try again shortly.' }),
      );
    }
    return null;
  };

  const goTo = (id: string, replace = false) =>
    navigate({ to: '/tools/bingo/$id', params: { id }, search: {}, replace });

  const goHome = () => navigate({ to: '/tools/bingo', search: {} });

  const create = async (setup: BingoSetup) => {
    const id = await add({ ...setup, seed: newSeed() });
    if (id) await goTo(id);
  };

  /** The same cards under a new name, the copier's own. */
  const copyOf = async (setup: BingoSetup) => {
    const title = t('bingo-copy-of', { defaultValue: 'Copy of {{name}}', name: setName(t, setup.title) });
    const id = await add({ ...setup, title: title.slice(0, BINGO_LIMITS.title) });
    if (!id) return;
    await goTo(id);
    toast.success(t('bingo-copied', { defaultValue: 'You are now in your own copy' }));
  };
  const copy = async (id: string) => {
    try {
      const setup = isDeviceSet(id)
        ? deviceSets().find((set) => set.id === id)?.setup
        : (await api(bingoSetApi, { params: { id }, query: {} })).set?.setup;
      if (setup) await copyOf(setup);
    } catch {
      toast.error(t('bingo-open-failed', { defaultValue: 'The set could not be opened. Try again shortly.' }));
    }
  };

  /** Move sets from this device to the account. Answers with the last one's new id. */
  const keep = async (ids: readonly string[]): Promise<string | null> => {
    let last: string | null = null;
    for (const id of ids) {
      const set = deviceSets().find((other) => other.id === id);
      if (!set) continue;
      last = await add(set.setup);
      if (!last) return null;
      deleteDeviceSet(id);
    }
    return last;
  };

  /** Whether the set is gone. */
  const remove = async (id: string, title: string): Promise<boolean> => {
    const sure = await confirm({
      title: t('bingo-delete-ask', { defaultValue: 'Delete "{{name}}"?', name: setName(t, title) }),
      description: isDeviceSet(id)
        ? t('bingo-delete-device', { defaultValue: 'It is only on this device, so it cannot be brought back.' })
        : t('bingo-delete-shared', {
            defaultValue:
              'It goes for everyone it is shared with, its links stop working, and it cannot be brought back.',
          }),
      confirmLabel: t('bingo-delete', { defaultValue: 'Delete set' }),
      danger: true,
    });
    if (!sure) return false;
    try {
      if (isDeviceSet(id)) deleteDeviceSet(id);
      else await api(deleteBingoSetApi, { params: { id } });
      await refresh();
      return true;
    } catch {
      toast.error(t('bingo-delete-failed', { defaultValue: 'The set could not be deleted. Try again shortly.' }));
      return false;
    }
  };

  /** Whether the member is off the set. */
  const leave = async (id: string, title: string): Promise<boolean> => {
    if (!session) return false;
    const sure = await confirm({
      title: t('bingo-leave-ask', { defaultValue: 'Leave "{{name}}"?', name: setName(t, title) }),
      description: t('bingo-leave-note', { defaultValue: 'Its owner would have to invite you again.' }),
      confirmLabel: t('bingo-leave', { defaultValue: 'Leave set' }),
    });
    if (!sure) return false;
    try {
      await api(leaveBingoSetApi, { params: { id }, body: { userId: session.user.id } });
      await refresh();
      return true;
    } catch {
      toast.error(t('bingo-leave-failed', { defaultValue: 'You are still on the set. Try again shortly.' }));
      return false;
    }
  };

  return { create, copy, copyOf, keep, remove, leave, goTo, goHome, refresh };
}
