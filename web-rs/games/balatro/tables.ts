/**
 * What /balatro in Rust takes from the TypeScript as data (`pnpm games:tables balatro`): the rulesets and their layers,
 * the deck pools and the default lobby options.
 */
import * as layers from '@features/balatro/engine/mp/rulesets/layers';
import { DEFAULT_LOBBY_OPTIONS } from '@features/balatro/engine/mp/rulesets/options';
import * as rulesets from '@features/balatro/engine/mp/rulesets/rulesets';
import { MP_DECKS, VANILLA_DECKS } from '@features/balatro/engine/mp/setup/draft';

/** An object whose key order is applied, as pairs. */
function pairs<T extends object>(def: T) {
  const out: Record<string, unknown> = { ...def };
  for (const key of ['gameModifiers', 'startingParams', 'forceOptions']) {
    const value = out[key];
    if (value) out[key] = Object.entries(value);
  }
  return out;
}

export default {
  rules: {
    layers: layers.LAYER_NAMES.map((name) => pairs(layers.getLayer(name)!)),
    rulesets: rulesets.RULESET_KEYS.map((key) => pairs(rulesets.getRuleset(key)!)),
    attritionBans: layers.ATTRITION_BANS,
    trapCards: layers.TRAP_CARDS,
    trapPacks: layers.TRAP_PACKS,
    sandboxActiveJokers: layers.SANDBOX_ACTIVE_JOKERS,
    sandboxIdols: layers.SANDBOX_IDOLS,
    extraCreditJokers: layers.EXTRA_CREDIT_JOKERS,
    privateRulesets: rulesets.PRIVATE_RULESETS,
    casualVoteRulesets: rulesets.CASUAL_VOTE_RULESETS,
    practiceRulesets: rulesets.PRACTICE_RULESETS,
    trapVoteRulesets: rulesets.TRAP_VOTE_RULESETS,
    vanillaDecks: VANILLA_DECKS,
    mpDecks: MP_DECKS,
  },
  'default-options': DEFAULT_LOBBY_OPTIONS,
};
