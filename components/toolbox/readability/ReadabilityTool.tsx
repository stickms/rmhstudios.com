import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AreaField } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { countText, easeBand, readability, type EaseBand } from '@/lib/toolbox/readability';

const SAMPLE = 'Readable writing is short and plain. Use common words. Keep sentences brief, and your reader will thank you. Long sentences that wander through subordinate clauses, qualifications and digressions tend to exhaust people before they reach the point.';

export function ReadabilityTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [text, setText] = useState(SAMPLE);
  const counts = useMemo(() => countText(text), [text]);
  const scores = useMemo(() => readability(counts), [counts]);
  const one = (n: number) => new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(n);
  const band = (b: EaseBand): string => {
    switch (b) {
      case 'very-easy':
        return t('read-very-easy', { defaultValue: 'Very easy: about age 11' });
      case 'easy':
        return t('read-easy', { defaultValue: 'Easy: about age 12' });
      case 'fairly-easy':
        return t('read-fairly-easy', { defaultValue: 'Fairly easy: about age 13' });
      case 'standard':
        return t('read-standard', { defaultValue: 'Plain English: ages 14 to 15' });
      case 'fairly-hard':
        return t('read-fairly-hard', { defaultValue: 'Fairly hard: ages 16 to 17' });
      case 'hard':
        return t('read-hard', { defaultValue: 'Hard: college level' });
      case 'very-hard':
        return t('read-very-hard', { defaultValue: 'Very hard: graduate level' });
    }
  };

  return (
    <ToolFrame slug="readability">
      <AreaField label={t('read-input', { defaultValue: 'Text to score' })} value={text} onChange={setText} rows={9} mono={false} />
      {scores ? (
        <>
          <ToolSection title={t('read-ease', { defaultValue: 'Reading ease' })}>
            <p className="t-title font-mono" aria-live="polite">
              {one(scores.fleschReadingEase)} <span className="t-body text-site-text-muted">{band(easeBand(scores.fleschReadingEase))}</span>
            </p>
          </ToolSection>
          <ToolSection title={t('read-grade', { defaultValue: 'School grade level' })}>
            <div>
              <ResultRow label={t('read-average', { defaultValue: 'Average of the five below' })} value={one(scores.averageGrade)} />
              <ResultRow label="Flesch–Kincaid" value={one(scores.fleschKincaidGrade)} />
              <ResultRow label="Gunning fog" value={one(scores.gunningFog)} />
              <ResultRow label="SMOG" value={one(scores.smog)} />
              <ResultRow label="Coleman–Liau" value={one(scores.colemanLiau)} />
              <ResultRow label={t('read-ari', { defaultValue: 'Automated readability' })} value={one(scores.automatedReadability)} />
            </div>
          </ToolSection>
          <ToolSection title={t('read-counts', { defaultValue: 'Counts' })}>
            <div>
              <ResultRow label={t('read-words', { defaultValue: 'Words' })} value={counts.words} />
              <ResultRow label={t('read-sentences', { defaultValue: 'Sentences' })} value={counts.sentences} />
              <ResultRow label={t('read-per-sentence', { defaultValue: 'Words per sentence' })} value={one(counts.words / counts.sentences)} />
              <ResultRow label={t('read-complex', { defaultValue: 'Long words (3+ syllables)' })} value={counts.complexWords} />
            </div>
          </ToolSection>
          <p className="t-meta">{t('read-note', { defaultValue: 'Scores are for English text and use an estimate of syllables, so treat them as a guide for comparing drafts.' })}</p>
        </>
      ) : (
        <p className="t-body text-site-text-muted">{t('read-empty', { defaultValue: 'Enter some text to score it.' })}</p>
      )}
    </ToolFrame>
  );
}
