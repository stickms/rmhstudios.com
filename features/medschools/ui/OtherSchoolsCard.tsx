import { useTranslation } from 'react-i18next';
import { FlowList, type FlowListEdge } from './FlowList';

/**
 * The long list of other schools (they overlap a lot) as a bounded card that scrolls inside itself: a labelled,
 * keyboard-focusable region with a sticky header. The page never scrolls sideways and a swipe on the card stays on the card
 * (`overscroll-behavior: contain`). Nothing is drawn for no edges.
 */
export function OtherSchoolsCard({ edges }: { edges: readonly FlowListEdge[] }) {
  const { t } = useTranslation('medschools');
  if (edges.length === 0) return null;
  return (
    <div
      className="medapp-flowcard"
      role="region"
      aria-label={t('flows-card-label', { defaultValue: 'Other schools these members interviewed at' })}
      tabIndex={0}
    >
      <p className="medapp-flowcard__head">{t('flows-card-head', { defaultValue: 'Also interviewed at' })}</p>
      <FlowList edges={edges} />
    </div>
  );
}
