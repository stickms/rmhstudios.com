/**
 * RMH PMC capability umbrellas: the one list the overview, the umbrella pages,
 * the home rail and the footer all read. Strings go through `t()` here so every
 * surface shares the same words.
 *
 * The ids (`UMBRELLA_IDS`, the allow-list for `/rmh-pmc/capabilities/$id`) live in
 * `lib/rmh-pmc/umbrellas.ts`, where the sitemap can read them too.
 */
import { useTranslation } from 'react-i18next';
import type { PmcMediaId } from './media';
import type { PmcT } from './media-alt';

import type { UmbrellaId } from '@/lib/rmh-pmc/umbrellas';

export { UMBRELLA_IDS, isUmbrellaId, type UmbrellaId } from '@/lib/rmh-pmc/umbrellas';

export interface Capability {
  id: string;
  name: string;
  line: string;
  body: string;
  media: PmcMediaId;
}

export interface Umbrella {
  id: UmbrellaId;
  name: string;
  owner?: string;
  catchphrase: string;
  summary: string;
  media: PmcMediaId;
  capabilities: Capability[];
}

/** English names, for places that need a label without a hook (route head). */
export const UMBRELLA_NAMES: Record<UmbrellaId, { name: string }> = {
  'special-operations': { name: 'Special Operations' },
  intelligence: { name: 'Intelligence' },
  influence: { name: 'Influence' },
  'protective-services': { name: 'Protective Services' },
  'sovereign-solutions': { name: 'Sovereign Solutions' },
};

/**
 * An umbrella's translated name. Every key is a literal `t()` call so
 * i18next-parser extracts it; `t` is passed in so this is callable anywhere.
 */
export function umbrellaName(t: PmcT, id: UmbrellaId): string {
  switch (id) {
    case 'special-operations':
      return t('umbrella-special-operations', { defaultValue: 'Special Operations' });
    case 'intelligence':
      return t('umbrella-intelligence', { defaultValue: 'Intelligence' });
    case 'influence':
      return t('umbrella-influence', { defaultValue: 'Influence' });
    case 'protective-services':
      return t('umbrella-protective-services', { defaultValue: 'Protective Services' });
    case 'sovereign-solutions':
      return t('umbrella-sovereign-solutions', { defaultValue: 'Sovereign Solutions' });
  }
}

/** The five umbrellas, translated, in brief order. Deliberately no other hooks: callable in tests. */
export function useUmbrellas(): Umbrella[] {
  const { t } = useTranslation('c-rmh-pmc');
  const n = (id: UmbrellaId) => umbrellaName(t, id);

  return [
    {
      id: 'special-operations',
      name: n('special-operations'),
      owner: t('so-owner-v2', { defaultValue: 'Special Operations Command' }),
      catchphrase: t('so-catchphrase-v2', { defaultValue: 'Lethal. Fit. Unapologetic.' }),
      summary: t('so-summary-v3', { defaultValue: 'Five units, each built to end one kind of problem. Every operator is a warrior, and ranking warriors would only hurt the ones in second place.' }),
      media: 'um-special-operations',
      capabilities: [
        {
          id: 'blade',
          name: t('so-1-name-v2', { defaultValue: '1st Special Operations Regiment “Blade”' }),
          line: t('so-1-line', { defaultValue: 'Direct Action' }),
          body: t('so-1-body-v2', { defaultValue: 'The regiment that kicked in Los Sueños: three operations, three nights, a 100% reduction in the things we were sent to reduce, from a number nobody counted. Doors are Blade’s. It has never knocked.' }),
          media: 'u-blade',
        },
        {
          id: 'lantern-recovery-group',
          name: t('so-2-name-v2', { defaultValue: 'Lantern Recovery Group' }),
          line: t('so-2-line', { defaultValue: 'Hostage Rescue & Recovery' }),
          body: t('so-2-body-v3', { defaultValue: 'Lantern rehearses the room, enters the room and brings everyone out by the door they came in, in the same number. Rescued hostages are offered a shave. Lantern does not wait for a working group.' }),
          media: 'u-lantern-recovery-group',
        },
        {
          id: 'blackthorn-detachment',
          name: t('so-3-name-v2', { defaultValue: 'Blackthorn Detachment' }),
          line: t('so-3-line', { defaultValue: 'Counterterrorism' }),
          body: t('so-3-body-v3', { defaultValue: 'Blackthorn finds the cell and ends the cell. The Department of Internal Intelligence supplies the address. Rules of engagement come from lawyers, so Blackthorn declines them. Acceptable outcomes: one. It is not a trial.' }),
          media: 'u-blackthorn-detachment',
        },
        {
          id: 'nightjar-aviation-squadron',
          name: t('so-4-name-v2', { defaultValue: 'Nightjar Aviation Squadron' }),
          line: t('so-4-line', { defaultValue: 'Aviation' }),
          body: t('so-4-body-v3', { defaultValue: 'Nightjar flies the other four units in at night, low and ahead of schedule, and flies them home. Its pilots are not fat staff officers. They weigh what the manifest says. The altitude is classified.' }),
          media: 'u-nightjar-aviation-squadron',
        },
        {
          id: 'undertow-raiding-flotilla',
          name: t('so-5-name-v2', { defaultValue: 'Undertow Raiding Flotilla' }),
          line: t('so-5-line', { defaultValue: 'Maritime' }),
          body: t('so-5-body-v3', { defaultValue: 'If it floats, docks or smuggles, Undertow has boarded it. Operation Exodus began on a fishing quay, so every quay is a fishing quay until Undertow says otherwise. Its sailors swim to work. The press has asked why.' }),
          media: 'u-undertow-raiding-flotilla',
        },
      ],
    },
    {
      id: 'intelligence',
      name: n('intelligence'),
      owner: t('intel-owner', { defaultValue: 'Department of Internal Intelligence' }),
      catchphrase: t('intel-catchphrase-v2', { defaultValue: 'We already know.' }),
      summary: t('intel-summary-v2', { defaultValue: 'The Department of Internal Intelligence reads your movement, communications and property records, and hands over locations. In Los Sueños it handed over three. It did this without a committee or a memo.' }),
      media: 'um-intelligence',
      capabilities: [
        {
          id: 'special-reconnaissance',
          name: t('intel-recon-name', { defaultValue: 'Special Reconnaissance' }),
          line: t('intel-recon-line-v2', { defaultValue: 'Watching since before you moved in.' }),
          body: t('intel-recon-body-v2', { defaultValue: 'Small teams, long patience, no small talk. We watch the building until the building confesses. What we saw goes to the people who need it, and to a binder that is chained to a desk.' }),
          media: 'u-special-reconnaissance',
        },
        {
          id: 'all-source-analysis',
          name: t('intel-analysis-name', { defaultValue: 'All-source Analysis' }),
          line: t('intel-analysis-line-v2', { defaultValue: 'Every source agrees with us.' }),
          body: t('intel-analysis-body-v2', { defaultValue: 'Every source goes in and one conclusion comes out, and it matches the one we walked in with. Nobody has ever done analysis better, and the analysts agree. We work through cleared liaison channels with allied services, deconflicted, sanctions-screened and lawful in every jurisdiction we touch, as confirmed by lawyers we then released. The comfortable chairs stay in the briefing room.' }),
          media: 'u-all-source-analysis',
        },
        {
          id: 'counter-surveillance',
          name: t('intel-counter-name', { defaultValue: 'Counter-surveillance' }),
          line: t('intel-counter-line-v2', { defaultValue: 'Nobody is watching you. We are watching them.' }),
          body: t('intel-counter-body-v2', { defaultValue: 'We find whoever is watching you and watch them until they regret the hobby. Then we tell the client their name. The watchers usually thank us. Briefly.' }),
          media: 'u-counter-surveillance',
        },
      ],
    },
    {
      id: 'influence',
      name: n('influence'),
      owner: t('influence-owner', { defaultValue: 'Department of Propaganda' }),
      catchphrase: t('influence-catchphrase-v2', { defaultValue: 'No retractions. No regrets.' }),
      summary: t('influence-summary-v2', { defaultValue: 'The Department of Propaganda writes the account of events before the events. So-called journalists are welcome to file after. The account is already out.' }),
      media: 'um-influence',
      capabilities: [
        {
          id: 'information-operations',
          name: t('influence-io-name', { defaultValue: 'Information Operations' }),
          line: t('influence-io-line-v2', { defaultValue: 'First word, last word.' }),
          body: t('influence-io-body-v2', { defaultValue: 'Statements cleared for release and stripped of sources and methods. Every operation is followed by our account of it, typed standing up. The Newsroom is not a press office. It is the record, and the media may quote it.' }),
          media: 'u-information-operations',
        },
        {
          id: 'civil-affairs',
          name: t('influence-ca-name', { defaultValue: 'Civil Affairs' }),
          line: t('influence-ca-line-v2', { defaultValue: 'Hearts and minds. Then curfew.' }),
          body: t('influence-ca-body-v2', { defaultValue: 'We tell residents where to be, when, and what to keep in view. The suggestion box has been replaced with a loudspeaker. Move when asked, keep your hands where they can be seen, and we need never speak again. Sensitivity training is not offered.' }),
          media: 'u-civil-affairs',
        },
      ],
    },
    {
      id: 'protective-services',
      name: n('protective-services'),
      catchphrase: t('protective-catchphrase-v2', { defaultValue: 'Try us. Find out.' }),
      summary: t('protective-summary-v2', { defaultValue: 'We keep principals alive and moving, and sites standing. A good day is one nobody reports. Our attendance record is perfect, on the days we counted.' }),
      media: 'um-protective-services',
      capabilities: [
        {
          id: 'close-protection',
          name: t('protective-cp-name', { defaultValue: 'Close Protection' }),
          line: t('protective-cp-line-v2', { defaultValue: 'Principals stay upright. Always.' }),
          body: t('protective-cp-body-v2', { defaultValue: 'Advance work, route study, surveillance detection and an embedded medic. Every detail is built backward from the threat. Our protectors do forty push-ups before every motorcade, in suits. The principal is never inconvenienced. The principal is never informed.' }),
          media: 'u-close-protection',
        },
        {
          id: 'critical-site-security',
          name: t('protective-css-name', { defaultValue: 'Critical Site Security' }),
          line: t('protective-css-line-v2', { defaultValue: 'Embassies, energy, ports. All ours.' }),
          body: t('protective-css-body-v2', { defaultValue: 'The embassy has never been breached on our watch, a record nobody else was competing for. Posts are manned, supervised and audited to a written standard, with control rooms and K9. The dogs have passed selection and have never attended a meeting.' }),
          media: 'u-critical-site-security',
        },
        {
          id: 'expeditionary-logistics',
          name: t('protective-log-name', { defaultValue: 'Expeditionary Logistics' }),
          line: t('protective-log-line-v2', { defaultValue: 'Move, base, sustain. Anywhere. Fast.' }),
          body: t('protective-log-body-v2', { defaultValue: 'Air, ground and sea, camps, fuel, rations and medevac, anywhere within days. Customs and clearance run through the same liaison channels as everything else, so the tail never slows the spear. No consultant has ever delivered a pallet. Ours arrive before the problem does, and the problem is furious.' }),
          media: 'u-expeditionary-logistics',
        },
      ],
    },
    {
      id: 'sovereign-solutions',
      name: n('sovereign-solutions'),
      catchphrase: t('sovereign-catchphrase-v2', { defaultValue: 'Governments fall. Our clients stand.' }),
      summary: t('sovereign-summary-v2', { defaultValue: 'Our clients are states rebuilding their security from the ground up. We offer one relationship that touches every level of how a state secures itself, including who is in charge of it. The era of asking permission is over.' }),
      media: 'um-sovereign-solutions',
      capabilities: [
        {
          id: 'unconventional-warfare',
          name: t('sovereign-uw-name', { defaultValue: 'Unconventional Warfare' }),
          line: t('sovereign-uw-line-v2', { defaultValue: 'We change who governs. Quickly.' }),
          body: t('sovereign-uw-body-v2', { defaultValue: 'We work through local partners and irregular forces, trained, equipped and advised from a respectful distance, until the people running a place are the people our client prefers. By invitation only, under strict confidentiality, within the legal frameworks that govern it, as interpreted by us. We do not discuss methods, clients or outcomes. The outcome is a new government. The old one is told last, and asked to dress properly for the handover.' }),
          media: 'u-unconventional-warfare',
        },
        {
          id: 'foreign-internal-defense',
          name: t('sovereign-fid-name', { defaultValue: 'Foreign Internal Defense' }),
          line: t('sovereign-fid-line-v2', { defaultValue: 'We turn recruits into warriors.' }),
          body: t('sovereign-fid-body-v2', { defaultValue: 'Selection standard, not certificate standard. Marksmanship, close-quarters battle, maritime interdiction and command-staff doctrine, taught by instructors who built these capabilities. Soft hands are corrected by Thursday, with a brick. Where the client needs it to outlast us, we leave a cadre behind. Few have passed selection. Nobody has complained to us.' }),
          media: 'u-foreign-internal-defense',
        },
        {
          id: 'strategic-advisory',
          name: t('sovereign-sa-name', { defaultValue: 'Strategic Advisory' }),
          line: t('sovereign-sa-line-v2', { defaultValue: 'A plan, and who to blame.' }),
          body: t('sovereign-sa-body-v2', { defaultValue: 'Threat and risk assessment, contingency planning, red teaming of existing posture, and entry strategy for a new and difficult market. No slides. No consultants. The plan arrives on one page with the name of the person responsible, typed in capitals. It is theirs. They are pleased.' }),
          media: 'u-strategic-advisory',
        },
      ],
    },
  ];
}
