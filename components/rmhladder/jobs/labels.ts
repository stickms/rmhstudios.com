import type { TFunction } from 'i18next';

/** The programme types the filters and the rows name, in the order the rail lists them. */
export const PROGRAM_TYPES = [
  'internship',
  'summer_analyst',
  'summer_associate',
  'analyst_program',
  'rotational_program',
  'new_grad',
  'leadership_development',
  'entry_level',
  'mba',
] as const;

/** A programme type in words, from the `c-rmhladder` namespace. Literal keys, so the extractor reads them. */
export function programLabel(t: TFunction, type: string | null | undefined): string {
  switch (type) {
    case 'internship':
      return t('jobs.program.internship', { ns: 'c-rmhladder', defaultValue: 'Internship' });
    case 'summer_analyst':
      return t('jobs.program.summerAnalyst', { ns: 'c-rmhladder', defaultValue: 'Summer analyst' });
    case 'summer_associate':
      return t('jobs.program.summerAssociate', { ns: 'c-rmhladder', defaultValue: 'Summer associate' });
    case 'analyst_program':
      return t('jobs.program.analystProgram', { ns: 'c-rmhladder', defaultValue: 'Analyst program' });
    case 'rotational_program':
      return t('jobs.program.rotational', { ns: 'c-rmhladder', defaultValue: 'Rotational program' });
    case 'new_grad':
      return t('jobs.program.newGrad', { ns: 'c-rmhladder', defaultValue: 'New grad' });
    case 'leadership_development':
      return t('jobs.program.ldp', { ns: 'c-rmhladder', defaultValue: 'Leadership development' });
    case 'entry_level':
      return t('jobs.program.entryLevel', { ns: 'c-rmhladder', defaultValue: 'Entry level' });
    case 'mba':
      return t('jobs.program.mba', { ns: 'c-rmhladder', defaultValue: 'MBA' });
    default:
      return t('jobs.program.other', { ns: 'c-rmhladder', defaultValue: 'Other' });
  }
}
