import { useTranslation } from 'react-i18next';
import type { MarkKind } from '@/lib/wrapped/marks';

/** What each kind of mark is called on the week's strip and in the year. */
export function useKindNames(): Record<MarkKind, string> {
  const { t } = useTranslation('f-discovery');
  return {
    checkIns: t('mark-check-ins', { defaultValue: 'Check-ins' }),
    posts: t('mark-posts', { defaultValue: 'Posts' }),
    likes: t('mark-likes', { defaultValue: 'Likes' }),
    comments: t('mark-comments', { defaultValue: 'Comments' }),
    followers: t('mark-followers', { defaultValue: 'Followers' }),
    achievements: t('mark-achievements', { defaultValue: 'Achievements' }),
  };
}
