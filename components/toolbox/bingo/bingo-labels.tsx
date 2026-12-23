import { Globe, Link2, Lock, Users, type LucideIcon } from 'lucide-react';
import type { TFunction } from 'i18next';
import type { BingoVisibility } from '@/lib/toolbox/bingo-sets.contract';

/** The four levels as every bingo page names and draws them. */
export function visibilityLabels(
  t: TFunction<'toolbox'>,
): Record<BingoVisibility, { icon: LucideIcon; label: string; hint: string }> {
  return {
    PRIVATE: {
      icon: Lock,
      label: t('bingo-vis-private', { defaultValue: 'Private' }),
      hint: t('bingo-vis-private-hint', { defaultValue: 'You, and the people you let edit' }),
    },
    INVITED: {
      icon: Users,
      label: t('bingo-vis-invited', { defaultValue: 'Invited only' }),
      hint: t('bingo-vis-invited-hint', { defaultValue: 'Everyone you invite, to edit or to view' }),
    },
    UNLISTED: {
      icon: Link2,
      label: t('bingo-vis-unlisted', { defaultValue: 'Unlisted' }),
      hint: t('bingo-vis-unlisted-hint', { defaultValue: 'Anyone with the link can view' }),
    },
    PUBLIC: {
      icon: Globe,
      label: t('bingo-vis-public', { defaultValue: 'Public' }),
      hint: t('bingo-vis-public-hint', { defaultValue: 'Anyone can view, and it is listed under Public sets' }),
    },
  };
}

export const setName = (t: TFunction<'toolbox'>, title: string) =>
  title.trim() || t('bingo-untitled', { defaultValue: 'Untitled set' });
