/**
 * The ids of RMH PMC's five capability umbrellas: the allow-list for
 * `/rmh-pmc/capabilities/$id` and the list the sitemap reads. The words for
 * each live with the UI in `components/rmh-pmc/capabilities.ts`.
 */
export type UmbrellaId =
  'special-operations' | 'intelligence' | 'influence' | 'protective-services' | 'sovereign-solutions';

export const UMBRELLA_IDS: readonly UmbrellaId[] = [
  'special-operations',
  'intelligence',
  'influence',
  'protective-services',
  'sovereign-solutions',
];

export function isUmbrellaId(value: string): value is UmbrellaId {
  return (UMBRELLA_IDS as readonly string[]).includes(value);
}
