/**
 * 2.1 Worked out by RMH (FINAL.md section 8.3): what the data says about itself, in the stroke-alone hand with the
 * therefore sign. Every finding is computed (`lib/rmh-research/worked-out.ts`) from the paper's years and the
 * witnesses to its citation count, never written by hand. It says nothing when nothing is found.
 */
import { useTranslation } from 'react-i18next';
import type { Witness } from './notation';
import { Address, sectionId, Therefore } from './notation';
import { useFig } from './fig';
import { workedOut, type Finding } from '@/lib/rmh-research/worked-out';
import type { Work } from '@/lib/rmh-research/scholar/types';
import { useWorkTime } from './work-data';

function FindingText({ f }: { f: Finding }) {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  switch (f.kind) {
    case 'citing-before':
      return (
        <>
          {t('rr-wk-wo-before', {
            defaultValue: '{{n}} of the works that cite it are dated {{from}} to {{to}}, before it was published in {{year}}. The index probably misdates them, so they are shown as found.',
            n: fig(f.count),
            from: f.from,
            to: f.to,
            year: f.year,
          })}{' '}
          <a className="wk-how" href={`#${sectionId('5')}`}>
            {t('rr-wk-wo-before-how', { defaultValue: 'Its time' })}
          </a>
        </>
      );
    case 'references-after':
      return (
        <>
          {t('rr-wk-wo-after', {
            defaultValue: '{{n}} of its {{total}} references are dated after {{year}}, the latest in {{latest}}. They are probably matching errors in the index.',
            n: fig(f.count),
            total: fig(f.total),
            year: f.year,
            latest: f.latest,
          })}{' '}
          <a className="wk-how" href={`#${sectionId('3')}`}>
            {t('rr-wk-wo-after-how', { defaultValue: 'References' })}
          </a>
        </>
      );
    case 'spread':
      return (
        <>
          {t('rr-wk-wo-spread', {
            defaultValue: 'Its citation counts differ by up to {{n}}. The largest is witness {{high}}, the smallest witness {{low}}.',
            n: fig(f.spread),
            high: f.high,
            low: f.low,
          })}{' '}
          <a className="wk-how" href={`#${sectionId('1.2')}`}>
            {t('rr-wk-wo-spread-how', { defaultValue: 'The counts' })}
          </a>
        </>
      );
  }
}

export function WorkedOut({ work, witnesses }: { work: Work; witnesses: readonly Witness[] }) {
  const { t } = useTranslation('c-rmh-research');
  const time = useWorkTime(work);
  const full = time.q.data?.mode === 'full' ? time.q.data : null;
  const findings = workedOut({
    year: work.year,
    citing: full?.citing ?? null,
    references: full?.references ?? null,
    witnesses: witnesses.map((w) => ({ siglum: w.siglum, value: w.value })),
  });
  const title = t('rr-wk-worked', { defaultValue: 'Worked out by RMH' });
  // The wrapper is always there: its arrival is what starts the time's load, and it holds nothing when nothing is found.
  if (!findings.length) return <div ref={time.ref} />;
  return (
    <div ref={time.ref}>
    <section id={sectionId('2.1')} className="wk-worked" aria-labelledby="wk-worked-h">
      <div className="rr-addressed">
        <Address n="2.1" title={title} />
        <h2 id="wk-worked-h" className="wk-h">
          <Therefore silent /> {title}
        </h2>
      </div>
      <ul className="wk-worked__list rr-hand-worked-list">
        {findings.map((f) => (
          <li key={f.kind} className="rr-hand-worked">
            <FindingText f={f} />
          </li>
        ))}
      </ul>
    </section>
    </div>
  );
}
