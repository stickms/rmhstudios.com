/** How a keyword or topic pick is named on the topics page and in the member's watches: its kind, then its name. */
import { useTranslation } from 'react-i18next';
import type { TopicPickRef } from '@/lib/rmh-research/topics.contract';

const NS = 'c-rmh-research';

export function useKindName() {
  const { t } = useTranslation(NS);
  return (kind: TopicPickRef['kind']) => (kind === 'keyword' ? t('rr-tp-keyword', { defaultValue: 'Keyword' }) : t('rr-tp-topic', { defaultValue: 'Topic' }));
}

export function PickNames({ picks }: { picks: readonly (TopicPickRef & { name: string })[] }) {
  const kind = useKindName();
  return (
    <>
      {picks.map((p, i) => (
        <span key={p.id}>
          {i > 0 ? ' + ' : ''}
          <span className="tp-match-kind">{kind(p.kind)}</span> <bdi className="rr-src">{p.name}</bdi>
        </span>
      ))}
    </>
  );
}
