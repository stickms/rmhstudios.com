import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Eye, EyeOff } from 'lucide-react';
import { MenuItem, MenuLabel } from '@/components/ui/menu';
import { toast } from '@/lib/toast';
import { Select } from '@/components/ui/select';
import { useSession } from '@/components/Providers';
import { useIdleReady } from '@/hooks/useIdleReady';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import type { WatchKind, WatchLevel } from '@/lib/discovery/schema';
import { api } from '@/lib/contract/client';
import { getDiscoveryWatchApi, setDiscoveryWatchApi } from '@/lib/discovery/discovery.contract';

/**
 * The caller's watch level for one target, read after idle (Steel M9), and a `change` that saves optimistically and
 * rolls back with a toast. `level` is null until it has loaded (or for a signed-out viewer).
 */
function useWatchLevel(kind: WatchKind, targetId: string) {
  const { t } = useTranslation('f-discovery');
  const { data: session } = useSession();
  const idle = useIdleReady();
  const [level, setLevel] = useState<WatchLevel | null>(null);
  const on = !!session && idle;

  useEffect(() => {
    if (!on) return;
    let live = true;
    api(getDiscoveryWatchApi, {
      query: {
        kind,
        targetId,
      },
      retries: 0,
    })
      .then((d) => live && setLevel(d.level))
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [on, kind, targetId]);

  const change = async (next: WatchLevel) => {
    const prev = level;
    if (!prev || next === prev) return;
    setLevel(next);
    const ok = await api(setDiscoveryWatchApi, {
      body: {
        kind,
        targetId,
        level: next,
      },
    }).then(
      () => true,
      () => false,
    );
    if (!ok) {
      setLevel(prev);
      toast.error(
        t('watch-failed', {
          defaultValue: 'Could not change your watch setting.',
        }),
      );
    }
  };
  return { level: on ? level : null, change };
}

/**
 * The watch level as three radio rows of an `AnchoredMenu`, under a "Watch" heading, for a page that gathers its
 * following controls into one "More" menu (the community head). Nothing until the level has loaded.
 */
export function WatchMenuItems({ kind, targetId }: { kind: WatchKind; targetId: string }) {
  const { t } = useTranslation('f-discovery');
  const { level, change } = useWatchLevel(kind, targetId);
  if (!level) return null;
  return (
    <>
      <MenuLabel>{t('watch-label', { defaultValue: 'Watch level' })}</MenuLabel>
      <MenuItem icon={EyeOff} checked={level === 'nothing'} onSelect={() => void change('nothing')}>
        {t('watch-nothing', { defaultValue: 'Not watching' })}
      </MenuItem>
      <MenuItem icon={Eye} checked={level === 'important'} onSelect={() => void change('important')}>
        {t('watch-important', { defaultValue: 'Important only' })}
      </MenuItem>
      <MenuItem icon={Eye} checked={level === 'all'} onSelect={() => void change('all')}>
        {t('watch-all', { defaultValue: 'Everything' })}
      </MenuItem>
    </>
  );
}

/** A7 · Watch level picker (Not watching / Important only / Everything). Signed-in only, after idle. */
export function WatchControl({ kind, targetId }: { kind: WatchKind; targetId: string }) {
  const { t } = useTranslation('f-discovery');
  const { level, change } = useWatchLevel(kind, targetId);
  // Steel M9: the picker appears after idle and a fetch.
  const arrival = useArrival(!!level);

  if (!level) return null;

  return (
    <span className={cn('inline-flex items-center gap-1.5', arrival)}>
      <Eye className="h-4 w-4 text-site-text-muted" aria-hidden />
      <Select
        controlSize="sm"
        value={level}
        onChange={(e) => void change(e.target.value as WatchLevel)}
        aria-label={t('watch-label', {
          defaultValue: 'Watch level',
        })}
        className="w-auto"
      >
        <option value="nothing">
          {t('watch-nothing', {
            defaultValue: 'Not watching',
          })}
        </option>
        <option value="important">
          {t('watch-important', {
            defaultValue: 'Important only',
          })}
        </option>
        <option value="all">
          {t('watch-all', {
            defaultValue: 'Everything',
          })}
        </option>
      </Select>
    </span>
  );
}
