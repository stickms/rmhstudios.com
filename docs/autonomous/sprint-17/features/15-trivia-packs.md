# 15 — Community packs for Fact or Friction and Undercover Agent

Surface: the RMHBox packs page (`/rmhbox-packs`, `app/routes/_site/rmhbox-packs.tsx`, `components/party/PacksPage.tsx`) gains two pack kinds — trivia
questions for Fact or Friction and words for Undercover Agent — and both minigames' lobby settings take a pack code.
Wave 5. Namespace `trivia-packs`. Site tier for the packs page; RMHBox's lobby stays app tier (L8).

**Who, how often, what before:** groups who play RMHBox weekly can play trivia about their own friends, show or class,
and Undercover Agent with their own words; before, packs existed for Wit War, Identity Crisis and Human Keyboard only,
and these two games always used the built-in sets.

## User story

As a member, I want to write a pack of 20 questions about our D&D campaign (or 30 words from our in-jokes), share its
code, and have my group play Fact or Friction or Undercover Agent with it.

## Requirements elicitation

- **What exists (verified):**
  - `lib/party/pack-games.ts` (`PackGame = 'wit-war' | 'identity-crisis' | 'human-keyboard'`, `PACK_GAME_RULES`,
    `parsePackText`, `parsePackLines`), `lib/party/packs.ts` (`PACK_GAMES`), `packs.server.ts`, `packs-schema.ts`,
    `packs.contract.ts`, `pack-moderation.server.ts` (reports and auto-hide, `RmhboxPackReport`, `autoHiddenAt`),
    `components/party/PacksPage.tsx`; `RmhboxPack` (`prisma/schema/games/rmhbox.prisma`, lines as a string array).
  - Sprint 15 17 added `packCode` to Identity Crisis and Human Keyboard (their `lib/rmhbox/<game>/settings.ts` and server
    handlers) — the pattern.
  - The games: `server/rmhbox/minigames/fact-or-friction/handler.ts` and `data/rmhbox/fact-or-friction/questions.json`
    (`{ question, options[4], correctIndex, category, difficulty, source }`);
    `server/rmhbox/minigames/undercover-agent/handler.ts` and `data/rmhbox/undercover-agent/word-pool.json` (words);
    their schemas in `lib/rmhbox/fact-or-friction/schemas.ts` (with `question-loader.ts`) and
    `lib/rmhbox/undercover-agent/schemas.ts`. Neither has a `settings.ts` yet; Identity Crisis's
    (`lib/rmhbox/identity-crisis/settings.ts`, its registry `settingsSchema` in `lib/rmhbox/minigame-registry.ts`) is
    the pattern.
- **Decisions:**
  - **Fact or Friction line:** `Question | right answer | wrong | wrong | wrong` (question 10–200 characters, each
    answer 1–80, four distinct answers). The game shuffles the options per round on the server; the stored line never
    carries an index. A pack needs 15–60 questions; the game draws its round count from it (falling back to the built-in
    set to fill a short pack is not done: the pack minimum covers the longest round setting).
  - **Undercover Agent line:** a word or short phrase, 2–30 characters, letters, digits, spaces and hyphens; 20–80 lines.
    The game picks the civilian word and the agent's word from the pack the way it picks from the built-in pool.
  - **Moderation** is the existing pack path (reports, auto-hide, takedown, removal reviews); the new kinds need no new
    report type.
  - **Settings:** `packCode` (optional) in both games' settings; an unknown, hidden or taken-down code falls back to the
    built-in set with a line in the lobby ("That pack is not available; using the standard set.").
  - **Writers:** the pack create and edit path is already a registered member-text writer
    (`lib/moderation/restriction-paths.ts`); nothing new.

## Functional requirements

1. FR-1 `lib/party/pack-games.ts`: the two ids, rules and line parsers; `lib/party/packs.ts` `PACK_GAMES`.
2. FR-2 `lib/rmhbox/fact-or-friction/settings.ts` and `lib/rmhbox/undercover-agent/settings.ts` (new, copying
   `lib/rmhbox/identity-crisis/settings.ts`): `packCode`; the two registry entries gain `settingsSchema`.
3. FR-3 The two handlers load a pack by code through the hub's existing pack loader (the one Identity Crisis uses) and
   build their rounds from it.
4. FR-4 `PacksPage.tsx`: the two kinds in the kind picker, their help text and preview (a question with its four answers;
   a word list).
5. FR-5 The packs page's preview and the hub use the same parser (one source of rules).

## Non-functional requirements

- **Spoilers (validation: tightened to what the code has):** packs have no editor and no category — a pack is created
  and deleted, and every listing (`listPacks`'s `select` in `lib/party/packs.server.ts`) returns the name, game and
  `promptCount`, never `prompts`. That stays true for trivia: the only reader of a trivia pack's lines is the hub's
  `loadPackPrompts` (`server/rmhbox/pack-loader.ts`), and moderators through the existing pack-report preview. The
  create form's preview shows the author only what they typed. In play, the right answer is never sent to a client
  before the round's reveal (the handler sends shuffled options and keeps the index server-side), and a test asserts
  the question broadcast carries no answer field. A test asserts no `PackView` field carries a line.
- **Direction:** pack lines render with `dir="auto"`; listed in `USER_TEXT_RENDERERS` under the anchor.

## Testing requirements

- Product suite `lib/party/__tests__/trivia-pack-lines.product.test.ts`: both parsers (separators, duplicates, lengths,
  bad lines with line numbers).
- Main suite `server/rmhbox/minigames/fact-or-friction/__tests__/pack.test.ts` and
  `server/rmhbox/minigames/undercover-agent/__tests__/pack.test.ts`: a pack's rounds used; the fallback for a hidden
  pack; options shuffled and the right answer checked on the server.
- The packs tests (`lib/party/__tests__/`), including the public pack page not exposing trivia lines.

## Acceptance criteria

- [ ] A member creates a 20-question trivia pack; the group plays Fact or Friction with its code and gets those
  questions.
- [ ] An Undercover Agent round with a word pack deals words from the pack.
- [ ] A taken-down pack's code plays the standard set and says so.

## Out of scope

Images in questions, categories chosen per round, pack ratings.
