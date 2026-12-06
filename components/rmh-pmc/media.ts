/**
 * RMH PMC media manifest. The ONLY place a media path is written: pages name a
 * `PmcMediaId` and the primitives (BackgroundVideo, Still) resolve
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
  | 'pg-home-hero'
  | 'pg-home-band'
  | 'pg-capabilities'
  | 'pg-operations'
  | 'pg-newsroom'
  | 'pg-careers'
  | 'pg-careers-band'
  | 'pg-command'
  | 'pg-command-band'
  | 'pg-contact'
  | 'pg-contact-band'
  | 'pg-article'
  | 'um-special-operations'
  | 'um-intelligence'
  | 'um-influence'
  | 'um-protective-services'
  | 'um-sovereign-solutions'
  | 'u-blade'
  | 'u-lantern-recovery-group'
  | 'u-blackthorn-detachment'
  | 'u-nightjar-aviation-squadron'
  | 'u-undertow-raiding-flotilla'
  | 'u-special-reconnaissance'
  | 'u-counter-surveillance'
  | 'u-all-source-analysis'
  | 'u-information-operations'
  | 'u-civil-affairs'
  | 'u-close-protection'
  | 'u-critical-site-security'
  | 'u-expeditionary-logistics'
  | 'u-unconventional-warfare'
  | 'u-strategic-advisory'
  | 'u-foreign-internal-defense'
  | 'op-overdrive'
  | 'op-no-reservations'
  | 'op-exodus';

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
  /** CSS object-position for the poster when a picture is cropped; omitted means centred. */
  focus?: string;
}

const BASE = '/rmh-pmc/media';

/**
 * One entry per picture slot. The poster is always `<id>.jpg`; `video` is the
 * basename of the looping footage in `public/rmh-pmc/media/` (omit for a still-only slot).
 * A video slot keeps the video's own `alt` and gets `posterAlt` for the still.
 */
function entry(id: PmcMediaId, alt: string, video?: string, posterAlt?: string, altKey = `media-${id}-alt`, focus?: string): PmcMedia {
  return {
    ...(video ? { video: `${BASE}/${video}.mp4` } : {}),
    poster: `${BASE}/${id}.jpg`,
    alt: { key: altKey, default: alt },
    ...(focus ? { focus } : {}),
    ...(video && posterAlt ? { posterAlt: { key: `media-${id}-poster-alt`, default: posterAlt } } : {}),
  };
}

export const MEDIA: Record<PmcMediaId, PmcMedia> = {
  'pg-home-hero': entry('pg-home-hero', 'A city at night from a drone, in black and white', 'hero', 'A lit city skyline at night, with a floodlit civic tower in violet'),
  'pg-home-band': entry('pg-home-band', 'An aerial view of a town street glowing orange at night'),
  'pg-capabilities': entry('pg-capabilities', 'A dense city seen from above at night, lit windows to the horizon'),
  'pg-operations': entry('pg-operations', 'A rainy night street under streetlights', 'operations', 'Container cranes and stacked shipping containers lit at night'),
  'pg-newsroom': entry('pg-newsroom', 'A lit broadcast tower against a starry night sky'),
  'pg-careers': entry('pg-careers', 'A uniformed guard in a hi-vis vest checking a phone beside a lit kiosk at night'),
  'pg-careers-band': entry('pg-careers-band', 'A person in silhouette at a window at dusk, the city blurred behind'),
  'pg-command': entry('pg-command', 'A man seated in a dim control room, banks of camera feeds behind him'),
  'pg-command-band': entry('pg-command-band', 'A hooded figure in silhouette before tall open windows at night'),
  'pg-contact': entry('pg-contact', 'A dim corridor of glass partitions with a lit doorway at the far end'),
  'pg-contact-band': entry('pg-contact-band', 'A black desk phone and a red lamp on a steel desk in a dark office'),
  'pg-article': entry('pg-article', 'An empty concrete hall at night with columns and one lit door'),
  'um-special-operations': entry('um-special-operations', 'A tactical team moving through a dark interior', 'special-operations', 'An operator in silhouette aiming a rifle with a red laser through smoke'),
  // Each umbrella has its own footage (no two share a clip). A changed description gets a new key.
  'um-intelligence': entry('um-intelligence', 'Officers watching a wall of security camera feeds in a dark room', 'intelligence', 'A man with his hands behind his head, facing a wall of surveillance screens', 'media-um-intelligence-alt-v2'),
  'um-influence': entry('um-influence', 'A printing press running in a dark print hall', 'influence', 'A lone man standing among printing presses in a dark workshop', 'media-um-influence-alt-v2'),
  'um-protective-services': entry('um-protective-services', 'A black SUV standing on a cliff edge in the rain, in black and white', 'protective-services', 'A black SUV speeding through a blur of night lights', 'media-um-protective-services-alt-v2'),
  'um-sovereign-solutions': entry('um-sovereign-solutions', 'An aerial view of a floodlit palace at night', 'sovereign', 'Men in suits seated along a table in a dim wood-panelled room', 'media-um-sovereign-solutions-alt-v2'),
  'u-blade': entry('u-blade', 'Operators in a smoky, orange-lit room, one kneeling with a rifle'),
  'u-lantern-recovery-group': entry('u-lantern-recovery-group', 'Four helmeted operators advancing with weapon lights against a yellow haze'),
  'u-blackthorn-detachment': entry('u-blackthorn-detachment', 'Two operators in silhouette behind shafts of yellow light in smoke', undefined, undefined, undefined, '30% 50%'),
  'u-nightjar-aviation-squadron': entry('u-nightjar-aviation-squadron', 'A helicopter at night over snow', 'aviation', 'An attack helicopter hovering at dusk above a snow-capped ridge'),
  'u-undertow-raiding-flotilla': entry('u-undertow-raiding-flotilla', 'A harbour at night, a yacht at the quay', 'maritime', 'Moored boats at a lit riverside quay at night, a bridge behind'),
  'u-special-reconnaissance': entry('u-special-reconnaissance', 'A coin-operated viewing scope facing a city of lights at night'),
  'u-counter-surveillance': entry('u-counter-surveillance', 'A security camera and floodlight on a pole against a dark blue sky', undefined, undefined, undefined, '72% 50%'),
  'u-all-source-analysis': entry('u-all-source-analysis', 'Satellite dishes in silhouette on a rooftop against a pink dusk sky', undefined, undefined, undefined, '60% 50%'),
  'u-information-operations': entry('u-information-operations', 'A crowd seen from behind in a dark hall, facing a window onto an empty plain'),
  'u-civil-affairs': entry('u-civil-affairs', 'People walking a rain-soaked cobbled street at night under one streetlight'),
  'u-close-protection': entry('u-close-protection', 'Men in dark suits walking together across a wet plaza at night'),
  'u-critical-site-security': entry('u-critical-site-security', 'A floodlit power station venting steam over a city at night', undefined, undefined, undefined, '75% 50%'),
  'u-expeditionary-logistics': entry('u-expeditionary-logistics', 'Rows of shipping containers in a yard under a starry sky'),
  'u-unconventional-warfare': entry('u-unconventional-warfare', 'Three figures walking a wet, foggy street at night'),
  'u-strategic-advisory': entry('u-strategic-advisory', 'A person sitting alone facing a large blank projection screen in a dark room'),
  'u-foreign-internal-defense': entry('u-foreign-internal-defense', 'An instructor in kit aiming a rifle through a doorway in a bare concrete building'),
  'op-overdrive': entry('op-overdrive', 'Three black armoured vehicles on a wet road at night'),
  'op-no-reservations': entry('op-no-reservations', 'Three figures walking a dark cobbled alley beside a lit sign'),
  'op-exodus': entry('op-exodus', 'Fishing boats on a night shore', 'exodus', 'Men standing on a pier beside moored fishing boats at dusk'),
};
