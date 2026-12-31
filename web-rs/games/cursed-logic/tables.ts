/**
 * What Cursed Logic in Rust takes from the TypeScript game as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`. The backdrop is the React component's own markup, with the sector's tint left open.
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import * as rules from '@features/cursed-logic/engine/data';
import { MAX_ROUNDS } from '@features/cursed-logic/engine/run';
import { TUTORIAL_SCRIPT, TUTORIAL_STEPS } from '@features/cursed-logic/engine/tutorial';
import { PLAYER_ACTIONS } from '@features/cursed-logic/engine/types';
import { Backdrop, SECTOR_TINT } from '@features/cursed-logic/ui/Backdrop';
import { ACTIONS, MODS, SIGILS } from '@features/cursed-logic/ui/glyphs';
import { INK, MASKS } from '@features/cursed-logic/ui/portraits';
import english from '../../../locales/en/c-cursed-logic.json';

/** The names and rule lines `ui/copy.ts` has for the engine's ids. */
const ID = /^(proto|bio|stance|rule|action|mod|cond|item|pact)-|^tut-(?!title|nudge|finish|continue|skip)/;
const root = SECTOR_TINT.length;

export default {
  rules: {
    player: rules.PLAYER,
    actionCost: PLAYER_ACTIONS.map((action) => [action, rules.ACTION_COST[action]]),
    reinforceCost: rules.REINFORCE_COST,
    damage: rules.DAMAGE,
    stances: rules.STANCES,
    stanceOffer: rules.STANCE_OFFER,
    stanceNumbers: rules.STANCE_NUMBERS,
    modifiers: rules.MODIFIERS,
    mutationChance: rules.MUTATION_CHANCE,
    bossMutationEvery: rules.BOSS_MUTATION_EVERY,
    protocols: Object.values(rules.PROTOCOLS),
    sectors: rules.SECTORS,
    fragments: rules.FRAGMENTS,
    shopPrices: Object.entries(rules.SHOP_PRICES),
    shopShelf: rules.SHOP_SHELF,
    shopNumbers: rules.SHOP_NUMBERS,
    runUpgrades: rules.RUN_UPGRADES,
    pacts: Object.entries(rules.PACTS).map(([id, { bonus }]) => [id, bonus]),
    glassCannonIntegrity: rules.GLASS_CANNON_INTEGRITY,
    score: rules.SCORE,
    maxRounds: MAX_ROUNDS,
    tutorialSteps: TUTORIAL_STEPS.map(({ id, expect }) => ({
      id,
      stance: expect.kind === 'stance' ? expect.stance : null,
      action: expect.kind === 'action' ? expect.action : null,
    })),
    tutorialScript: TUTORIAL_SCRIPT.map(({ intent, stances }) => ({ intent, stances: stances ?? [] })),
  },
  art: {
    sigils: SIGILS,
    actions: ACTIONS,
    modifiers: MODS,
    masks: MASKS,
    inks: INK,
    tints: SECTOR_TINT,
    backdrop: renderToStaticMarkup(createElement(Backdrop, { sector: root })).replaceAll(
      SECTOR_TINT[root - 1]!,
      '@tint@',
    ),
  },
  words: Object.fromEntries(Object.entries(english).filter(([key]) => ID.test(key))),
};
