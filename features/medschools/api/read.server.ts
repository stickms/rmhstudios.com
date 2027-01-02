/**
 * Anonymous read loaders for the public pages (spec §6, §10), one module per area in `read/`. Every database read has an
 * explicit `select` (or is a count / groupBy): `inState`, `dedupeHash`, `ingestedAt` and `cursorPostHash` are never
 * selected. None of these reads a session, so a body is identical for every viewer (it is cached publicly).
 */

export { siteCycleYear } from './read/shared.server';
export { listSchools, getCardData, getSchool, type MedSchoolCardData } from './read/schools.server';
export { getActivity, getHistory, schoolWaves } from './read/activity.server';
export { getForecast } from './read/forecast.server';
export { getSchoolFlows, toFlowsRes, getArrivals, getReleaseTimes } from './read/flows.server';
export { liveProgramWhere, liveStatesOf, getLive, getToday } from './read/live.server';
