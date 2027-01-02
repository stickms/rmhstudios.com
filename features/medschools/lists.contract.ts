/**
 * Contracts for a member's saved lists, preferences, applicant stats and the AI list builder (me/**).
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { Prefs } from './engine/prefs';
import type { importTextBody, listImportSaveBody } from './api/import-schemas';
import type {
  addListToTrackerBody,
  createListBody,
  patchListBody,
  patchListItemBody,
  putItemOrderBody,
  putListOrderBody,
  putPrefsBody,
  saveListItemBody,
} from './api/me-schemas';
import type { ApplicantStats, HoursCategory, Mission } from './engine/applicant';
import type { buildListBody, putOnboardingBody, putStatsBody, saveBuiltListBody } from './api/stats-schemas';
import type { MedDegreeId } from './public.contract';
import type { TrackerSchoolDto } from './tracker.contract';
import type { MedQaTier } from './ask.contract';

/* ------------------------- list import (me/lists/import, owner 2026-11-24) ------------------------- */
/* The same reader as the tracker import, for school names only; the preview is returned, nothing is stored. */

export interface MedListImportRowDto {
  /** Stable within this preview: the matched slug or a row number, and the program. */
  key: string;
  /** The name as the file wrote it (always text the file holds). */
  schoolName: string;
  /** The one active school it resolved to, or null: "Unrecognised school" and the member picks. */
  school: { slug: string; name: string; shortName: string; degree: MedDegreeId; state: string } | null;
  /** `PHD` only when the file says so beside the name; `REG` when it writes just MD or DO; else `ANY`. */
  program: MedListProgramId;
}

export interface MedListImportPreviewRes {
  /** Rows or text were cut to fit the limits (a list holds 200 schools). */
  truncated: boolean;
  /** Names the model gave that the file does not hold. */
  dropped: number;
  rows: MedListImportRowDto[];
  tier: 'free' | 'approved' | 'member' | 'admin';
  remainingToday: number | null;
  dailyCap: number | null;
}

export interface MedListImportSaveRes {
  list: MedListDto;
  added: number;
  /** Already on the list with that program, or named twice in the body. */
  alreadyThere: number;
  /** Not an active school. */
  invalid: number;
}

/** Multipart `file`, the tracker import's types and size. Pasted text uses `parseMedListImportTextApi`. */
export const parseMedListImportFileApi = endpoint<{ body: FormData; res: MedListImportPreviewRes }>()({
  method: 'POST',
  path: '/api/medschools/me/lists/import/parse',
});

/** The same endpoint with a JSON body: pasted text. */
export const parseMedListImportTextApi = endpoint<{
  body: z.infer<typeof importTextBody>;
  res: MedListImportPreviewRes;
}>()({
  method: 'POST',
  path: '/api/medschools/me/lists/import/parse',
});

export const saveMedListImportApi = endpoint<{
  body: z.infer<typeof listImportSaveBody>;
  res: MedListImportSaveRes;
}>()({
  method: 'POST',
  path: '/api/medschools/me/lists/import/save',
});

/* ------------------------- saved lists and preferences (me/**) ------------------------- */

/** `ANY` is "either program": a list item that does not pick one (spec section 4a). */
export type MedListProgramId = 'ANY' | 'REG' | 'PHD';

export interface MedListItemDto {
  id: string;
  school: TrackerSchoolDto;
  program: MedListProgramId;
  note: string | null;
  position: number;
}

/** No `userId`. `GET me/lists` returns at most 20 lists and 4,000 items, the one query every list surface shares. */
export interface MedListDto {
  id: string;
  name: string;
  position: number;
  items: MedListItemDto[];
}

/** The preferences, the defaults when the user has no row (`ALL`, null, null, `[]`). */
export type MedPrefsDto = Prefs;

export const getMedListsApi = endpoint<{ res: { lists: MedListDto[] } }>()({
  method: 'GET',
  path: '/api/medschools/me/lists',
});

export const createMedListApi = endpoint<{ body: z.infer<typeof createListBody>; res: MedListDto }>()({
  method: 'POST',
  path: '/api/medschools/me/lists',
});

export const patchMedListApi = endpoint<{ body: z.infer<typeof patchListBody>; res: MedListDto }>()({
  method: 'PATCH',
  path: '/api/medschools/me/lists/$id',
});

export const deleteMedListApi = endpoint<{ res: { ok: true } }>()({
  method: 'DELETE',
  path: '/api/medschools/me/lists/$id',
});

export const putMedListOrderApi = endpoint<{ body: z.infer<typeof putListOrderBody>; res: { lists: MedListDto[] } }>()({
  method: 'PUT',
  path: '/api/medschools/me/list-order',
});

export const saveMedListItemApi = endpoint<{ body: z.infer<typeof saveListItemBody>; res: MedListDto }>()({
  method: 'POST',
  path: '/api/medschools/me/list-items',
});

export const patchMedListItemApi = endpoint<{ body: z.infer<typeof patchListItemBody>; res: MedListDto }>()({
  method: 'PATCH',
  path: '/api/medschools/me/lists/$id/items/$itemId',
});

export const deleteMedListItemApi = endpoint<{ res: MedListDto }>()({
  method: 'DELETE',
  path: '/api/medschools/me/lists/$id/items/$itemId',
});

export const putMedListItemOrderApi = endpoint<{ body: z.infer<typeof putItemOrderBody>; res: MedListDto }>()({
  method: 'PUT',
  path: '/api/medschools/me/lists/$id/item-order',
});

export const addMedListToTrackerApi = endpoint<{
  body: z.infer<typeof addListToTrackerBody>;
  res: { cycleYear: number; added: number; skipped: number };
}>()({ method: 'POST', path: '/api/medschools/me/lists/$id/add-to-tracker' });

export const getMedPrefsApi = endpoint<{ res: MedPrefsDto }>()({
  method: 'GET',
  path: '/api/medschools/me/prefs',
});

export const putMedPrefsApi = endpoint<{ body: z.infer<typeof putPrefsBody>; res: MedPrefsDto }>()({
  method: 'PUT',
  path: '/api/medschools/me/prefs',
});

/* ------------------------- Private applicant stats (phase D) ------------------------- */

/**
 * The caller's own stats (`null` when none was ever entered) and whether the onboarding step is still offered. The home
 * state is the preference's, repeated so the form can show it. No id of any row: attempts and activities are in order.
 */
export interface MedStatsRes {
  stats: ApplicantStats | null;
  onboarding: 'pending' | 'done';
  homeState: string | null;
}

/** Signed in, never cached. */
export const getMedStatsApi = endpoint<{ res: MedStatsRes }>()({ method: 'GET', path: '/api/medschools/me/stats' });

/** Replace the caller's stats (400 on any value out of range; unknown keys are refused). Marks onboarding done. */
export const putMedStatsApi = endpoint<{ body: z.infer<typeof putStatsBody>; res: MedStatsRes }>()({
  method: 'PUT',
  path: '/api/medschools/me/stats',
});

/** Remove every stat the caller entered. */
export const deleteMedStatsApi = endpoint<{ res: MedStatsRes }>()({
  method: 'DELETE',
  path: '/api/medschools/me/stats',
});

/** "Skip for now", remembered on the account. */
export const putMedStatsOnboardingApi = endpoint<{ body: z.infer<typeof putOnboardingBody>; res: MedStatsRes }>()({
  method: 'PUT',
  path: '/api/medschools/me/stats/onboarding',
});

/* ------------------------- The AI list builder (phase D) ------------------------- */

/** Computed in code (`engine/builder/label.ts`), never by the model. `not-compared`: the member did not use their stats. */
export type MedBuildLabel = 'likely' | 'target' | 'reach' | 'not-enough-data' | 'not-compared';

/** An MCAT total's rank in AAMC's published percentile table (`engine/mcat-percentile.ts`). */
export interface MedMcatPercentileDto {
  /** For comparison: "<1" is 0. */
  rank: number;
  /** As AAMC prints it: "84", "<1". */
  printed: string;
}

/** One comparison a label rests on: the member's figure against the class's published one. */
export interface MedBuildComparisonDto {
  metric: 'MCAT' | 'GPA';
  /** GPA as the member entered it ("3.81"); MCAT the weighted score used for labels ("512"). */
  yours: string;
  /** As the school publishes it. */
  theirs: string;
  /** Which statistic the school published: median, mean, or a figure whose statistic the page does not name. */
  stat: 'median' | 'mean' | 'unnamed';
  /** `not-compared`: an MCAT score with no percentile rank in the table; it does not count towards the label. */
  band: 'above' | 'near' | 'below' | 'not-compared';
  /** MCAT only: the attempts the score was weighted from, and both percentile ranks (null when not in the table). */
  mcat: {
    latest: number;
    earlier: number[];
    yoursPct: MedMcatPercentileDto | null;
    theirsPct: MedMcatPercentileDto | null;
  } | null;
}

/** A public figure a school's row used, with where it came from. */
export interface MedBuildFigureDto {
  ref: string;
  /** The profile kind (`MCAT_MEDIAN`, `IN_STATE_PCT`, ...); the page labels it. */
  kind: string;
  value: string;
  /** The class the figure is from, as the page gives it. */
  classLabel: string;
  enteringYear: number | null;
  sourceUrl: string;
  checkedOn: string;
  /** The page's own words the figure was read from (the class profile's evidence). */
  evidence: string;
}

export interface MedBuildSchoolDto {
  slug: string;
  name: string;
  shortName: string;
  state: string;
  degree: 'MD' | 'DO';
  /** What saving this row stores: `PHD` when the request asked for MD-PhD / DO-PhD programs. */
  program: 'ANY' | 'PHD';
  label: MedBuildLabel;
  comparisons: MedBuildComparisonDto[];
  figures: MedBuildFigureDto[];
  city: string;
  /** In the member's home state (the MD-PhD program and an NIH MSTP are cited figures, never repeated here). */
  notes: 'home-state'[];
  /** The model's one sentence, kept only when the grounding check kept it; `cites` are refs of `figures` and `member`. */
  reason: { text: string; cites: string[] } | null;
}

/**
 * One of the member's own figures the build used, as data: the page words it (`builder-*` keys), so no sentence is built
 * on the server. Returned to the member only; never stored.
 */
export interface MedBuildMemberFactDto {
  ref: string;
  kind: 'mcat' | 'gpa' | 'science-gpa' | 'home-state' | 'hours' | 'missions';
  /** The figure as entered: "512", "3.81", "TX", "1200"; empty for `missions`. */
  value: string;
  /** The MCAT attempt's month (`mcat` only). */
  year: number | null;
  month: number | null;
  /** `hours` only. */
  category: HoursCategory | null;
  /** `missions` only. */
  missions: Mission[];
  /**
   * `mcat` only: the score labels use (`engine/builder/label.ts`, the latest weighted slightly by the earlier
   * attempts' totals), those earlier totals, and the score's percentile rank (null outside the table).
   */
  forLabels: { score: number; earlier: number[]; percentile: MedMcatPercentileDto | null } | null;
}

export interface MedBuildRes {
  status: 'built' | 'partial' | 'no-candidates' | 'no-picks' | 'declined';
  usedStats: boolean;
  /** The member asked to use their stats and has no MCAT or GPA entered: nothing could be compared. */
  statsMissing: boolean;
  schools: MedBuildSchoolDto[];
  member: MedBuildMemberFactDto[];
  /** What the request was read as, so the page can say it. */
  filters: {
    states: string[];
    degree: 'MD' | 'DO' | null;
    mdphd: boolean;
    size: 'small' | 'medium' | 'large' | null;
    missions: Mission[];
    /** Asked-for missions RMH has no public data on, so they chose nothing (ids; the page words them). */
    unused: Mission[];
    count: number;
  };
  notice: 'removed-ungrounded' | null;
  tier: MedQaTier;
  remainingToday: number | null;
  dailyCap: number | null;
  thinking: boolean;
}

/**
 * Signed in. One build is one of the member's daily Q&A questions and runs under the Q&A's gates: 429
 * `MEDSCHOOLS_QA_DAILY_CAP` or `MEDSCHOOLS_QA_BUSY`, 503 `MEDSCHOOLS_QA_PAUSED` or `AI_UNAVAILABLE`, 402
 * `AI_BUDGET_EXCEEDED`, 403 for a suspended account. Nothing in the request or the result is stored. Never cached.
 */
export const buildMedListApi = endpoint<{ body: z.infer<typeof buildListBody>; res: MedBuildRes }>()({
  method: 'POST',
  path: '/api/medschools/me/list-builder',
});

/** Save the ticked schools of a build as one new list (409 `MEDSCHOOLS_LIST_CAP` at 20 lists). */
export const saveMedBuiltListApi = endpoint<{ body: z.infer<typeof saveBuiltListBody>; res: MedListDto }>()({
  method: 'POST',
  path: '/api/medschools/me/list-builder/save',
});
