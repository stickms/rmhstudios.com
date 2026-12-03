/**
 * EmojiKeyboard — the emoji grid Emoji Cinema's producer builds a movie title from.
 *
 * It is the site's own picker (`components/shared/EmojiPickerPanel`, Steel tokens, 44px cells on touch, search and
 * categories) in its Unicode-only mode: a movie title is a run of emoji characters, so custom-pack items are left out.
 * The glyphs are the platform's own, which is also what a Discord Activity needs: its CSP blocks the Twemoji CDN.
 */

import { lazy } from 'react';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { useTranslation } from 'react-i18next';

const EmojiPickerPanel = lazy(() => import('@/components/shared/EmojiPickerPanel'));

interface EmojiKeyboardProps {
  onSelect: (emoji: string) => void;
}

export default function EmojiKeyboard({ onSelect }: EmojiKeyboardProps) {
  const { t } = useTranslation('c-rmhbox');
  return (
    <div className="surface-field w-full overflow-hidden rounded-site" data-no-twemoji>
      <ArrivalSuspense
        fallback={
          <p className="p-4 text-center text-sm text-site-text-muted" role="status">
            {t('emoji-keyboard-loading', { defaultValue: 'Loading emoji…' })}
          </p>
        }
      >
        <EmojiPickerPanel unicodeOnly width="100%" height={320} onSelect={onSelect} />
      </ArrivalSuspense>
    </div>
  );
}
