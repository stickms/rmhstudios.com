import type { TFunction } from 'i18next';

/**
 * The featured objects' strings (Sprint 16, 11; namespace `flyover-marks`, keys `keycaps-…`): the kind each turntable's first
 * stub is labelled with, and the word before a question's answer count. Literal keys with an English default, handed to the
 * engine as `ctx.labels`.
 */
export function keycapsLabels(t: TFunction): Record<string, string> {
  return {
    'keycaps-feature-announcement': t('keycaps-feature-announcement', {
      ns: 'flyover-marks',
      defaultValue: 'Announcement',
    }),
    'keycaps-feature-qotd': t('keycaps-feature-qotd', { ns: 'flyover-marks', defaultValue: 'Question of the day' }),
    'keycaps-feature-answers': t('keycaps-feature-answers', { ns: 'flyover-marks', defaultValue: 'Answers' }),
  };
}
