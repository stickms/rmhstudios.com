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

/**
 * "Papers like this one" for Taheri et al. 2004 (W2130357926), as the related strand ranks it: OpenAlex's related
 * list, each row's references in common with the paper counted against its 39 references. Made from the OpenAlex
 * records in `__tests__/fixtures/cosci/` (CC0), read 13 Dec 2026; `examples.test.ts` recounts it from them. One of
 * the ten related ids (W6902518206) did not resolve, so nine were found.
 */
export interface NeighboursExample {
  readOn: string;
  seed: { id: string; label: string; refs: number };
  rows: { id: string; title: string; year: number; citedBy: number; sharedRefs: number; citesSeed: boolean }[];
  found: { resolved: number; asked: number };
}

export const NEIGHBOURS_EXAMPLE: NeighboursExample = {
  readOn: '2026-12-13',
  seed: { id: 'W2130357926', label: 'Taheri 2004', refs: 39 },
  rows: [
    {
      id: 'W1964615628',
      title: 'Short Sleep Duration is Associated with Reduced Leptin Levels and Increased Adiposity: Results from the Québec Family Study',
      year: 2007,
      citedBy: 568,
      sharedRefs: 14,
      citesSeed: true,
    },
    {
      id: 'W2044379606',
      title: 'Sleep, Appetite, and Obesity—What Is the Link?',
      year: 2004,
      citedBy: 61,
      sharedRefs: 5,
      citesSeed: true,
    },
    {
      id: 'W1972925546',
      title: 'Short Sleep Duration, Glucose Dysregulation and Hormonal Regulation of Appetite in Men and Women',
      year: 2012,
      citedBy: 230,
      sharedRefs: 2,
      citesSeed: true,
    },
  ],
  found: { resolved: 9, asked: 10 },
};
