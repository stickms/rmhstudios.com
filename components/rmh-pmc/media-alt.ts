/**
 * RMH PMC media descriptions as literal `t()` calls, so i18next-parser finds
 * every key (a variable key is never extracted and every locale would silently
 * serve English). `ns` is spelled out because this file has no `useTranslation`
 * for the parser to read the namespace from. Each default equals the English in `media.ts`; a test holds
 * the two together. `t` is passed in so the functions stay pure and testable.
 */
import type { PmcMediaId } from './media';

export type PmcT = (key: string, options: { ns?: string; defaultValue: string }) => string;

/** The description of the id's video (or, for a still-only id, of its poster). */
export function mediaAlt(t: PmcT, id: PmcMediaId): string {
  switch (id) {
    case 'hero':
      return t('media-hero-alt', { ns: 'c-rmh-pmc', defaultValue: 'A city at night from a drone, in black and white' });
    case 'special-operations':
      return t('media-special-operations-alt', { ns: 'c-rmh-pmc', defaultValue: 'A tactical team moving through a dark interior' });
    case 'aviation':
      return t('media-aviation-alt', { ns: 'c-rmh-pmc', defaultValue: 'A helicopter at night over snow' });
    case 'maritime':
      return t('media-maritime-alt', { ns: 'c-rmh-pmc', defaultValue: 'A harbour at night, a yacht at the quay' });
    case 'intelligence':
      return t('media-intelligence-alt', { ns: 'c-rmh-pmc', defaultValue: 'A drone view of an urban nightscape' });
    case 'influence':
      return t('media-influence-alt', { ns: 'c-rmh-pmc', defaultValue: 'A man facing a wall of screens' });
    case 'protective':
      return t('media-protective-alt', { ns: 'c-rmh-pmc', defaultValue: 'Two operators in a dark corridor under a single light' });
    case 'sovereign':
      return t('media-sovereign-alt', { ns: 'c-rmh-pmc', defaultValue: 'A greyscale aerial view of a city at night' });
    case 'operations':
      return t('media-operations-alt', { ns: 'c-rmh-pmc', defaultValue: 'A rainy night street under streetlights' });
    case 'overdrive':
      return t('media-overdrive-alt', { ns: 'c-rmh-pmc', defaultValue: 'A team with green laser sights in smoke' });
    case 'no-reservations':
      return t('media-no-reservations-alt', { ns: 'c-rmh-pmc', defaultValue: 'A silhouetted team breaching into orange smoke' });
    case 'exodus':
      return t('media-exodus-alt', { ns: 'c-rmh-pmc', defaultValue: 'Fishing boats on a night shore' });
    case 'careers':
      return t('media-careers-alt', { ns: 'c-rmh-pmc', defaultValue: 'An operator aiming in yellow light' });
    case 'command':
      return t('media-command-alt', { ns: 'c-rmh-pmc', defaultValue: 'A man at surveillance monitors in the operations centre' });
    case 'swat-1':
      return t('media-swat-1-alt', { ns: 'c-rmh-pmc', defaultValue: 'Four operators in a smoky, orange-lit interior' });
    case 'swat-2':
      return t('media-swat-2-alt', { ns: 'c-rmh-pmc', defaultValue: 'An operator with a red laser in a smoky dark room' });
    case 'swat-3':
      return t('media-swat-3-alt', { ns: 'c-rmh-pmc', defaultValue: 'A team resting in a brick tunnel' });
    case 'swat-4':
      return t('media-swat-4-alt', { ns: 'c-rmh-pmc', defaultValue: 'A team with green laser sights in smoke' });
    case 'swat-5':
      return t('media-swat-5-alt', { ns: 'c-rmh-pmc', defaultValue: 'A silhouetted team breaching into orange smoke' });
    case 'swat-6':
      return t('media-swat-6-alt', { ns: 'c-rmh-pmc', defaultValue: 'Two operators in a dark corridor under top light' });
    case 'still-home':
      return t('media-still-home-alt', { ns: 'c-rmh-pmc', defaultValue: 'A silhouetted team breaching into orange smoke' });
    case 'still-capabilities':
      return t('media-still-capabilities-alt', { ns: 'c-rmh-pmc', defaultValue: 'A team resting in a brick tunnel' });
    case 'still-operations':
      return t('media-still-operations-alt', { ns: 'c-rmh-pmc', defaultValue: 'An operator with a red laser in a smoky dark room' });
    case 'still-newsroom':
      return t('media-still-newsroom-alt', { ns: 'c-rmh-pmc', defaultValue: 'A man facing a wall of screens' });
    case 'still-careers':
      return t('media-still-careers-alt', { ns: 'c-rmh-pmc', defaultValue: 'An operator aiming in yellow light' });
    case 'still-command':
      return t('media-still-command-alt', { ns: 'c-rmh-pmc', defaultValue: 'A man at surveillance monitors' });
    case 'still-contact':
      return t('media-still-contact-alt', { ns: 'c-rmh-pmc', defaultValue: 'A soldier in silhouette against the sky' });
  }
}

/** The description of a video id's poster still; undefined for a still-only id. */
export function mediaPosterAlt(t: PmcT, id: PmcMediaId): string | undefined {
  switch (id) {
    case 'hero':
      return t('media-hero-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'Four operators in a smoky, orange-lit interior' });
    case 'special-operations':
      return t('media-special-operations-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'Four operators in a smoky, orange-lit interior' });
    case 'aviation':
      return t('media-aviation-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'A team resting in a brick tunnel' });
    case 'maritime':
      return t('media-maritime-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'A silhouetted team breaching into orange smoke' });
    case 'intelligence':
      return t('media-intelligence-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'A man facing a wall of screens' });
    case 'sovereign':
      return t('media-sovereign-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'A soldier in black and white, silhouetted against the sky' });
    case 'operations':
      return t('media-operations-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'An operator with a red laser in a smoky dark room' });
    case 'exodus':
      return t('media-exodus-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'A team with green laser sights in smoke' });
    default:
      return undefined;
  }
}
