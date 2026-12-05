/**
 * RMH PMC media manifest. The ONLY place a media path is written: pages name a
 * `PmcMediaId` and the primitives (BackgroundVideo, Rail, PinnedSteps) resolve
 * it here. Files live in `public/rmh-pmc/media/` and may not exist yet; every
 * consumer degrades to the poster, then to a gunmetal block, never a broken
 * element.
 *
 * `alt` is an i18n key plus its English default. Resolve it with `mediaAlt` /
 * `mediaPosterAlt` (`media-alt.ts`), which write each key as a literal `t()` call
 * so the extractor sees it; a test keeps those defaults equal to these. A video entry also
 * has `posterAlt`, because its poster is a borrowed still, not a frame of the
 * footage; show whichever element is on screen with its own description.
 */
export type PmcMediaId =
  | 'hero'
  | 'special-operations'
  | 'aviation'
  | 'maritime'
  | 'intelligence'
  | 'influence'
  | 'protective'
  | 'sovereign'
  | 'operations'
  | 'overdrive'
  | 'no-reservations'
  | 'exodus'
  | 'careers'
  | 'command'
  | 'swat-1'
  | 'swat-2'
  | 'swat-3'
  | 'swat-4'
  | 'swat-5'
  | 'swat-6'
  | 'still-home'
  | 'still-capabilities'
  | 'still-operations'
  | 'still-newsroom'
  | 'still-careers'
  | 'still-command'
  | 'still-contact';

export interface PmcMediaAlt {
  key: string;
  default: string;
}

export interface PmcMedia {
  /** Looping footage. Optional: a still-only entry shows the poster. */
  video?: string;
  poster: string;
  /** Describes the video. For a still-only entry it describes the poster. */
  alt: PmcMediaAlt;
  /** Describes the poster still. Present exactly when `video` is, because the poster is a different picture. */
  posterAlt?: PmcMediaAlt;
}

const BASE = '/rmh-pmc/media';

/**
 * `file` is the video's basename (omit for a still-only entry); `still` is the
 * poster's basename. Both name files that exist in `public/rmh-pmc/media/`.
 * There are no extracted poster frames, so a video borrows a related still.
 * Ids with no dedicated file map to the closest existing still or video.
 */
function entry(id: PmcMediaId, still: string, alt: string, video?: string, posterAlt?: string): PmcMedia {
  return {
    ...(video ? { video: `${BASE}/${video}.mp4` } : {}),
    poster: `${BASE}/${still}.jpg`,
    alt: { key: `media-${id}-alt`, default: alt },
    ...(video && posterAlt ? { posterAlt: { key: `media-${id}-poster-alt`, default: posterAlt } } : {}),
  };
}

export const MEDIA: Record<PmcMediaId, PmcMedia> = {
  hero: entry('hero', 'swat-1', 'A city at night from a drone, in black and white', 'hero', 'Four operators in a smoky, orange-lit interior'),
  'special-operations': entry('special-operations', 'swat-1', 'A tactical team moving through a dark interior', 'special-operations', 'Four operators in a smoky, orange-lit interior'),
  aviation: entry('aviation', 'swat-3', 'A helicopter at night over snow', 'aviation', 'A team resting in a brick tunnel'),
  maritime: entry('maritime', 'swat-5', 'A harbour at night, a yacht at the quay', 'maritime', 'A silhouetted team breaching into orange smoke'),
  intelligence: entry('intelligence', 'control-room', 'A drone view of an urban nightscape', 'intelligence', 'A man facing a wall of screens'),
  influence: entry('influence', 'control-room', 'A man facing a wall of screens'),
  protective: entry('protective', 'swat-6', 'Two operators in a dark corridor under a single light'),
  sovereign: entry('sovereign', 'operator-silhouette', 'A greyscale aerial view of a city at night', 'sovereign', 'A soldier in black and white, silhouetted against the sky'),
  operations: entry('operations', 'swat-2', 'A rainy night street under streetlights', 'operations', 'An operator with a red laser in a smoky dark room'),
  overdrive: entry('overdrive', 'swat-4', 'A team with green laser sights in smoke'),
  'no-reservations': entry('no-reservations', 'swat-5', 'A silhouetted team breaching into orange smoke'),
  exodus: entry('exodus', 'swat-4', 'Fishing boats on a night shore', 'exodus', 'A team with green laser sights in smoke'),
  careers: entry('careers', 'training', 'An operator aiming in yellow light'),
  command: entry('command', 'ops-center', 'A man at surveillance monitors in the operations centre'),
  'swat-1': entry('swat-1', 'swat-1', 'Four operators in a smoky, orange-lit interior'),
  'swat-2': entry('swat-2', 'swat-2', 'An operator with a red laser in a smoky dark room'),
  'swat-3': entry('swat-3', 'swat-3', 'A team resting in a brick tunnel'),
  'swat-4': entry('swat-4', 'swat-4', 'A team with green laser sights in smoke'),
  'swat-5': entry('swat-5', 'swat-5', 'A silhouetted team breaching into orange smoke'),
  'swat-6': entry('swat-6', 'swat-6', 'Two operators in a dark corridor under top light'),
  'still-home': entry('still-home', 'swat-5', 'A silhouetted team breaching into orange smoke'),
  'still-capabilities': entry('still-capabilities', 'swat-3', 'A team resting in a brick tunnel'),
  'still-operations': entry('still-operations', 'swat-2', 'An operator with a red laser in a smoky dark room'),
  'still-newsroom': entry('still-newsroom', 'control-room', 'A man facing a wall of screens'),
  'still-careers': entry('still-careers', 'training', 'An operator aiming in yellow light'),
  'still-command': entry('still-command', 'ops-center', 'A man at surveillance monitors'),
  'still-contact': entry('still-contact', 'operator-silhouette', 'A soldier in silhouette against the sky'),
};
