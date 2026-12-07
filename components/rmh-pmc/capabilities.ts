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
      catchphrase: t('so-catchphrase', { defaultValue: 'Decisive by design.' }),
      summary: t('so-summary-v4', { defaultValue: 'Special Operations Command fields five units, each built for one kind of problem: the door, the hostage, the cell, the flight and the quay. Every operator is a warrior.' }),
      media: 'um-special-operations',
      capabilities: [
        {
          id: 'blade',
          name: t('so-1-name-v3', { defaultValue: '1st Special Operations Group (Blade)' }),
          line: t('so-1-line', { defaultValue: 'Direct Action' }),
          body: t('so-1-body-v3', { defaultValue: 'The 1st Special Operations Group (Blade) is our premier direct action group: raids, high-risk entries and the seizure of defended buildings. It went into Los Sueños for three operations in three nights, a 100% reduction. Blade has never knocked.' }),
          media: 'u-blade',
        },
        {
          id: 'lantern-recovery-group',
          name: t('so-2-name-v2', { defaultValue: 'Lantern Recovery Group' }),
          line: t('so-2-line', { defaultValue: 'Hostage Rescue & Recovery' }),
          body: t('so-2-body-v5', { defaultValue: 'Like a lantern through the dark, the Lantern Recovery Group finds the people nobody else can reach and brings them home. It rehearses the room, enters it and returns every hostage by the door they came in. The count going out matches the count coming in. We check it twice.' }),
          media: 'u-lantern-recovery-group',
        },
        {
          id: 'blackthorn-detachment',
          name: t('so-3-name-v2', { defaultValue: 'Blackthorn Detachment' }),
          line: t('so-3-line', { defaultValue: 'Counterterrorism' }),
          body: t('so-3-body-v4', { defaultValue: 'Like the thorn in the hedge that nobody sees until it is too late, the Blackthorn Detachment is our counterterrorism force. It finds the cell, fixes it and ends it, from addresses the Department of Internal Intelligence supplies. Its acceptable outcomes number one.' }),
          media: 'u-blackthorn-detachment',
        },
        {
          id: 'nightjar-aviation-squadron',
          name: t('so-4-name-v2', { defaultValue: 'Nightjar Aviation Squadron' }),
          line: t('so-4-line', { defaultValue: 'Aviation' }),
          body: t('so-4-body-v4', { defaultValue: 'Like the nightjar that hunts after dark, the Nightjar Aviation Squadron flies the other four units in at night, low and ahead of schedule, and flies them home. It inserts assault teams and recovers casualties. The altitude is classified.' }),
          media: 'u-nightjar-aviation-squadron',
        },
        {
          id: 'undertow-raiding-flotilla',
          name: t('so-5-name-v2', { defaultValue: 'Undertow Raiding Flotilla' }),
          line: t('so-5-line', { defaultValue: 'Maritime' }),
          body: t('so-5-body-v4', { defaultValue: 'Like the undertow beneath a calm harbour, the Undertow Raiding Flotilla takes ships, quays and coastline from the water. It boards vessels and secures ports, and Operation Exodus began on a fishing quay. Its sailors swim to work. The press has asked why.' }),
          media: 'u-undertow-raiding-flotilla',
        },
      ],
    },
    {
      id: 'intelligence',
      name: n('intelligence'),
      owner: t('intel-owner', { defaultValue: 'Department of Internal Intelligence' }),
      catchphrase: t('intel-catchphrase', { defaultValue: 'Total awareness.' }),
      summary: t('intel-summary-v3', { defaultValue: 'The Department of Internal Intelligence reads your movement, communications and property records, and hands over locations. In Los Sueños it handed over three, without a committee or a memo.' }),
      media: 'um-intelligence',
      capabilities: [
        {
          id: 'special-reconnaissance',
          name: t('intel-recon-name', { defaultValue: 'Special Reconnaissance' }),
          line: t('intel-recon-line-v2', { defaultValue: 'Watching since before you moved in.' }),
          body: t('intel-recon-body-v3', { defaultValue: 'Special Reconnaissance is the Department of Internal Intelligence’s covert observation force. Small teams watch buildings, routes and people, then report to the units that need it. The binder it fills is chained to a desk.' }),
          media: 'u-special-reconnaissance',
        },
        {
          id: 'all-source-analysis',
          name: t('intel-analysis-name', { defaultValue: 'All-source Analysis' }),
          line: t('intel-analysis-line-v2', { defaultValue: 'Every source agrees with us.' }),
          body: t('intel-analysis-body-v3', { defaultValue: 'All-source Analysis is the Department of Internal Intelligence’s fusion cell. It takes reporting from every source, tests it and issues one assessment a commander can act on. It works through cleared liaison channels with allied services, deconflicted, sanctions-screened and lawful in every jurisdiction it touches. Every conclusion matches the one we walked in with, which saves time.' }),
          media: 'u-all-source-analysis',
        },
        {
          id: 'counter-surveillance',
          name: t('intel-counter-name', { defaultValue: 'Counter-surveillance' }),
          line: t('intel-counter-line-v2', { defaultValue: 'Nobody is watching you. We are watching them.' }),
          body: t('intel-counter-body-v3', { defaultValue: 'Counter-surveillance is the Department of Internal Intelligence’s answer to watchers. We detect hostile collection and name who is behind it, then watch them until they regret the hobby.' }),
          media: 'u-counter-surveillance',
        },
      ],
    },
    {
      id: 'influence',
      name: n('influence'),
      owner: t('influence-owner', { defaultValue: 'Department of Propaganda' }),
      catchphrase: t('influence-catchphrase', { defaultValue: 'The truth, finalised.' }),
      summary: t('influence-summary-v3', { defaultValue: 'The Department of Propaganda runs information operations and civil affairs, and writes the account of events before the events. So-called journalists may file after. The account is already out.' }),
      media: 'um-influence',
      capabilities: [
        {
          id: 'information-operations',
          name: t('influence-io-name', { defaultValue: 'Information Operations' }),
          line: t('influence-io-line-v2', { defaultValue: 'First word, last word.' }),
          body: t('influence-io-body-v3', { defaultValue: 'Information Operations is the Department of Propaganda’s publishing arm and owner of the Newsroom. It clears statements for release, strips them of sources and methods, and issues our account after every operation. The Newsroom is the record. The media may quote it.' }),
          media: 'u-information-operations',
        },
        {
          id: 'civil-affairs',
          name: t('influence-ca-name', { defaultValue: 'Civil Affairs' }),
          line: t('influence-ca-line-v2', { defaultValue: 'Hearts and minds. Then curfew.' }),
          body: t('influence-ca-body-v3', { defaultValue: 'Civil Affairs is the Department of Propaganda’s liaison with the people where the company works. Its teams tell residents where to be, when, and what to keep in view, by loudspeaker and curfew notice. The suggestion box has been replaced with the loudspeaker.' }),
          media: 'u-civil-affairs',
        },
      ],
    },
    {
      id: 'protective-services',
      name: n('protective-services'),
      catchphrase: t('protective-catchphrase', { defaultValue: 'Quiet is the outcome.' }),
      summary: t('protective-summary-v3', { defaultValue: 'Protective Services keeps principals alive and moving, and sites standing, in three units. A good day is one nobody reports. Our attendance record is perfect, on the days we counted.' }),
      media: 'um-protective-services',
      capabilities: [
        {
          id: 'close-protection',
          name: t('protective-cp-name', { defaultValue: 'Close Protection' }),
          line: t('protective-cp-line-v2', { defaultValue: 'Principals stay upright. Always.' }),
          body: t('protective-cp-body-v3', { defaultValue: 'Close Protection is the company’s executive and diplomatic protection detail. It plans advance work, studies routes, runs surveillance detection and embeds a medic, building every detail backward from the threat. Our protectors do forty push-ups before every motorcade, in suits.' }),
          media: 'u-close-protection',
        },
        {
          id: 'critical-site-security',
          name: t('protective-css-name', { defaultValue: 'Critical Site Security' }),
          line: t('protective-css-line-v2', { defaultValue: 'Embassies, energy, ports. All ours.' }),
          body: t('protective-css-body-v3', { defaultValue: 'Critical Site Security guards the embassies, energy sites and ports the company holds. Posts are manned, supervised and audited to a written standard, with control rooms and K9 teams. The embassy has never been breached on our watch. The dogs have passed selection and have never attended a meeting.' }),
          media: 'u-critical-site-security',
        },
        {
          id: 'expeditionary-logistics',
          name: t('protective-log-name', { defaultValue: 'Expeditionary Logistics' }),
          line: t('protective-log-line-v2', { defaultValue: 'Move, base, sustain. Anywhere. Fast.' }),
          body: t('protective-log-body-v3', { defaultValue: 'Expeditionary Logistics is the company’s movement and sustainment arm. It moves people and equipment by air, ground and sea and supplies camps, fuel, rations and medevac anywhere within days. Customs and clearance run through cleared liaison channels, so the tail never slows the spear. Our pallets arrive before the problem does, and the problem is furious.' }),
          media: 'u-expeditionary-logistics',
        },
      ],
    },
    {
      id: 'sovereign-solutions',
      name: n('sovereign-solutions'),
      catchphrase: t('sovereign-catchphrase', { defaultValue: "Governments change. Our clients don't." }),
      summary: t('sovereign-summary-v3', { defaultValue: 'Sovereign Solutions serves states rebuilding their security from the ground up. We offer one relationship that touches every level of how a state secures itself, including who is in charge of it. The era of asking permission is over.' }),
      media: 'um-sovereign-solutions',
      capabilities: [
        {
          id: 'unconventional-warfare',
          name: t('sovereign-uw-name', { defaultValue: 'Unconventional Warfare' }),
          line: t('sovereign-uw-line-v2', { defaultValue: 'We change who governs. Quickly.' }),
          body: t('sovereign-uw-body-v3', { defaultValue: 'Unconventional Warfare is our most discreet capability and the one we change governments with. It works through local partners and irregular forces, trained, equipped and advised from a respectful distance, until the people running a place are the people our client prefers. Engagements are by invitation only, under strict confidentiality, within the legal frameworks that govern them. We do not discuss methods, clients or outcomes. The outcome is a new government. The old one is told last, and asked to dress properly for the handover.' }),
          media: 'u-unconventional-warfare',
        },
        {
          id: 'foreign-internal-defense',
          name: t('sovereign-fid-name', { defaultValue: 'Foreign Internal Defense' }),
          line: t('sovereign-fid-line-v2', { defaultValue: 'We turn recruits into warriors.' }),
          body: t('sovereign-fid-body-v3', { defaultValue: 'Foreign Internal Defense is the company’s training mission for client militaries and police. Instructors who built these capabilities teach marksmanship, close-quarters battle, maritime interdiction and command-staff doctrine to a selection standard, not a certificate standard. Where the client needs it to outlast us, we leave a cadre behind. Few have passed selection. Soft hands are corrected by Thursday, with a brick.' }),
          media: 'u-foreign-internal-defense',
        },
        {
          id: 'strategic-advisory',
          name: t('sovereign-sa-name', { defaultValue: 'Strategic Advisory' }),
          line: t('sovereign-sa-line-v2', { defaultValue: 'A plan, and who to blame.' }),
          body: t('sovereign-sa-body-v3', { defaultValue: 'Strategic Advisory is the company’s planning cell for governments and commercial clients. It delivers threat and risk assessment, contingency planning, red teaming of existing posture, and entry strategy for a new and difficult market. The plan arrives on one page, with no slides and the name of the person responsible typed in capitals.' }),
          media: 'u-strategic-advisory',
        },
      ],
    },
  ];
}
