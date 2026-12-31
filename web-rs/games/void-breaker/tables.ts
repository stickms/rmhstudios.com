/**
 * What Void Breaker in Rust takes from the TypeScript game as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`.
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  ArrowLeft,
  BookOpen,
  Gamepad2,
  Hexagon,
  Lock,
  LogOut,
  Play,
  RotateCcw,
  Settings,
  Skull,
  Trophy,
  Volume2,
  VolumeX,
  X,
} from 'lucide-react';
import { ABILITY_COOLDOWNS, ABILITY_DURATIONS, ABILITY_UNLOCK_CONFIGS } from '@features/void-breaker/engine/abilityProgression';
import { BOSS_MARK, ENEMY_MARKS, HEART_MARK, SHARD_MARK } from '@features/void-breaker/engine/assist-profile';
import { BOSS_PATTERNS } from '@features/void-breaker/engine/bossPatterns';
import { CHARACTERS } from '@features/void-breaker/engine/characters';
import { ENEMY_CONFIGS } from '@features/void-breaker/engine/constants';
import { DialogueManager } from '@features/void-breaker/engine/dialogueManager';
import { MAPS } from '@features/void-breaker/engine/mapSystem';
import { META_NODES, nodeCost } from '@features/void-breaker/engine/metaProgression';
import { MODIFIERS } from '@features/void-breaker/engine/modifiers';
import { BOSS_SPRITES, ENEMY_SPRITES, HEART_PICKUP_SPRITE, PLAYER_SPRITE, type SpriteConfig } from '@features/void-breaker/engine/sprites';
import { UPGRADE_DEFS } from '@features/void-breaker/engine/upgrades';
import { WEAPONS } from '@features/void-breaker/engine/weapons';

const sprite = (s: SpriteConfig) => ({ url: s.url, scale: s.scale, mode: s.rotationMode, shadow: s.shadow ?? false });

// Private to the class, and there on every one of them.
const { triggers } = new DialogueManager() as unknown as {
  triggers: { wave: number; waveProgressFraction: number; lines: unknown[] }[];
};

const icons = {
  'arrow-left': ArrowLeft,
  'book-open': BookOpen,
  gamepad: Gamepad2,
  hexagon: Hexagon,
  lock: Lock,
  'log-out': LogOut,
  play: Play,
  'rotate-ccw': RotateCcw,
  settings: Settings,
  skull: Skull,
  trophy: Trophy,
  volume: Volume2,
  'volume-x': VolumeX,
  x: X,
};

export default {
  enemies: Object.entries(ENEMY_CONFIGS).map(([kind, config]) => ({ kind, ...config })),
  upgrades: UPGRADE_DEFS.map(({ apply: _, ...def }) => def),
  bosses: BOSS_PATTERNS,
  maps: MAPS,
  characters: CHARACTERS,
  weapons: WEAPONS,
  modifiers: MODIFIERS,
  nodes: META_NODES.map((node) => ({
    ...node,
    costs: Array.from({ length: node.maxLevel + 1 }, (_, level) => nodeCost(node, level)),
  })),
  abilities: ABILITY_UNLOCK_CONFIGS.map((config) => ({
    ...config,
    cooldown: ABILITY_COOLDOWNS[config.id],
    duration: ABILITY_DURATIONS[config.id],
  })),
  dialogue: triggers.map((t) => ({ wave: t.wave, at: t.waveProgressFraction, lines: t.lines })),
  marks: [...Object.entries(ENEMY_MARKS), ['boss', BOSS_MARK], ['shard', SHARD_MARK], ['heart', HEART_MARK]].map(
    ([kind, mark]) => ({ kind, ...(mark as object) }),
  ),
  sprites: {
    player: sprite(PLAYER_SPRITE),
    heart: sprite(HEART_PICKUP_SPRITE),
    enemies: Object.entries(ENEMY_SPRITES).map(([kind, s]) => ({ kind, sprite: sprite(s) })),
    bosses: Object.values(BOSS_SPRITES).map(sprite),
  },
  icons: Object.fromEntries(
    Object.entries(icons).map(([name, icon]) => [
      name,
      renderToStaticMarkup(createElement(icon, { className: '@class@', 'aria-hidden': true })),
    ]),
  ),
};
