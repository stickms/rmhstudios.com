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
    case 'pg-home-hero':
      return t('media-pg-home-hero-alt', { ns: 'c-rmh-pmc', defaultValue: 'A city at night from a drone, in black and white' });
    case 'pg-home-band':
      return t('media-pg-home-band-alt', { ns: 'c-rmh-pmc', defaultValue: 'An aerial view of a town street glowing orange at night' });
    case 'pg-capabilities':
      return t('media-pg-capabilities-alt', { ns: 'c-rmh-pmc', defaultValue: 'A dense city seen from above at night, lit windows to the horizon' });
    case 'pg-operations':
      return t('media-pg-operations-alt', { ns: 'c-rmh-pmc', defaultValue: 'A rainy night street under streetlights' });
    case 'pg-newsroom':
      return t('media-pg-newsroom-alt', { ns: 'c-rmh-pmc', defaultValue: 'A lit broadcast tower against a starry night sky' });
    case 'pg-careers':
      return t('media-pg-careers-alt', { ns: 'c-rmh-pmc', defaultValue: 'A uniformed guard in a hi-vis vest checking a phone beside a lit kiosk at night' });
    case 'pg-careers-band':
      return t('media-pg-careers-band-alt', { ns: 'c-rmh-pmc', defaultValue: 'A person in silhouette at a window at dusk, the city blurred behind' });
    case 'pg-command':
      return t('media-pg-command-alt', { ns: 'c-rmh-pmc', defaultValue: 'A man seated in a dim control room, banks of camera feeds behind him' });
    case 'pg-command-band':
      return t('media-pg-command-band-alt', { ns: 'c-rmh-pmc', defaultValue: 'A hooded figure in silhouette before tall open windows at night' });
    case 'pg-contact':
      return t('media-pg-contact-alt', { ns: 'c-rmh-pmc', defaultValue: 'A dim corridor of glass partitions with a lit doorway at the far end' });
    case 'pg-contact-band':
      return t('media-pg-contact-band-alt', { ns: 'c-rmh-pmc', defaultValue: 'A black desk phone and a red lamp on a steel desk in a dark office' });
    case 'pg-article':
      return t('media-pg-article-alt', { ns: 'c-rmh-pmc', defaultValue: 'An empty concrete hall at night with columns and one lit door' });
    case 'um-special-operations':
      return t('media-um-special-operations-alt', { ns: 'c-rmh-pmc', defaultValue: 'A tactical team moving through a dark interior' });
    case 'um-intelligence':
      return t('media-um-intelligence-alt-v2', { ns: 'c-rmh-pmc', defaultValue: 'Officers watching a wall of security camera feeds in a dark room' });
    case 'um-influence':
      return t('media-um-influence-alt-v2', { ns: 'c-rmh-pmc', defaultValue: 'A printing press running in a dark print hall' });
    case 'um-protective-services':
      return t('media-um-protective-services-alt-v2', { ns: 'c-rmh-pmc', defaultValue: 'A black SUV standing on a cliff edge in the rain, in black and white' });
    case 'um-sovereign-solutions':
      return t('media-um-sovereign-solutions-alt-v2', { ns: 'c-rmh-pmc', defaultValue: 'An aerial view of a floodlit palace at night' });
    case 'u-blade-regiment':
      return t('media-u-blade-regiment-alt', { ns: 'c-rmh-pmc', defaultValue: 'Operators in a smoky, orange-lit room, one kneeling with a rifle' });
    case 'u-lantern-recovery-group':
      return t('media-u-lantern-recovery-group-alt', { ns: 'c-rmh-pmc', defaultValue: 'Four helmeted operators advancing with weapon lights against a yellow haze' });
    case 'u-blackthorn-detachment':
      return t('media-u-blackthorn-detachment-alt', { ns: 'c-rmh-pmc', defaultValue: 'Two operators in silhouette behind shafts of yellow light in smoke' });
    case 'u-nightjar-aviation-squadron':
      return t('media-u-nightjar-aviation-squadron-alt', { ns: 'c-rmh-pmc', defaultValue: 'A helicopter at night over snow' });
    case 'u-undertow-raiding-flotilla':
      return t('media-u-undertow-raiding-flotilla-alt', { ns: 'c-rmh-pmc', defaultValue: 'A harbour at night, a yacht at the quay' });
    case 'u-special-reconnaissance':
      return t('media-u-special-reconnaissance-alt', { ns: 'c-rmh-pmc', defaultValue: 'A coin-operated viewing scope facing a city of lights at night' });
    case 'u-counter-surveillance':
      return t('media-u-counter-surveillance-alt', { ns: 'c-rmh-pmc', defaultValue: 'A security camera and floodlight on a pole against a dark blue sky' });
    case 'u-all-source-analysis':
      return t('media-u-all-source-analysis-alt', { ns: 'c-rmh-pmc', defaultValue: 'Satellite dishes in silhouette on a rooftop against a pink dusk sky' });
    case 'u-information-operations':
      return t('media-u-information-operations-alt', { ns: 'c-rmh-pmc', defaultValue: 'A crowd seen from behind in a dark hall, facing a window onto an empty plain' });
    case 'u-civil-affairs':
      return t('media-u-civil-affairs-alt', { ns: 'c-rmh-pmc', defaultValue: 'People walking a rain-soaked cobbled street at night under one streetlight' });
    case 'u-close-protection':
      return t('media-u-close-protection-alt', { ns: 'c-rmh-pmc', defaultValue: 'Men in dark suits walking together across a wet plaza at night' });
    case 'u-critical-site-security':
      return t('media-u-critical-site-security-alt', { ns: 'c-rmh-pmc', defaultValue: 'A floodlit power station venting steam over a city at night' });
    case 'u-expeditionary-logistics':
      return t('media-u-expeditionary-logistics-alt', { ns: 'c-rmh-pmc', defaultValue: 'Rows of shipping containers in a yard under a starry sky' });
    case 'u-unconventional-warfare':
      return t('media-u-unconventional-warfare-alt', { ns: 'c-rmh-pmc', defaultValue: 'Three figures walking a wet, foggy street at night' });
    case 'u-strategic-advisory':
      return t('media-u-strategic-advisory-alt', { ns: 'c-rmh-pmc', defaultValue: 'A person sitting alone facing a large blank projection screen in a dark room' });
    case 'u-foreign-internal-defense':
      return t('media-u-foreign-internal-defense-alt', { ns: 'c-rmh-pmc', defaultValue: 'An instructor in kit aiming a rifle through a doorway in a bare concrete building' });
    case 'op-overdrive':
      return t('media-op-overdrive-alt', { ns: 'c-rmh-pmc', defaultValue: 'Three black armoured vehicles on a wet road at night' });
    case 'op-no-reservations':
      return t('media-op-no-reservations-alt', { ns: 'c-rmh-pmc', defaultValue: 'Three figures walking a dark cobbled alley beside a lit sign' });
    case 'op-exodus':
      return t('media-op-exodus-alt', { ns: 'c-rmh-pmc', defaultValue: 'Fishing boats on a night shore' });
  }
}

/** The description of a video id's poster still; undefined for a still-only id. */
export function mediaPosterAlt(t: PmcT, id: PmcMediaId): string | undefined {
  switch (id) {
    case 'pg-home-hero':
      return t('media-pg-home-hero-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'A lit city skyline at night, with a floodlit civic tower in violet' });
    case 'pg-operations':
      return t('media-pg-operations-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'Container cranes and stacked shipping containers lit at night' });
    case 'um-special-operations':
      return t('media-um-special-operations-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'An operator in silhouette aiming a rifle with a red laser through smoke' });
    case 'um-intelligence':
      return t('media-um-intelligence-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'A man with his hands behind his head, facing a wall of surveillance screens' });
    case 'um-influence':
      return t('media-um-influence-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'A lone man standing among printing presses in a dark workshop' });
    case 'um-protective-services':
      return t('media-um-protective-services-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'A black SUV speeding through a blur of night lights' });
    case 'um-sovereign-solutions':
      return t('media-um-sovereign-solutions-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'Men in suits seated along a table in a dim wood-panelled room' });
    case 'u-nightjar-aviation-squadron':
      return t('media-u-nightjar-aviation-squadron-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'An attack helicopter hovering at dusk above a snow-capped ridge' });
    case 'u-undertow-raiding-flotilla':
      return t('media-u-undertow-raiding-flotilla-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'Moored boats at a lit riverside quay at night, a bridge behind' });
    case 'op-exodus':
      return t('media-op-exodus-poster-alt', { ns: 'c-rmh-pmc', defaultValue: 'Men standing on a pier beside moored fishing boats at dusk' });
    default:
      return undefined;
  }
}
