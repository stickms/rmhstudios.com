/** The pipeline's own constants, quoted on the How it works page and drawn by its effects. */

/** Evidence points a posting can earn (lib/rmhladder/verification.ts, computeVerification). */
export const EVIDENCE_POINTS = {
  officialFeed: 40,
  pageOnly: 20,
  title: 15,
  company: 10,
  us: 15,
  apply: 10,
  requisition: 5,
  noClosedLanguage: 5,
} as const;

/** Base relevance weights (lib/rmhladder/scoring.ts, DEFAULT_RELEVANCE_RULES and computeUserBoost). */
export const RELEVANCE_POINTS = {
  us: 20,
  remoteUs: 15,
  summerAnalyst: 30,
  internship: 25,
  targetCompany: 20,
  recent: 15,
  deadline: 10,
  watchlist: 20,
  city: 10,
} as const;
