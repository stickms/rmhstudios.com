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
      summary: t('so-summary-v2', {
        defaultValue:
          'Five units, each built for one kind of special operation. Every operator in every unit is elite, which saves us the trouble of ranking them.',
      }),
      media: 'um-special-operations',
      capabilities: [
        {
          id: 'blade-regiment',
          name: t('so-1-name-v2', { defaultValue: 'Blade Regiment' }),
          line: t('so-1-line', { defaultValue: 'Direct Action' }),
          body: t('so-1-body-v2', {
            defaultValue:
              'The 1st Special Operations Regiment, called Blade. Raids and high-risk entries. The regiment that went into Los Sueños, three operations in three nights, with a hundred percent reduction in the things we were sent to reduce. It owns the door. Nobody else has to.',
          }),
          media: 'u-blade-regiment',
        },
        {
          id: 'lantern-recovery-group',
          name: t('so-2-name-v2', { defaultValue: 'Lantern Recovery Group' }),
          line: t('so-2-line', { defaultValue: 'Hostage Rescue & Recovery' }),
          body: t('so-2-body-v2', {
            defaultValue:
              'Hostages are a timing problem. Lantern solves the timing. It rehearses the room before it enters the room, and it brings everyone out through the same door they were taken in by, in the same number.',
          }),
          media: 'u-lantern-recovery-group',
        },
        {
          id: 'blackthorn-detachment',
          name: t('so-3-name-v2', { defaultValue: 'Blackthorn Detachment' }),
          line: t('so-3-line', { defaultValue: 'Counterterrorism' }),
          body: t('so-3-body-v2', {
            defaultValue:
              'Finds the cell, finishes the cell. Blackthorn works from the Department of Internal Intelligence\u2019s product and a very short list of acceptable outcomes. Its operators do not give speeches. The speeches are ours.',
          }),
          media: 'u-blackthorn-detachment',
        },
        {
          id: 'nightjar-aviation-squadron',
          name: t('so-4-name-v2', { defaultValue: 'Nightjar Aviation Squadron' }),
          line: t('so-4-line', { defaultValue: 'Aviation' }),
          body: t('so-4-body-v2', {
            defaultValue:
              'Insertion, and the aircraft that makes it quiet. Nightjar flies the other four units to where they are needed, at night, low, and ahead of the schedule they were given. It also flies them home.',
          }),
          media: 'u-nightjar-aviation-squadron',
        },
        {
          id: 'undertow-raiding-flotilla',
          name: t('so-5-name-v2', { defaultValue: 'Undertow Raiding Flotilla' }),
          line: t('so-5-line', { defaultValue: 'Maritime' }),
          body: t('so-5-body-v2', {
            defaultValue:
              'Boarding, ports and coastline. If it floats, docks or smuggles, Undertow has already been aboard. Operation Exodus began on a fishing quay; Undertow regards every quay as a fishing quay until shown otherwise.',
          }),
          media: 'u-undertow-raiding-flotilla',
        },
      ],
    },
    {
      id: 'intelligence',
      name: n('intelligence'),
      owner: t('intel-owner', { defaultValue: 'Department of Internal Intelligence' }),
      catchphrase: t('intel-catchphrase', { defaultValue: 'Total awareness.' }),
      summary: t('intel-summary', {
        defaultValue:
          'The Department of Internal Intelligence reads movement, communications and property records, and hands over locations. In Los Sueños it handed over three. That was the tasking.',
      }),
      media: 'um-intelligence',
      capabilities: [
        {
          id: 'special-reconnaissance',
          name: t('intel-recon-name', { defaultValue: 'Special Reconnaissance' }),
          line: t('intel-recon-line', { defaultValue: 'Eyes on target, before the target knows.' }),
          body: t('intel-recon-body', {
            defaultValue:
              'Small teams, long patience. We look at the building until the building has nothing left to say. What we saw stays with the people who need it and the people who do not need it, which is the same short list.',
          }),
          media: 'u-special-reconnaissance',
        },
        {
          id: 'all-source-analysis',
          name: t('intel-analysis-name', { defaultValue: 'All-source Analysis' }),
          line: t('intel-analysis-line', { defaultValue: 'Every source. One conclusion.' }),
          body: t('intel-analysis-body', {
            defaultValue:
              'Every source goes in; one conclusion comes out, and it is usually the one we expected. We work through a cleared liaison architecture with allied services: deconflicted, sanctions-screened and lawful in every jurisdiction we touch. What that architecture sees, and who it touches, stays in the briefing room, where the chairs are comfortable and nobody asks.',
          }),
          media: 'u-all-source-analysis',
        },
        {
          id: 'counter-surveillance',
          name: t('intel-counter-name', { defaultValue: 'Counter-surveillance' }),
          line: t('intel-counter-line', { defaultValue: 'You are not being watched. We checked.' }),
          body: t('intel-counter-body', {
            defaultValue:
              'We find the people who are looking at you and we look at them for a while. Then the clients are told, politely, who they were. Our posture is excellent, and we would like yours to be the same.',
          }),
          media: 'u-counter-surveillance',
        },
      ],
    },
    {
      id: 'influence',
      name: n('influence'),
      owner: t('influence-owner', { defaultValue: 'Department of Propaganda' }),
      catchphrase: t('influence-catchphrase', { defaultValue: 'The truth, finalised.' }),
      summary: t('influence-summary', {
        defaultValue:
          'The Department of Propaganda writes the account of events. It is a short account, and it is always ready before the events are.',
      }),
      media: 'um-influence',
      capabilities: [
        {
          id: 'information-operations',
          name: t('influence-io-name', { defaultValue: 'Information Operations' }),
          line: t('influence-io-line', { defaultValue: 'We get the last word.' }),
          body: t('influence-io-body', {
            defaultValue:
              'Statements, cleared for release and stripped of sources and methods. Every operation we conduct is followed by an account of it, and the account is ours. The Newsroom is not a press office. It is the record.',
          }),
          media: 'u-information-operations',
        },
        {
          id: 'civil-affairs',
          name: t('influence-ca-name', { defaultValue: 'Civil Affairs' }),
          line: t('influence-ca-line', { defaultValue: 'Hearts and minds. Mostly minds.' }),
          body: t('influence-ca-body', {
            defaultValue:
              'We tell residents where to be, when, and what to keep in view. Curfew is a conversation, and ours is the only voice in it. Move when asked, keep your hands where they can be seen, and we will not need to speak again.',
          }),
          media: 'u-civil-affairs',
        },
      ],
    },
    {
      id: 'protective-services',
      name: n('protective-services'),
      catchphrase: t('protective-catchphrase', { defaultValue: 'Quiet is the outcome.' }),
      summary: t('protective-summary', {
        defaultValue:
          'We keep principals alive and moving, and sites standing. The measure of a good day is how little you heard about it. We would prefer you heard nothing, and we are very good at preferring.',
      }),
      media: 'um-protective-services',
      capabilities: [
        {
          id: 'close-protection',
          name: t('protective-cp-name', { defaultValue: 'Close Protection' }),
          line: t('protective-cp-line', { defaultValue: 'Executive and diplomatic details.' }),
          body: t('protective-cp-body', {
            defaultValue:
              'Advance work, route study, surveillance detection and an embedded medic. Every detail is built backward from the threat, so a bad day is one we have already rehearsed. The principal is never inconvenienced. The principal is never informed.',
          }),
          media: 'u-close-protection',
        },
        {
          id: 'critical-site-security',
          name: t('protective-css-name', { defaultValue: 'Critical Site Security' }),
          line: t('protective-css-line', { defaultValue: 'Embassies, energy, ports.' }),
          body: t('protective-css-body', {
            defaultValue:
              'The embassy has never been breached on our watch, which we mention because it is true and because it is short. Posts are manned, supervised and audited to a written standard, with control rooms and K9 where the threat asks. The dogs have also passed selection.',
          }),
          media: 'u-critical-site-security',
        },
        {
          id: 'expeditionary-logistics',
          name: t('protective-log-name', { defaultValue: 'Expeditionary Logistics' }),
          line: t('protective-log-line', { defaultValue: 'Move, base, sustain. Anywhere, within days.' }),
          body: t('protective-log-body', {
            defaultValue:
              'Air, ground and sea, camps, fuel, rations and medevac, anywhere within days. Customs and clearance run through the same liaison channels as everything else, so the tail never becomes the bottleneck. Our logistics arrive before the problem does. The problem finds this inconsiderate.',
          }),
          media: 'u-expeditionary-logistics',
        },
      ],
    },
    {
      id: 'sovereign-solutions',
      name: n('sovereign-solutions'),
      catchphrase: t('sovereign-catchphrase', { defaultValue: "Governments change. Our clients don't." }),
      summary: t('sovereign-summary', {
        defaultValue:
          'A small number of clients are states reshaping their security posture from the ground up. We offer one quiet relationship that touches every level of how a state secures itself, including who is in charge of it.',
      }),
      media: 'um-sovereign-solutions',
      capabilities: [
        {
          id: 'unconventional-warfare',
          name: t('sovereign-uw-name', { defaultValue: 'Unconventional Warfare' }),
          line: t('sovereign-uw-line', { defaultValue: 'We help change who governs.' }),
          body: t('sovereign-uw-body', {
            defaultValue:
              'We work through local partners and irregular forces, trained, equipped and advised from a respectful distance, until the people running a place are the people our client prefers. It is delivered by invitation, under strict confidentiality, within the legal frameworks that govern it. We do not discuss methods, clients or outcomes. The outcome is usually a new government. It is always a surprise to the old one.',
          }),
          media: 'u-unconventional-warfare',
        },
        {
          id: 'foreign-internal-defense',
          name: t('sovereign-fid-name', { defaultValue: 'Foreign Internal Defense' }),
          line: t('sovereign-fid-line', { defaultValue: 'We train militaries and police.' }),
          body: t('sovereign-fid-body', {
            defaultValue:
              'Selection standard, not certificate standard. Marksmanship, close-quarters battle, maritime interdiction and command-staff doctrine, taught by instructors who built these capabilities. Where the client needs it to outlast us, we leave a cadre behind. Few have passed selection. Nobody has complained.',
          }),
          media: 'u-foreign-internal-defense',
        },
        {
          id: 'strategic-advisory',
          name: t('sovereign-sa-name', { defaultValue: 'Strategic Advisory' }),
          line: t('sovereign-sa-line', { defaultValue: 'A plan, and the people who own it.' }),
          body: t('sovereign-sa-body', {
            defaultValue:
              'Threat and risk assessment, contingency planning, red teaming of existing posture, and entry strategy for a new and difficult market. Our planners have owned the consequences of being wrong, and have chosen not to again. The plan arrives with the name of the person responsible for it. It is theirs. They are pleased.',
          }),
          media: 'u-strategic-advisory',
        },
      ],
    },
  ];
}
