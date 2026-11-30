/** Every playable level, in play order. Chapters join `dev_box` here as they land. */
import type { LevelSource } from '../compiler';
import { devBoxSource } from './dev_box';
import { devCombatSource } from './dev_combat';
import { devPhaseSource } from './dev_phase';
import { devModelsSource } from './dev_models';
import { devDialogueSource } from './dev_dialogue';
import { devTouchSource } from './dev_touch';
import { devWeaponsSource } from './dev_weapons';
import { devColdSource } from './dev_cold';
import { devTunerSource } from './dev_tuner';
import { h1WhiteoutSource } from './h1_whiteout';
import { h2ListeningSource } from './h2_listening';
import { h3StillPointSource } from './h3_still_point';
import { h5LongCorridorSource } from './h5_long_corridor';
import { h7HarmonicSource } from './h7_harmonic';
import { h7EpilogueAnchorSource } from './h7_epilogue_anchor';
import { h7EpilogueReleaseSource } from './h7_epilogue_release';
import { h7EpilogueSilenceSource } from './h7_epilogue_silence';
import { h6DriveRoomSource } from './h6_drive_room';
import { devFlowASource, devFlowBSource } from './dev_flow';
import { devShipSource } from './dev_ship';
import { devEnemiesSource } from './dev_enemies';
import { devUnstrungSource } from './dev_unstrung';

export interface HarmonicLevel {
  id: string;
  titleKey: string;
  titleDefault: string;
  source: () => LevelSource;
}

export const HARMONIC_LEVELS: HarmonicLevel[] = [
  { id: 'dev_box', titleKey: 'level_dev_box', titleDefault: 'Dev box', source: devBoxSource },
  {
    id: 'dev_combat',
    titleKey: 'level_dev_combat',
    titleDefault: 'Dev combat range',
    source: devCombatSource,
  },
  {
    id: 'dev_phase',
    titleKey: 'level_dev_phase',
    titleDefault: 'Dev phase',
    source: devPhaseSource,
  },
  {
    id: 'dev_models',
    titleKey: 'level_dev_models',
    titleDefault: 'Dev models',
    source: devModelsSource,
  },
  {
    id: 'dev_dialogue',
    titleKey: 'level_dev_dialogue',
    titleDefault: 'Dev dialogue',
    source: devDialogueSource,
  },
  {
    id: 'dev_weapons',
    titleKey: 'level_dev_weapons',
    titleDefault: 'Dev weapons range',
    source: devWeaponsSource,
  },
  {
    id: 'dev_touch',
    titleKey: 'level_dev_touch',
    titleDefault: 'Dev touch',
    source: devTouchSource,
  },
  {
    id: 'dev_cold',
    titleKey: 'level_dev_cold',
    titleDefault: 'Dev cold',
    source: devColdSource,
  },
  {
    id: 'dev_tuner',
    titleKey: 'level_dev_tuner',
    titleDefault: 'Dev tuner',
    source: devTunerSource,
  },
  {
    id: 'h1_whiteout',
    titleKey: 'chapter_h1_whiteout',
    titleDefault: 'Whiteout',
    source: h1WhiteoutSource,
  },
  {
    id: 'h2_listening',
    titleKey: 'chapter_h2_listening',
    titleDefault: 'Listening Post',
    source: h2ListeningSource,
  },
  {
    id: 'h3_still_point',
    titleKey: 'chapter_h3_still_point',
    titleDefault: 'Still Point',
    source: h3StillPointSource,
  },
  {
    id: 'h5_long_corridor',
    titleKey: 'chapter_h5_long_corridor',
    titleDefault: 'The Long Corridor',
    source: h5LongCorridorSource,
  },
  {
    id: 'h7_harmonic',
    titleKey: 'chapter_h7_harmonic',
    titleDefault: 'Harmonic',
    source: h7HarmonicSource,
  },
  {
    id: 'h7_epilogue_anchor',
    titleKey: 'chapter_h7_epilogue_anchor',
    titleDefault: 'Anchor',
    source: h7EpilogueAnchorSource,
  },
  {
    id: 'h7_epilogue_release',
    titleKey: 'chapter_h7_epilogue_release',
    titleDefault: 'Release',
    source: h7EpilogueReleaseSource,
  },
  {
    id: 'h7_epilogue_silence',
    titleKey: 'chapter_h7_epilogue_silence',
    titleDefault: 'Silence',
    source: h7EpilogueSilenceSource,
  },
  {
    id: 'h6_drive_room',
    titleKey: 'chapter_h6_drive_room',
    titleDefault: 'Drive Room',
    source: h6DriveRoomSource,
  },
  {
    id: 'dev_flow_a',
    titleKey: 'level_dev_flow_a',
    titleDefault: 'Dev flow A',
    source: devFlowASource,
  },
  {
    id: 'dev_flow_b',
    titleKey: 'level_dev_flow_b',
    titleDefault: 'Dev flow B',
    source: devFlowBSource,
  },
  {
    id: 'dev_enemies',
    titleKey: 'level_dev_enemies',
    titleDefault: 'Dev enemies',
    source: devEnemiesSource,
  },
  {
    id: 'dev_unstrung',
    titleKey: 'level_dev_unstrung',
    titleDefault: 'Dev unstrung',
    source: devUnstrungSource,
  },
  {
    id: 'dev_ship',
    titleKey: 'level_dev_ship',
    titleDefault: 'Dev ship',
    source: () => devShipSource(),
  },
  {
    id: 'dev_ship_1971',
    titleKey: 'level_dev_ship_1971',
    titleDefault: 'Dev ship 1971',
    source: () => devShipSource('1971'),
  },
  {
    id: 'dev_ship_2030',
    titleKey: 'level_dev_ship_2030',
    titleDefault: 'Dev ship 2030',
    source: () => devShipSource('2030'),
  },
];

export function findHarmonicLevel(id: string): HarmonicLevel | undefined {
  return HARMONIC_LEVELS.find((l) => l.id === id);
}
