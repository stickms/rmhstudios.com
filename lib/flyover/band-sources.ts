/**
 * Band sources per surface kind (Sprint 16 Wave 0 registry; plan §How a surface opts in, step 4). Stations a surface
 * already renders become bands by themselves; a kind may also register a `BandSource` that derives them from its planes
 * (06's time bands from each row's `<time dateTime>`).
 *
 * ANCHORED (plan §Shared files): a feature adds its import at the top and its entry directly below its own anchor in
 * the object, before the blank line, and touches no other line.
 */
import { collectionBands } from './bands/collection-bands';
import { discoveryBands, profileBands } from './bands/people-bands';
import { sectionBands } from './bands/section-bands';
import { threadBands } from './bands/thread-bands';
import { timeBands } from './bands/time-bands';
import type { BandSource, SurfaceKind } from './types';

export const BAND_SOURCES: Partial<Record<SurfaceKind, BandSource>> = {
  // s16-06 home-feed
  feed: timeBands,

  // s16-20 posts-threads
  thread: threadBands,

  // s16-21 people-discovery
  discovery: discoveryBands,
  profile: profileBands,

  // s16-24 inbox-collections
  inbox: timeBands,
  collection: collectionBands,

  // s16-26 reading-surfaces
  reading: sectionBands,
};
