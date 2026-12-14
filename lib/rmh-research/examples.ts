/**
 * What a signed-out reader is shown in place of a member tool: a real result, made by the same engine from a real
 * paper, dated, with its licence. Never a description of what the tool might say, and never invented words.
 *
 * The passages example was made by `findPassages` (lib/rmh-research/passages) from the medicine fixture
 * (lib/rmh-research/__tests__/fixtures/passages/medicine.json), whose text is the paper's own under CC BY 4.0.
 * `examples.test.ts` runs the engine again and checks every sentence below is still among its results.
 */

export interface PassagesExample {
  label: string;
  doi: string;
  licence: string;
  licenceUrl: string;
  readOn: string;
  key: { text: string; section: string; page: number }[];
  limitations: { text: string; section: string; page: number; cue: 'limitation' | 'future' | 'uncertain' }[];
}

export const PASSAGES_EXAMPLE: PassagesExample = {
  label: 'Taheri et al. 2004',
  doi: '10.1371/journal.pmed.0010062',
  licence: 'CC BY 4.0',
  licenceUrl: 'https://creativecommons.org/licenses/by/4.0/',
  readOn: '2026-12-13',
  key: [
    {
      text: 'A U-shaped curvilinear association between sleep duration and BMI was observed.',
      section: 'Abstract',
      page: 1,
    },
    {
      text: 'Short sleep duration was associated with decreased leptin and increased ghrelin, changes that have also been observed in reaction to food restriction and weight loss and are typically associated with increased appetite.',
      section: 'Discussion',
      page: 4,
    },
    {
      text: 'When controlling for BMI, we found no significant correlation between insulin, glucose, or adiponectin levels and various measures of sleep duration.',
      section: 'Discussion',
      page: 6,
    },
  ],
  limitations: [
    {
      text: 'Measures of appetite were not included in the Wisconsin Sleep Cohort Study overnight protocol; therefore, a direct examination of the relationship between the observed hormone changes with sleep duration and alterations in appetite was not possible.',
      section: 'Discussion',
      page: 6,
      cue: 'limitation',
    },
    {
      text: 'Future studies need to examine the effect of regular short sleeping hours on appetite, food intake, and obesity.',
      section: 'Discussion',
      page: 7,
      cue: 'future',
    },
  ],
};
