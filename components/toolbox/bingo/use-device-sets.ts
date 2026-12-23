import { useCallback, useEffect, useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { orFallback } from '@/lib/errors/settle';
import { readBingoHash } from '@/lib/toolbox/bingo';
import { deviceSets, importDeviceSet, importOldDrafts, type DeviceSet } from './bingo-library';

/** The sets on this device: null until it has been read, which is after the page is up. */
export function useDeviceSets() {
  const [sets, setSets] = useState<DeviceSet[] | null>(null);
  const reread = useCallback(() => setSets(deviceSets()), []);
  useEffect(() => {
    importOldDrafts();
    reread();
  }, [reread]);
  return { sets, reread };
}

/** Sends links from before a set had its own page, which carry it in the hash, to that page. Answers whether one is broken. */
export function useOldLinks(): boolean {
  const navigate = useNavigate();
  const [broken, setBroken] = useState(false);
  useEffect(() => {
    const follow = async () => {
      const link = readBingoHash(window.location.hash);
      if (!link) return;
      let id: string | null = link.id;
      if (link.packed) {
        const old = await orFallback(() => import('@/lib/toolbox/bingo-link'), null, { source: 'toolbox:bingo-link' });
        const setup = old?.unpackSetup(link.id);
        id = setup ? importDeviceSet(setup) : null;
      }
      if (!id) return setBroken(true);
      await navigate({
        to: '/tools/bingo/$id',
        params: { id },
        search: link.card === null ? {} : { card: link.card + 1 },
        replace: true,
      });
    };
    void follow();
    window.addEventListener('hashchange', follow);
    return () => window.removeEventListener('hashchange', follow);
  }, [navigate]);
  return broken;
}
