/**
 * /rmh-research/search. With words it is the results place (places/ResultsPlace.tsx): one page of results as sheets on
 * the silo wall. Without them it is the lobby with the blank sheet open, the same document as /rmh-research, where the
 * question is typed and Enter sends it here. A search by words never starts from this file: it only chooses between the
 * two, so the route's loader and the place keep the search's allowance exactly where they had it.
 */
import { getRouteApi } from '@tanstack/react-router';
import { lazyPlace } from './places/lazy-place';
import SiloHome from './silo/SiloHome';

// The results place and its document-only extras load when a search is asked, so they stay out of the entry.
const ResultsPlace = lazyPlace(() => import('./places/ResultsPlace'));
const route = getRouteApi('/rmh-research/search');

export default function SearchPage() {
  const s = route.useSearch();
  return s.q?.trim() ? <ResultsPlace /> : <SiloHome />;
}
