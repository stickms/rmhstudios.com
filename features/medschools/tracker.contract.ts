/**
 * Contracts for a member's private tracker (me/**): applications, invite chances and file imports.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { MilestoneType } from './engine/tracker';
import type { importSaveBody, importTextBody } from './api/import-schemas';
import type {
  addApplicationBody,
  deleteCycleQuery,
  getTrackerQuery,
  patchApplicationBody,
  putCycleBody,
  putMilestoneBody,
} from './api/me-schemas';
import type { MedDegreeId } from './public.contract';

/* ------------------------- private tracker (me/**) ------------------------- */
/* Signed-in only, never publicly cached. No DTO carries a user id, a cycle id or an event hash (spec §6). */

export interface TrackerSchoolDto {
  slug: string;
  name: string;
  shortName: string;
  degree: MedDegreeId;
  state: string;
  /** False for a deactivated school: the row stays, the link degrades to plain text. */
  active: boolean;
}

export interface TrackerApplicationDto {
  id: string;
  school: TrackerSchoolDto;
  program: 'REG' | 'PHD';
  notes: string | null;
  /** Ordered by date, then by `MILESTONE_TYPES`. `date` is a calendar day, `YYYY-MM-DD`. */
  milestones: { type: MilestoneType; date: string }[];
}

export interface TrackerCycleDto {
  cycleYear: number;
  homeState: string | null;
  shareAnonymously: boolean;
  applications: TrackerApplicationDto[];
}

export interface TrackerDto {
  /** False when the server secret is unset: the switch is disabled, the tracker still works unshared. */
  sharingAvailable: boolean;
  /** The user's cycle years, newest first. */
  cycles: number[];
  cycle: TrackerCycleDto | null;
}

export const getMedTrackerApi = endpoint<{ query: z.infer<typeof getTrackerQuery>; res: TrackerDto }>()({
  method: 'GET',
  path: '/api/medschools/me/tracker',
});

export const putMedTrackerCycleApi = endpoint<{ body: z.infer<typeof putCycleBody>; res: TrackerDto }>()({
  method: 'PUT',
  path: '/api/medschools/me/tracker/cycle',
});

export const deleteMedTrackerCycleApi = endpoint<{ query: z.infer<typeof deleteCycleQuery>; res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/medschools/me/tracker/cycle',
});

export const addMedApplicationApi = endpoint<{
  body: z.infer<typeof addApplicationBody>;
  res: TrackerApplicationDto;
}>()({ method: 'POST', path: '/api/medschools/me/tracker/applications' });

export const patchMedApplicationApi = endpoint<{
  body: z.infer<typeof patchApplicationBody>;
  res: TrackerApplicationDto;
}>()({ method: 'PATCH', path: '/api/medschools/me/tracker/applications/$id' });

export const deleteMedApplicationApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/medschools/me/tracker/applications/$id',
});

export const putMedMilestoneApi = endpoint<{
  body: z.infer<typeof putMilestoneBody>;
  res: TrackerApplicationDto;
}>()({ method: 'PUT', path: '/api/medschools/me/tracker/applications/$id/milestones/$type' });

export const deleteMedMilestoneApi = endpoint<{ res: TrackerApplicationDto }>()({
  method: 'DELETE',
  path: '/api/medschools/me/tracker/applications/$id/milestones/$type',
});

/* ------------------------- personal invite chance (me/**) ------------------------- */

/** Why an application has (or lacks) an estimate. */
export type ChanceStatus = 'estimate' | 'thin' | 'invited' | 'closed' | 'no-complete' | 'not-complete-yet' | 'beyond';

/** One of the caller's own applications. No other member's data, no user id (spec §6). */
export interface ChanceDto {
  applicationId: string;
  school: { slug: string; shortName: string; name: string; active: boolean };
  program: 'REG' | 'PHD';
  status: ChanceStatus;
  /** The complete date, or the secondary submitted date when the member entered no complete date. */
  completeOn: string | null;
  /** Which milestone `completeOn` is (owner 2026-11-24: no complete date means the secondary submitted date). */
  completeFrom: 'complete' | 'secondary-submitted' | null;
  invitedOn: string | null;
  /** The curve's day, `estimate` only. */
  asOf: string | null;
  /** Members behind the curve, floored to a multiple of 10 and at least 20; `estimate` only. */
  basis: number | null;
  /** Calendar dates and percents in steps of 5; `estimate` only. */
  points: { on: string; percent: number }[];
  /**
   * Whole weeks since the complete date, while the application is still waiting (`estimate`, `beyond`, `thin`); null
   * otherwise. The silence check's elapsed time, computed with the same `today` as the estimate.
   */
  waitingWeeks: number | null;
  /** Where invites at this school fall in the wait (phase 5 curve, truncated at its last week), when a curve exists. */
  typical: TypicalWaitDto | null;
}

/** Weeks from complete, read from the stored curve only: see `typicalWait` in `engine/stats/km.ts`. */
export interface TypicalWaitDto {
  /** The first week by which half of the invites seen in range had come. */
  halfWeek: number;
  /** The first week by which 80% had come. */
  mostWeek: number;
  /** The last week the curve is read to (at least 10 members still at risk). */
  lastWeek: number;
  /** Members behind the curve, floored to a multiple of 10 and at least 20. */
  basis: number;
}

export interface MedChancesRes {
  cycleYear: number | null;
  chances: ChanceDto[];
}

export const getMedChancesApi = endpoint<{
  query: { school?: string | undefined; cycle?: number | undefined };
  res: MedChancesRes;
}>()({ method: 'GET', path: '/api/medschools/me/chances' });

/* ------------------------- tracker import (me/tracker/import) ------------------------- */
/* A member's file or pasted text, read by the model into tracker dates; the preview is returned, nothing is stored. */

export interface MedImportMilestoneDto {
  type: MilestoneType;
  /** `YYYY-MM-DD`. */
  date: string;
  /** The file did not write the year; the cycle rules chose it. */
  yearInferred: boolean;
  /** A numeric date that reads as two different days (03/04). */
  ambiguous: boolean;
  /** The cell or phrase the date came from, cut to 40 characters. */
  from: string;
}

export interface MedImportRowDto {
  /** Stable within this preview: the matched slug or the folded name, and the program. */
  key: string;
  /** The school's name as the file wrote it. */
  schoolName: string;
  /** The directory school it matched, or null: "couldn't match" and the member picks. */
  school: { slug: string; name: string; shortName: string; degree: MedDegreeId; state: string } | null;
  program: 'REG' | 'PHD';
  milestones: MedImportMilestoneDto[];
}

export interface MedImportPreviewRes {
  cycleYear: number;
  /** How the cycle was chosen: the file's dated milestones, the model's hint, or the current cycle. */
  cycleFrom: 'dates' | 'hint' | 'default';
  /** Rows or text were cut to fit the limits. */
  truncated: boolean;
  /** Dates dropped because they were not in the file, not real, or outside the cycle. */
  dropped: number;
  rows: MedImportRowDto[];
  tier: 'free' | 'approved' | 'member' | 'admin';
  remainingToday: number | null;
  dailyCap: number | null;
}

export interface MedImportSaveRes {
  cycleYear: number;
  schoolsAdded: number;
  added: number;
  overwritten: number;
  /** Already the same date on the tracker. */
  unchanged: number;
  /** A different date was on the tracker and the row was not ticked to replace it. */
  conflicts: number;
  /** Not written: a date outside the cycle, or a school that is not on the list. */
  invalid: number;
}

/** Multipart `file` (a `.xlsx`, `.csv`, `.docx`, `.pdf` or `.txt` up to 2 MB). Pasted text uses `parseMedImportTextApi`. */
export const parseMedImportFileApi = endpoint<{ body: FormData; res: MedImportPreviewRes }>()({
  method: 'POST',
  path: '/api/medschools/me/tracker/import/parse',
});

/** The same endpoint with a JSON body: pasted text. */
export const parseMedImportTextApi = endpoint<{ body: z.infer<typeof importTextBody>; res: MedImportPreviewRes }>()({
  method: 'POST',
  path: '/api/medschools/me/tracker/import/parse',
});

export const saveMedImportApi = endpoint<{ body: z.infer<typeof importSaveBody>; res: MedImportSaveRes }>()({
  method: 'POST',
  path: '/api/medschools/me/tracker/import/save',
});
