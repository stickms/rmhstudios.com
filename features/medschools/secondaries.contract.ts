/**
 * Contracts for secondaries, school facts and rolling admissions.
 */
import { endpoint } from '@/lib/contract/endpoint';
import type { MedDegreeId, MedProgramFilter } from './public.contract';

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
