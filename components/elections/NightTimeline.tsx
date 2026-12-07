import { useTranslation } from 'react-i18next';
import type { ElectionEvent } from '@/lib/elections/events';
import { useArrivingKeys } from '@/components/ui/arrive';

const KIND_WORD: Record<ElectionEvent['kind'], string> = {
  call: 'Call',
  flip: 'Flip',
  'lead-change': 'Lead change',
  'polls-closed': 'Polls closed',
  clinch: 'Control',
  news: 'News',
};

/** Wire priority by event weight: a flash is a called race that moves control, a bulletin a statewide call, advisory the rest. */
export function eventTag(importance: ElectionEvent['importance']): 'flash' | 'bulletin' | 'advisory' {
  return importance >= 3 ? 'flash' : importance === 2 ? 'bulletin' : 'advisory';
}

/**
 * The night as it happened, set as wire takes, newest first: a dateline (time), a priority tag (FLASH, BULLETIN,
 * ADVISORY), the text, and a five-bar end-of-take mark that fills with the priority. A take that arrived while the
 * page was open carries a NEW tag, so the change is in the words and not only in the motion.
 */
export function NightTimeline({
  events,
  onSelectState,
}: {
  events: ElectionEvent[];
  onSelectState: (postal: string) => void;
}) {
  const { t } = useTranslation('c-elections');
  const rows = [...events]
    .filter((e) => e.kind !== 'news')
    .reverse()
    .slice(0, 60);
  const isNew = useArrivingKeys(rows.map((e) => e.id));
  if (!rows.length) {
    return (
      <p className="nw-empty">
        {t('timeline.empty', {
          defaultValue: 'The night starts here — calls, flips and closing polls land as they happen.',
        })}
      </p>
    );
  }
  const tagWord = {
    flash: t('wire.flash', { defaultValue: 'FLASH' }),
    bulletin: t('wire.bulletin', { defaultValue: 'BULLETIN' }),
    advisory: t('wire.advisory', { defaultValue: 'ADVISORY' }),
  };
  return (
    <ol className="nw-takes" aria-label={t('timeline.label', { defaultValue: 'Election night timeline' })}>
      {rows.map((e) => {
        const tag = eventTag(e.importance);
        return (
          <li key={e.id} className="nw-take" data-tag={tag}>
            <time className="nw-take__time" dateTime={new Date(e.at).toISOString()}>
              {new Date(e.at).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}
            </time>
            <p className="nw-take__body">
              <span className="nw-tag">
                {tagWord[tag]}
                {isNew(e.id) ? ` · ${t('wire.new', { defaultValue: 'NEW' })}` : ''}
              </span>{' '}
              <span className="nw-kind">{KIND_WORD[e.kind]}.</span>{' '}
              {e.state ? (
                <button type="button" className="el-linkbtn" onClick={() => onSelectState(e.state!)}>
                  {e.text}
                </button>
              ) : (
                e.text
              )}
            </p>
            <span className="nw-bars" aria-hidden data-n={e.importance === 3 ? 5 : e.importance === 2 ? 3 : 1} />
          </li>
        );
      })}
    </ol>
  );
}
