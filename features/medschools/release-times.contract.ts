/**
 * Favourite times (owner 2026-12-04): the public release-times endpoint and its DTOs. Their own contract module, not
 * `medschools.contract.ts`, because that one is reached by the route loaders on every page's critical path, and only
 * the Interviews tab's lazy chunk needs this.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { MedProgramFilter } from './medschools.contract';

/** One favourite time: minutes of the day in the response's `zone` (`end` below `start` wraps past midnight). */
export interface MedReleaseWindowDto {
  start: number;
  end: number;
  /** Where reports peak inside the window. */
  peak: number;
  /** Reports inside the window, and on how many different days. */
  reports: number;
  days: number;
  /** `reports` over every timed report of the type, 0 to 1. */
  share: number;
}

/** A result type's favourite times; `verdict` is `windows`, `spread` (no cluster) or `thin` (too few reports). */
export interface MedReleaseTypeDto {
  eventType: 'INTERVIEW' | 'SECONDARY' | 'ACCEPTANCE' | 'WAITLIST' | 'REJECTION' | 'HOLD';
  reports: number;
  days: number;
  verdict: 'windows' | 'spread' | 'thin';
  windows: MedReleaseWindowDto[];
}

export interface MedReleaseTimesRes {
  program: MedProgramFilter;
  /** The school's clock (IANA zone) the minutes are in; the page shows them in the reader's own zone. */
  zone: string;
  /** The cycles pooled, newest first. */
  cycles: number[];
  /** Every release type, always, in a fixed order. */
  types: MedReleaseTypeDto[];
}

export const getMedSchoolReleaseTimesApi = endpoint<{
  query: { program?: MedProgramFilter | undefined };
  res: MedReleaseTimesRes;
}>()({ method: 'GET', path: '/api/medschools/schools/$slug/release-times' });
