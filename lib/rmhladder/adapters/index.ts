import { ashbyAdapter } from './ashby';
import { greenhouseAdapter } from './greenhouse';
import { leverAdapter } from './lever';
import { smartRecruitersAdapter } from './smartrecruiters';
import { workdayAdapter } from './workday';
import type { SourceAdapter } from './types';

// Re-export types and utilities
export type { SourceAdapter };
export { checkRobots } from './robots';
export { politeFetch } from './http';

export const ADAPTERS: Record<'greenhouse' | 'lever' | 'ashby' | 'smartrecruiters' | 'workday', SourceAdapter> = {
  greenhouse: greenhouseAdapter,
  lever: leverAdapter,
  ashby: ashbyAdapter,
  smartrecruiters: smartRecruitersAdapter,
  workday: workdayAdapter,
};

export function getAdapter(platform: string): SourceAdapter | null {
  if (platform in ADAPTERS) {
    return ADAPTERS[platform as keyof typeof ADAPTERS];
  }
  return null;
}
