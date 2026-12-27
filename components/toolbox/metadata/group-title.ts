import { useTranslation } from 'react-i18next';
import * as S from '@/lib/toolbox/metadata/session';
import type { FieldId } from '@/lib/toolbox/metadata/types';
import { familyLabel } from './copy';
import type { Metadata } from './use-metadata';

/** The name a group goes by: its album or show while its files agree on one, and otherwise its kind. */
export function useGroupTitle(m: Metadata, group: S.Group): string {
  const { t } = useTranslation('toolbox');
  const field: FieldId | null = group.family === 'audio' ? 'album' : group.family === 'video' ? 'show' : null;
  const name = field ? S.sharedValue(m.doc, m.files, group.files, field).value : '';
  return name || familyLabel(t, group.family);
}
