/**
 * Contracts for the med schools admin endpoints. Client-safe: no zod, no server imports.
 */
import type { z } from 'zod';
import { endpoint } from '@/lib/contract/endpoint';
import type { Prefs } from './engine/prefs';
import type { MilestoneType } from './engine/tracker';
import type { importSaveBody, importTextBody, listImportSaveBody } from './api/import-schemas';
import type { askBody, followupsBody, limitDecisionBody, limitRequestBody } from './api/qa-schemas';
import type {
  addApplicationBody,
  addListToTrackerBody,
  createListBody,
  deleteCycleQuery,
  getTrackerQuery,
  patchApplicationBody,
  patchListBody,
  patchListItemBody,
  putCycleBody,
  putItemOrderBody,
  putListOrderBody,
  putMilestoneBody,
  putPrefsBody,
  saveListItemBody,
} from './api/me-schemas';
import type { MedEventType, MedProgram, MedSource } from './engine/types';
import type { ApplicantStats, HoursCategory, Mission } from './engine/applicant';
import type { buildListBody, putOnboardingBody, putStatsBody, saveBuiltListBody } from './api/stats-schemas';

export interface AliasMissDto {
  id: string;
  source: string;
  sourceKey: string;
  seenCount: number;
  firstSeenAt: string;
  lastSeenAt: string;
}

export interface SchoolOptionDto {
  id: string;
  name: string;
  shortName: string;
  state: string;
  degree: string;
}

export const listAliasMissesApi = endpoint<{
  res: {
    misses: AliasMissDto[];
    schools: SchoolOptionDto[];
  };
}>()({
  method: 'GET',
  path: '/api/admin/medschools/alias-misses',
});

export const mapAliasMissApi = endpoint<{
  body: {
    missId: string;
    schoolId: string;
  };
  res: {
    aliasId: string;
  };
}>()({
  method: 'POST',
  path: '/api/admin/medschools/alias-misses/map',
});

export const ignoreAliasMissApi = endpoint<{
  body: {
    missId: string;
  };
  res: {
    ok: true;
  };
}>()({
  method: 'POST',
  path: '/api/admin/medschools/alias-misses/ignore',
});

/* ------------------------------ public reads ------------------------------ */
/* Anonymous, signed-out-readable. No DTO below carries a person identifier (spec §6). */

export type MedSourceId = MedSource;
/** The public `source` query value (owner 2026-11-24): which source the totals and primary series follow (`engine/source-pref.ts`). */
export type MedSourcePrefId = 'cycletrack' | 'admit';
export type MedProgramId = MedProgram;
export type MedEventTypeId = MedEventType;
/** The five types the charts offer (`CHARTED_TYPES`); WITHDRAWN and HOLD appear in the live feed only. */
export type MedChartedTypeId = 'INTERVIEW' | 'SECONDARY' | 'WAITLIST' | 'REJECTION' | 'ACCEPTANCE';
/** O5: ALL is REG + PHD summed within one source per day, never across sources. */
export type MedProgramFilter = 'ALL' | 'REG' | 'PHD';
export type MedLiveProgramFilter = MedProgramFilter | 'NONE';
export type MedDegreeId = 'MD' | 'DO';

export interface MedSchoolListItemDto {
  slug: string;
  name: string;
  shortName: string;
  degree: MedDegreeId;
  city: string;
  state: string;
  reported: { source: MedSourceId; count: number } | null;
  /**
   * The school's newest public event this cycle (the live feed's rules: Admit and SDN only, never RMH; the list's
   * program set), or null. `occurredAt` is to the minute; `dayOnly` when the source gave a day, not a time.
   */
  latest: { eventType: MedEventTypeId; occurredAt: string; dayOnly: boolean } | null;
  /**
   * How many of Admit's own published interviews for this school and cycle (`of`, the figure its school page prints)
   * we hold as dated Admit events (`counted`, every program, the primary or not): "x of y interviews accounted for".
   * `of` is never below `counted`. Null when Admit's total is not known for the school. A figure about ADMIT only; it
   * is never added to another source's.
   */
  accounted: { counted: number; of: number } | null;
}

export interface SourceLinkDto {
  source: 'CYCLETRACK' | 'ADMIT' | 'SDN';
  name: string;
  href: string;
  scope: 'school' | 'thread' | 'summary';
  cycleYear: number | null;
}

export interface SchoolStatsDto {
  source: MedSourceId;
  program: MedProgramId | null;
  cycleYear: number;
  residence: 'GLOBAL' | 'IN_STATE' | 'OUT_OF_STATE';
  allCycles: boolean;
  gpaMedian: number | null;
  gpaLow: number | null;
  gpaHigh: number | null;
  mcatMedian: number | null;
  mcatLow: number | null;
  mcatHigh: number | null;
  /** Admit's rates are FRACTIONS of one (0.26 is 26%), as published and stored; the page formats them as percents. */
  interviewToAcceptancePct: number | null;
  applicationToInterviewPct: number | null;
  applicationCount: number | null;
  interviewCount: number | null;
  admittedCount: number | null;
  researchHours: number | null;
  clinicalHours: number | null;
  nonClinicalHours: number | null;
}

export interface InterviewProfileDto {
  source: MedSourceId;
  format: string | null;
  fileType: string | null;
  avgDifficulty: number | null;
  avgStress: number | null;
  avgImpression: number | null;
  interviewCount: number | null;
  interviewStyle: string | null;
  interviewLength: string | null;
  split: { inState: number; outOfState: number } | null;
  feedbackPositive: string[];
  feedbackNegative: string[];
  feedbackBefore: string[];
}

export interface InterviewQuestionDto {
  text: string;
  source: MedSourceId;
  votes: number | null;
  cycleYear: number | null;
}

export interface MedSchoolDetailDto {
  school: {
    slug: string;
    name: string;
    shortName: string;
    /** The school's own degree: the UI hides the other degree's program options. */
    degree: MedDegreeId;
    city: string;
    state: string;
    website: string | null;
    /** The school's own admissions page for its degree (hand-read); null when none was read. */
    admissionsUrl: string | null;
    /** The school's MD-PhD (DO-PhD) program page; null when it has no combined program. */
    mdphdUrl: string | null;
    interviewFormat: string | null;
    interviewType: string | null;
  };
  cycleYear: number;
  programsWithData: MedProgramId[];
  /**
   * Admit's own published interview total for this school and the site cycle (`of`, the figure its school page prints,
   * every program) and how many of them we hold as dated Admit events (`counted`). `of` is never below `counted`. Null
   * when Admit's total is not known. A figure about ADMIT only; it is never added to another source's.
   */
  accounted: { counted: number; of: number } | null;
  links: SourceLinkDto[];
  stats: SchoolStatsDto[];
  profiles: InterviewProfileDto[];
  questions: InterviewQuestionDto[];
}

export interface ActivityTypeDto {
  eventType: MedChartedTypeId;
  primary: MedSourceId | null;
  sources: { source: MedSourceId; days: { date: string; count: number }[]; total: number }[];
}

export interface HistoryCycleDto {
  cycleYear: number;
  /** The cycle's day zero (`YYYY-MM-DD`): the History overlay aligns cycles by calendar date from it (O7). */
  dayZeroOn: string;
  dayZeroEstimated: boolean;
  sources: { source: MedSourceId; points: { day: number; cumulative: number }[]; total: number }[];
}

export interface LiveEventDto {
  id: string;
  eventType: MedEventTypeId;
  program: MedProgramId | null;
  school: { slug: string; shortName: string; name: string; degree: MedDegreeId; city: string; state: string };
  /** ISO, truncated to the minute. */
  occurredAt: string;
  source: 'ADMIT' | 'SDN';
  /** INTERVIEW rows only: the school had a wave of invites on this row's UTC day (D10). False for every other row. */
  wave: boolean;
}

/** A day with far more invites than the trailing 14-day median (D10). `date` is a UTC calendar day. */
export interface WaveDto {
  date: string;
  count: number;
  baseline: number;
}

export interface ListMedSchoolsRes {
  cycleYear: number;
  program: MedProgramFilter;
  schools: MedSchoolListItemDto[];
  states: string[];
}

export interface MedSchoolActivityRes {
  cycleYear: number;
  program: MedProgramFilter;
  dayZeroOn: string;
  dayZeroEstimated: boolean;
  /** All five CHARTED_TYPES, always, so toggling a category refetches nothing (O4). */
  types: ActivityTypeDto[];
  /** Withdrawn and hold, floored per-source totals only (never charted), where any source reports them. */
  otherTotals: { eventType: 'WITHDRAWN' | 'HOLD'; sources: { source: MedSourceId; total: number }[] }[];
  /** Null-program events of the charted types for one source (never a sum across sources). */
  unreportedProgram: number;
  unreportedProgramSource: 'ADMIT' | 'SDN' | null;
  /** Waves on the INTERVIEW primary series of this response's program filter (D10); empty when none. */
  waves: WaveDto[];
}

/** The public forecast of one school x program x event type for the site's current cycle (phase 5). */
export interface MedSchoolForecastRes {
  /** Resolved: `ALL` reads REG (D12). */
  program: 'REG' | 'PHD';
  eventType: MedChartedTypeId;
  cycleYear: number;
  dayZeroOn: string;
  dayZeroEstimated: boolean;
  endOn: string;
  /** `ready` band drawn; `early` band drawn, wide; `no-history` observed only; `no-data` nothing reported; `pending` not computed yet. */
  status: 'ready' | 'early' | 'no-history' | 'no-data' | 'pending';
  source: MedSourceId | null;
  /** The last day the model saw (`YYYY-MM-DD`). */
  asOf: string | null;
  /** Days since `dayZeroOn`, through `asOf`. The zero start is the chart's. */
  observed: { day: number; cumulative: number }[];
  band: { day: number; p10: number; p50: number; p90: number }[];
  summary: {
    total: { p10: number; p50: number; p90: number };
    halfOn: { p10: string; p50: string; p90: string };
  } | null;
  basis: { cycleYear: number; source: MedSourceId; weight: number }[];
}

export interface MedSchoolHistoryRes {
  program: MedProgramFilter;
  eventType: MedChartedTypeId;
  cycles: HistoryCycleDto[];
}

/** One destination of the school's interview flow: members who reported an interview here also reported one there. */
export interface MedFlowEdgeDto {
  slug: string;
  name: string;
  /** Distinct reporting members, rounded down to a multiple of 5 above 20 (`shownCount`). At least 3. */
  people: number;
  /** Whole-number percent of the school's reporting members. */
  pct: number;
  /** Median days from the interview here to the one there (negative = earlier). */
  medianGapDays: number | null;
}

/** Where this school's reporting members stand: their latest decision here. */
export interface MedFlowOutcomeDto {
  eventType: 'ACCEPTANCE' | 'WAITLIST' | 'REJECTION';
  /** Distinct reporting members, rounded like `MedFlowEdgeDto.people`. At least 3. */
  people: number;
  /** Whole-number percent of the school's reporting members. */
  pct: number;
}

export interface MedSchoolFlowsRes {
  cycleYear: number;
  /** Reporting members with an interview at this school (rounded like `people`); null under 3: nothing is shown. */
  base: number | null;
  edges: MedFlowEdgeDto[];
  /** Interview density by ISO week (Monday, YYYY-MM-DD), buckets of fewer than 3 members dropped. */
  weeks: { weekStart: string; people: number }[];
  /** Accepted, waitlisted and rejected members of the base, each only with 3 or more, most first. */
  outcomes: MedFlowOutcomeDto[];
}

export interface MedArrivalsRes {
  program: MedProgramFilter;
  eventType: MedChartedTypeId;
  /** The zone the weekdays and hours are in (`America/New_York`); the chart names it. */
  zone: string;
  /** Events counted (ADMIT and SDN with an exact time). Under 10 the arrays are empty and the chart is hidden. */
  total: number;
  /** Monday first, seven counts. */
  weekdays: number[];
  /** Eastern hour 0 to 23, 24 counts. */
  hours: number[];
  /** Newest cycle first. `firstOn` and `medianOn` are Eastern calendar days, `YYYY-MM-DD`: aggregates, not a timestamp. */
  cycles: { cycleYear: number; count: number; firstOn: string; medianOn: string }[];
}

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

export interface MedLiveRes {
  events: LiveEventDto[];
  nextCursor: string | null;
  asOf: string;
}

/** A school as the live rows and the live summary name it (the same small public shape). */
export type LiveSchoolDto = LiveEventDto['school'];

/**
 * The live page's "Today" column (owner 2026-11-24): reported events of the last 24 hours, from the live feed's source
 * and rules (Admit and SDN only, never RMH; active schools; the site cycle; the `programs` and `state` filters). Counts
 * of reported events, never applicants. User-independent and publicly cached.
 */
export interface MedLiveSummaryRes {
  /** When this was computed (ISO). */
  asOf: string;
  /** The window's start, 24 hours before `asOf` (ISO). */
  since: string;
  /** One entry per event type with any report in the window, most first. */
  counts: { eventType: MedEventTypeId; count: number }[];
  /** Schools with an interview wave on today's UTC day (D10), largest first; `count` is that day's invites. */
  waves: { school: LiveSchoolDto; count: number }[];
  /** The five schools with the most reported events in the window. */
  active: { school: LiveSchoolDto; count: number }[];
}

export interface MedTodayRes {
  date: string | null;
  isToday: boolean;
  program: MedProgramFilter;
  schools: {
    slug: string;
    shortName: string;
    name: string;
    city: string;
    state: string;
    count: number;
    source: MedSourceId;
  }[];
}

export const listMedSchoolsApi = endpoint<{
  query: {
    q?: string | undefined;
    degree?: MedDegreeId | undefined;
    state?: string | undefined;
    program?: MedProgramFilter | undefined;
    /** The program set as a comma list (`md,do-phd`, see `engine/programs.ts`); omitted when every program is on. */
    programs?: string | undefined;
    /** `reported` follows this source where the school has its figure, else the primary order. Never a sum. */
    source?: MedSourcePrefId | undefined;
  };
  res: ListMedSchoolsRes;
}>()({ method: 'GET', path: '/api/medschools/schools' });

/** 404 for an unknown or inactive slug. */
export const getMedSchoolApi = endpoint<{ res: MedSchoolDetailDto }>()({
  method: 'GET',
  path: '/api/medschools/schools/$slug',
});

export const getMedSchoolActivityApi = endpoint<{
  query: {
    program?: MedProgramFilter | undefined;
    cycle?: number | undefined;
    /** Each type's `primary` (and the waves, read on the interview primary) prefer this source where it has data. */
    source?: MedSourcePrefId | undefined;
  };
  res: MedSchoolActivityRes;
}>()({ method: 'GET', path: '/api/medschools/schools/$slug/activity' });

export const getMedSchoolHistoryApi = endpoint<{
  query: { program?: MedProgramFilter | undefined; type?: MedChartedTypeId | undefined };
  res: MedSchoolHistoryRes;
}>()({ method: 'GET', path: '/api/medschools/schools/$slug/history' });

export const getMedSchoolForecastApi = endpoint<{
  query: {
    program?: MedProgramFilter | undefined;
    type?: MedChartedTypeId | undefined;
    /** The stored forecast of this source where there is one, else the next in the primary order. */
    source?: MedSourcePrefId | undefined;
  };
  res: MedSchoolForecastRes;
}>()({ method: 'GET', path: '/api/medschools/schools/$slug/forecast' });

export const getMedSchoolArrivalsApi = endpoint<{
  query: { program?: MedProgramFilter | undefined; type?: MedChartedTypeId | undefined };
  res: MedArrivalsRes;
}>()({ method: 'GET', path: '/api/medschools/schools/$slug/arrivals' });

export const getMedSchoolReleaseTimesApi = endpoint<{
  query: { program?: MedProgramFilter | undefined };
  res: MedReleaseTimesRes;
}>()({ method: 'GET', path: '/api/medschools/schools/$slug/release-times' });

/** The signals the nearest-members group was ranked on (names only, never members). */
export type MedCohortBasis = 'schools' | 'program' | 'timing' | 'stats';

/** `you`: the nearest members to the signed-in viewer; `school`: everyone who interviewed at this school. */
export interface MedCohortRes extends MedSchoolFlowsRes {
  mode: 'you' | 'school';
  basis: MedCohortBasis[];
}

/** One captured Admit profile in the admin list: a hash prefix and counts, never the profile, the stats or the full hash. */
export interface MedPersonProfileRowDto {
  hashPrefix: string;
  program: 'REG' | 'PHD' | null;
  cycleYear: number;
  interviews: number;
  decisions: number;
}

export interface MedPersonProfileListRes {
  rows: MedPersonProfileRowDto[];
  /** The last row's prefix when more remain. */
  next: string | null;
}

/** One captured profile as an admin sees it: the stored fields (identifiers already stripped) and the person's events. */
export interface MedPersonProfileDetailRes {
  hashPrefix: string;
  program: 'REG' | 'PHD' | null;
  cycleYear: number;
  gpa: number | null;
  mcat: number | null;
  fetchedAt: string;
  profile: unknown;
  events: { schoolSlug: string; eventType: string; occurredAt: string }[];
}

export const listMedPersonProfilesApi = endpoint<{
  query: { cursor?: string | undefined };
  res: MedPersonProfileListRes;
}>()({ method: 'GET', path: '/api/admin/medschools/person-profiles' });

export const getMedPersonProfileApi = endpoint<{
  res: MedPersonProfileDetailRes;
}>()({ method: 'GET', path: '/api/admin/medschools/person-profiles/$hash' });

export const getMedCohortApi = endpoint<{
  query: { school: string; cycle?: number | undefined };
  res: MedCohortRes;
}>()({ method: 'GET', path: '/api/medschools/me/cohort' });

export const getMedSchoolFlowsApi = endpoint<{
  query: { cycle?: number | undefined };
  res: MedSchoolFlowsRes;
}>()({ method: 'GET', path: '/api/medschools/schools/$slug/flows' });

export const getMedLiveApi = endpoint<{
  query: {
    type?: MedEventTypeId | undefined;
    school?: string | undefined;
    degree?: MedDegreeId | undefined;
    program?: MedLiveProgramFilter | undefined;
    /** The program set (see `listMedSchoolsApi`); with it `degree` and `program` are ignored. */
    programs?: string | undefined;
    /** The activity rail's search: school name or short name, or a state code. */
    q?: string | undefined;
    state?: string | undefined;
    /** Several schools as a sorted comma list of slugs (at most 300): "My cycle" and "My lists", chosen in the browser. */
    schools?: string | undefined;
    /** Several event types as a comma list (`acceptance,rejection`); `type` names one. */
    types?: string | undefined;
    cursor?: string | undefined;
    limit?: number | undefined;
  };
  res: MedLiveRes;
}>()({ method: 'GET', path: '/api/medschools/live' });

export const getMedLiveSummaryApi = endpoint<{
  query: {
    /** The program set (see `listMedSchoolsApi`). */
    programs?: string | undefined;
    /** One or more state codes, comma separated. */
    state?: string | undefined;
    /** School slugs, comma separated (see `getMedLiveApi`). */
    schools?: string | undefined;
  };
  res: MedLiveSummaryRes;
}>()({ method: 'GET', path: '/api/medschools/live/summary' });

export const getMedTodayApi = endpoint<{
  query: { program?: MedProgramFilter | undefined; degree?: MedDegreeId | undefined };
  res: MedTodayRes;
}>()({ method: 'GET', path: '/api/medschools/today' });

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

/* ------------------------- AI Q&A (phase 6, me/ask) ------------------------- */

/** A row an answer cites: where the figure came from and when that source was last refreshed. */
export interface MedAskCitationDto {
  ref: string;
  label: string;
  sourceName: string;
  schoolSlug: string | null;
  /** ISO. The source's last successful refresh (a count), a profile's fetch time, a forecast's computation; null when unknown. */
  updatedAt: string | null;
  /** A site path with its `?tab=`. */
  href: string;
  /** The source's own page for the school where one is known. */
  sourceHref: string | null;
}

/**
 * The answer to one question. Nothing in it is stored: no question text, no answer text. `segments` are sentences that
 * survived the grounding check, each citing retrieved rows by `ref`; `mine` is the caller's own invite estimate (from the
 * tracker, never shown to the model) on a `my-chance` question.
 */
export interface MedAskRes {
  /** `answered`: every sentence survived. `partial`: some were removed. `no-data`: nothing to say from the data. */
  status: 'answered' | 'partial' | 'no-data' | 'declined' | 'no-school';
  segments: { text: string; cites: string[] }[];
  citations: MedAskCitationDto[];
  notice: 'removed-ungrounded' | 'thin' | 'mine-unavailable' | null;
  decline: 'out-of-scope' | 'ungrounded' | 'name-a-school' | null;
  schools: { slug: string; shortName: string }[];
  cycleYear: number | null;
  mine: ChanceDto[] | null;
  tier: MedQaTier;
  /** Questions left today; `null` for an admin (no daily limit). */
  remainingToday: number | null;
  dailyCap: number | null;
  /** True when the answer call ran with DeepSeek's thinking on (plan R20). The reasoning text itself is never returned. */
  thinking: boolean;
}

/** The caller's limit tier (plan R19), resolved on the server: `admin` has no daily limit, `member` is a paid membership. */
export type MedQaTier = 'free' | 'approved' | 'member' | 'admin';

export interface MedAskStatusRes {
  /** False when the site has no model key: the page says so and sends no question. */
  configured: boolean;
  tier: MedQaTier;
  /** `null` for an admin. */
  remainingToday: number | null;
  /** `null` for an admin. */
  dailyCap: number | null;
  /** Whether "Think it through" is offered (`MEDSCHOOLS_QA_THINKING`, plan R20). */
  thinkingAvailable: boolean;
}

/**
 * Signed in. 429 `MEDSCHOOLS_QA_DAILY_CAP` (the day's questions are used) or `MEDSCHOOLS_QA_BUSY` (another question of
 * the member's is in flight, on any process), 503 `MEDSCHOOLS_QA_PAUSED` (the Q&A share of the monthly budget is spent, or its ledger cannot be
 * read) or `AI_UNAVAILABLE`, 402 `AI_BUDGET_EXCEEDED` (the member's own allowance), 403 for a suspended account. Never cached.
 */
export const askMedQuestionApi = endpoint<{ body: z.infer<typeof askBody>; res: MedAskRes }>()({
  method: 'POST',
  path: '/api/medschools/me/ask',
});

/** What the Ask page needs before a question: whether Q&A is on and how many questions the caller has left today. */
export const getMedAskStatusApi = endpoint<{ res: MedAskStatusRes }>()({
  method: 'GET',
  path: '/api/medschools/me/ask',
});

/* ------------------------- Interview prep (roadmap item 6) ------------------------- */

/** Two or three follow-up questions, and where the caller stands on the day's questions. Nothing in it is stored. */
export interface MedInterviewFollowupsRes {
  followups: string[];
  tier: MedQaTier;
  /** Questions left today, this one counted; `null` for an admin. */
  remainingToday: number | null;
  dailyCap: number | null;
  /** True when the call ran with thinking on. */
  thinking: boolean;
}

/**
 * Signed in. One generation is one of the member's daily Q&A questions and runs inside the Q&A share of the monthly
 * budget: 429 `MEDSCHOOLS_QA_DAILY_CAP` or `MEDSCHOOLS_QA_BUSY`, 503 `MEDSCHOOLS_QA_PAUSED` or `AI_UNAVAILABLE`, 402
 * `AI_BUDGET_EXCEEDED`, 403 for a suspended account, 400 for an unknown or inactive school. Never cached.
 */
export const postMedInterviewFollowupsApi = endpoint<{
  body: z.infer<typeof followupsBody>;
  res: MedInterviewFollowupsRes;
}>()({
  method: 'POST',
  path: '/api/medschools/me/interview/followups',
});

/* ------------------------- Q&A limit requests (phase 6, R19) ------------------------- */

/**
 * Where the caller stands on a higher daily limit. `none`: may ask; `pending`: waiting for an admin; `approved`: has the
 * approved tier; `declined`: a decision (or a revoked approval) started a wait, `reapplyOn` is the day it ends;
 * `not-needed`: an admin or a paying member, who never sees the form.
 */
export interface MedQaLimitRequestStateRes {
  state: 'none' | 'pending' | 'approved' | 'declined' | 'not-needed';
  tier: MedQaTier;
  /** ISO. When the current request was made; null for `none` and `not-needed`. */
  requestedAt: string | null;
  decidedAt: string | null;
  /** An admin's optional reply on the last decision. */
  adminNote: string;
  /** ISO. `declined` only: the first moment the member can ask again. */
  reapplyOn: string | null;
}

export const getMedQaLimitRequestApi = endpoint<{ res: MedQaLimitRequestStateRes }>()({
  method: 'GET',
  path: '/api/medschools/me/qa-limit-request',
});

/** 409 `MEDSCHOOLS_QA_LIMIT_PENDING`, `MEDSCHOOLS_QA_LIMIT_WAIT` or `MEDSCHOOLS_QA_LIMIT_NOT_NEEDED`. */
export const submitMedQaLimitRequestApi = endpoint<{
  body: z.infer<typeof limitRequestBody>;
  res: MedQaLimitRequestStateRes;
}>()({
  method: 'POST',
  path: '/api/medschools/me/qa-limit-request',
});

export interface MedQaLimitRequestRowDto {
  id: string;
  status: 'PENDING' | 'APPROVED' | 'DECLINED' | 'REVOKED';
  note: string;
  adminNote: string;
  createdAt: string;
  decidedAt: string | null;
  /** Set when an approval was revoked; the approval's own `decidedAt` and `adminNote` stay as they were. */
  revokedAt: string | null;
  revokeNote: string;
  user: { id: string; handle: string | null; name: string | null };
}

/** Admin: every pending request (oldest first), every approval in force, and the 50 most recent declines and revokes. */
export const listMedQaLimitRequestsApi = endpoint<{
  res: { pending: MedQaLimitRequestRowDto[]; active: MedQaLimitRequestRowDto[]; recent: MedQaLimitRequestRowDto[] };
}>()({
  method: 'GET',
  path: '/api/admin/medschools/qa-limit-requests',
});

export const decideMedQaLimitRequestApi = endpoint<{
  body: z.infer<typeof limitDecisionBody>;
  res: { ok: true };
}>()({
  method: 'POST',
  path: '/api/admin/medschools/qa-limit-requests',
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

/* ------------------------- Secondaries (public tab, me/ overlap, admin entry) ------------------------- */

/** Where a prompt was read: Admit.org, Student Doctor Network, or the school's own page. */
export type MedPromptSourceId = 'ADMIT' | 'SDN' | 'SCHOOL';
export type MedPromptStatus = 'same' | 'reworded' | 'new' | 'gone' | 'last-cycle';
export interface MedPromptLimitDto {
  kind: 'WORDS' | 'CHARS';
  value: number;
}

export interface MedSecondaryPromptDto {
  id: string;
  text: string;
  limit: MedPromptLimitDto | null;
  optional: boolean;
  /** Theme ids (`engine/secondaries/theme-ids.ts`), at least one (`other` when no rule matched). */
  themes: string[];
  /** `null` = nothing to compare with (a first year of data). */
  status: MedPromptStatus | null;
  previousText: string | null;
  /** Entry years the prompt was observed in, ascending; the UI writes them as `2026–2027` ranges. */
  cycles: number[];
  /** The sources that saw it in the cycle shown. */
  sources: MedPromptSourceId[];
  /** ISO instant of the newest check of those sources. */
  lastCheckedAt: string;
}

export interface MedSecondaryGroupDto {
  program: 'REG' | 'PHD';
  /** `current` = this cycle's prompts; `not-yet` = none seen this cycle, the newest earlier cycle's list is shown. */
  state: 'current' | 'not-yet';
  shownCycle: number;
  comparedWith: number | null;
  prompts: MedSecondaryPromptDto[];
}

export interface MedSecondarySourceDto {
  source: MedPromptSourceId;
  url: string | null;
  /** ISO instant of the newest read of this source for this school; null when it was never read. */
  checkedAt: string | null;
  status: 'OK' | 'EMPTY' | 'UNAVAILABLE';
}

/** What the school's own admissions page says about rolling decisions (a curated, dated import). */
export interface MedAdmissionsPolicyDto {
  program: 'REG' | 'PHD';
  /** true = rolling decisions; false = decisions on set dates. */
  rolling: boolean;
  /** The page's own sentence. */
  evidence: string;
  url: string;
  /** YYYY-MM-DD. */
  checkedOn: string;
}

/** Secondary turnaround (received to submitted): present only when at least 20 members who share contribute. */
export interface MedSecondaryTurnaroundDto {
  program: 'REG' | 'PHD';
  members: number;
  p25Days: number;
  medianDays: number;
  p75Days: number;
  asOf: string;
}

export interface MedSchoolSecondariesRes {
  /** The cycle the site is showing. */
  cycleYear: number;
  groups: MedSecondaryGroupDto[];
  sources: MedSecondarySourceDto[];
  admissions: MedAdmissionsPolicyDto[];
  turnaround: MedSecondaryTurnaroundDto[];
}

export const getMedSchoolSecondariesApi = endpoint<{
  query: { program?: MedProgramFilter | undefined };
  res: MedSchoolSecondariesRes;
}>()({ method: 'GET', path: '/api/medschools/schools/$slug/secondaries' });

/**
 * One sourced fact about a school (see `engine/school-facts.ts`). `value` is a status code (`YES`, `CASE_BY_CASE`...), a
 * `YYYY-MM-DD` or `YYYY-MM` date, or the school's own words; `printed` is the text the report prints beside a code or
 * date; `note` is the school's accompanying sentence. Every fact carries its own source line and the day it was read.
 * Two catalogues share the shape: AAMC report facts (a `reportId` and report name) and Admit.org curriculum facts
 * (`reportId` null, `report` empty, `sourceLabel` "Admit.org", `cycleYear` 0 because they are not about an entering
 * class; `printed` holds Admit's own string and `num` the preclinical length in years).
 */
export interface MedSchoolFactDto {
  kind: string;
  reportId: number | null;
  report: string;
  /** The entering class the report states; 0 for a curriculum fact. */
  cycleYear: number;
  value: string | null;
  printed: string | null;
  num: number | null;
  note: string | null;
  sourceUrl: string;
  /** "AAMC MSAR Report for Applicants and Advisors, 2027 entering class, <report>": the page prints "Source: " before it. */
  sourceLabel: string;
  /** YYYY-MM-DD, the day the report was read. */
  checkedOn: string;
  /** The report PDF's page the fact is printed on (the source link opens it there); null for a curriculum fact. */
  page: number | null;
}

/** One phase of an MD-PhD timeline as the program page states it (`engine/mdphd.ts`). */
export interface MedMdPhdPhaseDto {
  phase: 'preclinical' | 'research' | 'clinical' | 'other';
  /** A single stated length; null for a range (in `label`) or no length. */
  years: number | null;
  /** The page's own description of the phase. */
  label: string;
}

/**
 * The school's combined degree program (MD-PhD, or DO-PhD at a DO school). `program.exists` false is the program page's
 * "no combined program" and comes with no timeline and no MSTP status. `program.source` is the school's page, or NIH
 * RePORTER for a program known only from its MSTP grant (then `name` is null and there is no timeline).
 */
export interface MedMdPhdDto {
  program: {
    exists: boolean;
    name: string | null;
    source: 'SCHOOL_PAGE' | 'NIH_REPORTER';
    sourceUrl: string;
    /** YYYY-MM-DD */
    checkedOn: string;
  };
  /** The page's own layout, only where its words were found verbatim on re-fetch; null means none is published. */
  timeline: {
    /** "2-4-2", "1.5-4-2.5", the school's own "2-P-2"; null when the page states no pattern. */
    pattern: string | null;
    totalYears: number | null;
    phases: MedMdPhdPhaseDto[];
    /** The page's words the timeline was read from (the source link highlights them). */
    evidence: string;
    sourceUrl: string;
    checkedOn: string;
  } | null;
  /** NIH MSTP (NIGMS T32) status from RePORTER; null when the school has no program. */
  mstp: {
    listed: boolean;
    /** The core project number, e.g. "T32GM145408"; null when not listed. */
    grant: string | null;
    fiscalYear: number | null;
    /** The grant's RePORTER page, or RePORTER's search page when not listed. */
    sourceUrl: string;
    checkedOn: string;
  } | null;
}

/** One figure an entering-class profile states (`engine/school-facts.ts` `PROFILE_KINDS`). */
export interface MedClassProfileStatDto {
  /** The catalogue kind: MCAT_MEDIAN, MCAT_MEAN, MCAT_RANGE, MCAT_10_90, GPA_*, SGPA_*, APPLICANTS, INTERVIEWED, MATRICULANTS, IN_STATE_PCT, IN_STATE_COUNT or OTHER. */
  kind: string;
  /** REG, or PHD for a figure about the MD-PhD (DO-PhD, MSTP) program only. */
  program: 'REG' | 'PHD';
  /** Exactly as the page writes it ("517", "3.89", "7,412", "38%", "500-525"): this is what is shown. */
  value: string;
  /** The number, only where `value` is a plain number of its kind; null for "~600", "6,000+", a range or words. */
  num: number | null;
  /** The page's own words for the figure's scope ("five-year average", "Oregon Campus column"); an OTHER figure's name. */
  qualifier: string | null;
  /** The page's words that carry the figure (the source link highlights them). */
  evidence: string;
}

/**
 * One entering class as the school's own class-profile page states it. `enteringYear` null is a class the page does not
 * date ("current class", "most recent entering class"); `label` is the page's own label either way.
 */
export interface MedClassProfileDto {
  label: string;
  enteringYear: number | null;
  /** The page or PDF the figures were read on. */
  url: string;
  /** YYYY-MM-DD */
  checkedOn: string;
  stats: MedClassProfileStatDto[];
}

export interface MedSchoolFactsRes {
  /** The AAMC page the reports are listed on: the link every AAMC source line points at (a curriculum fact links its own `sourceUrl`). */
  pageUrl: string;
  /** Empty for a school neither the AAMC reports nor Admit's curriculum table cover. A DO school has Admit's rows at most. */
  facts: MedSchoolFactDto[];
  /** The combined MD-PhD (or DO-PhD) program; null when nothing is known, so the page shows nothing. */
  mdphd: MedMdPhdDto | null;
  /** Entering classes from the school's own class-profile page, newest first (an undated, "current" class first); empty when none. */
  classes: MedClassProfileDto[];
}

/** 404 for an unknown or inactive slug. Public and user-independent. */
export const getMedSchoolFactsApi = endpoint<{ res: MedSchoolFactsRes }>()({
  method: 'GET',
  path: '/api/medschools/schools/$slug/facts',
});

export interface MedSecondaryOverlapEntryDto {
  slug: string;
  schoolName: string;
  program: 'REG' | 'PHD';
  promptId: string;
  text: string;
  limit: MedPromptLimitDto | null;
  optional: boolean;
  basis: 'current' | 'last-cycle';
}

export interface MedSecondaryOverlapGroupDto {
  theme: string;
  schools: number;
  shortestWords: number | null;
  longestWords: number | null;
  entries: MedSecondaryOverlapEntryDto[];
}

export interface MedSecondaryOverlapRes {
  cycleYear: number;
  source: 'list' | 'tracker';
  groups: MedSecondaryOverlapGroupDto[];
  withoutPrompts: { slug: string; name: string }[];
  schoolCount: number;
}

/** The caller's own list or tracker schools. Personal: never cached; another member's list id is a 404. */
export const getMedSecondaryOverlapApi = endpoint<{
  query: { source: 'list' | 'tracker'; list?: string | undefined };
  res: MedSecondaryOverlapRes;
}>()({ method: 'GET', path: '/api/medschools/me/secondaries/overlap' });

export interface MedRollingEntryDto {
  slug: string;
  schoolName: string;
  /** The school's own degree, so a program reads as MD, MD-PhD, DO or DO-PhD. */
  degree: MedDegreeId;
  program: 'REG' | 'PHD';
  /** What the school's own page says for THIS program: rolling, set dates, or nothing. */
  kind: 'rolling' | 'set-dates' | 'unknown';
  /** The page's own sentence; null when the page does not say. */
  evidence: string | null;
  /** The school's admissions page; null when the page does not say. */
  url: string | null;
  /** YYYY-MM-DD; null when the page does not say. */
  checkedOn: string | null;
  /** Tracker only: the member has recorded at least one step here. Null for a list. */
  submitted: boolean | null;
}

export interface MedRollingGuidanceRes {
  cycleYear: number;
  source: 'list' | 'tracker';
  /** Rolling first, then set dates, then unknown; each in the member's own order (tracker: not yet submitted first). */
  entries: MedRollingEntryDto[];
  schoolCount: number;
}

/** What each of the caller's own schools says about rolling decisions. Personal: never cached; another member's list id is a 404. */
export const getMedRollingGuidanceApi = endpoint<{
  query: { source: 'list' | 'tracker'; list?: string | undefined };
  res: MedRollingGuidanceRes;
}>()({ method: 'GET', path: '/api/medschools/me/rolling' });

/** An admin's correction of a school's own prompts (the page URL is stored, never fetched). */
export const postMedSecondariesAdminApi = endpoint<{
  body: {
    schoolId: string;
    program: 'REG' | 'PHD';
    cycleYear: number;
    sourceUrl: string;
    prompts: {
      text: string;
      limitKind?: 'WORDS' | 'CHARS' | undefined;
      limitValue?: number | undefined;
      optional?: boolean | undefined;
    }[];
  };
  res: { prompts: number; created: number; rejected: number };
}>()({ method: 'POST', path: '/api/admin/medschools/secondaries' });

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
