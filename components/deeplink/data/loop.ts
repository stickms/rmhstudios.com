/** The co-scientist's loop: five movements, used on the front page and the co-scientist page. */
import { useTranslation } from 'react-i18next';

export interface LoopStage {
  id: 'hypothesis' | 'protocol' | 'simulation' | 'analysis' | 'report';
  name: string;
  line: string;
  detail: string;
  human: string;
}

export function useLoop(): LoopStage[] {
  const { t } = useTranslation('c-deeplink');
  return [
    {
      id: 'hypothesis',
      name: t('loop.hypothesis.name', { defaultValue: 'Hypothesis' }),
      line: t('loop.hypothesis.line', { defaultValue: 'A claim precise enough to be wrong.' }),
      detail: t('loop.hypothesis.detail', {
        defaultValue:
          'It turns a question (“will this decoder hold up for a week?”) into a prediction with a number, a comparison and the result that would refute it, and lists the prior work it rests on.',
      }),
      human: t('loop.hypothesis.human', { defaultValue: 'A researcher chooses which hypotheses are worth testing.' }),
    },
    {
      id: 'protocol',
      name: t('loop.protocol.name', { defaultValue: 'Protocol' }),
      line: t('loop.protocol.line', { defaultValue: 'Decide the analysis before seeing the data.' }),
      detail: t('loop.protocol.detail', {
        defaultValue:
          'It drafts the design: conditions, sample size from the expected effect and its variance, the split between calibration and evaluation data, the primary metric, and the analysis code, frozen before any data arrive.',
      }),
      human: t('loop.protocol.human', {
        defaultValue: 'Any protocol involving people is reviewed and approved by a human team and the bodies it answers to.',
      }),
    },
    {
      id: 'simulation',
      name: t('loop.simulation.name', { defaultValue: 'Simulation' }),
      line: t('loop.simulation.line', { defaultValue: 'Fail in silico first.' }),
      detail: t('loop.simulation.detail', {
        defaultValue:
          'It runs the frozen protocol on simulated data with known ground truth: does the analysis recover a planted effect, and does it stay quiet when there is none? Power and false-positive rates come from these runs.',
      }),
      human: t('loop.simulation.human', { defaultValue: 'A researcher signs off the simulation assumptions.' }),
    },
    {
      id: 'analysis',
      name: t('loop.analysis.name', { defaultValue: 'Analysis' }),
      line: t('loop.analysis.line', { defaultValue: 'Run the frozen code. Then audit it.' }),
      detail: t('loop.analysis.detail', {
        defaultValue:
          'It executes the registered analysis on the real data, then the dataset and metric audit: leakage, circularity, chance levels, and every deviation from the protocol, logged.',
      }),
      human: t('loop.analysis.human', { defaultValue: 'Raw neural data stay with the lab; the co-scientist works on what the lab releases to it.' }),
    },
    {
      id: 'report',
      name: t('loop.report.name', { defaultValue: 'Report' }),
      line: t('loop.report.line', { defaultValue: 'Every number with its interval.' }),
      detail: t('loop.report.detail', {
        defaultValue:
          'It drafts the write-up: confirmatory and exploratory results kept apart, intervals on every estimate, the nulls reported, and the next hypothesis the result suggests.',
      }),
      human: t('loop.report.human', { defaultValue: 'A human author edits, signs and answers for it.' }),
    },
  ];
}
