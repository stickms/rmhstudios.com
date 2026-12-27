import { useCallback, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import * as S from '@/lib/toolbox/metadata/session';
import type { Picture } from '@/lib/toolbox/metadata/types';
import { coverFrom, pictureBlob } from './cover-image';
import type { Editing } from './use-metadata';

/** Setting, squaring and removing the cover of these files, all of them in one step. */
export function useCoverEdits({ apply, coverLimit: limit }: Editing, ids: readonly string[]) {
  const { t } = useTranslation('toolbox');
  const put = useCallback(
    async (file: Blob, square: boolean) => {
      try {
        const cover = await coverFrom(file, { limit, square });
        apply((d, all) => S.setCover(d, all, ids, cover));
      } catch {
        toast.error(t('md-cover-failed', { defaultValue: 'This browser cannot open that picture. Try a JPEG or PNG.' }));
      }
    },
    [apply, ids, limit, t],
  );
  return useMemo(
    () => ({
      set: (file: Blob) => void put(file, false),
      square: (cover: Picture) => void put(pictureBlob(cover), true),
      remove: () => apply((d, all) => S.setCover(d, all, ids, null)),
    }),
    [put, apply, ids],
  );
}
