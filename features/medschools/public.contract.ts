/**
 * Contracts for the anonymous public reads: schools, activity, history, forecast, flows, live and today.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { MedEventType, MedProgram, MedSource } from './engine/types';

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
