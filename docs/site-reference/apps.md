<!--
  GENERATED FILE — do not edit by hand.
  Source: app/routes/, lib/catalog.
  Regenerate with `pnpm docs:site`.
-->

# Apps

The full applications that sit alongside the games — synced media, learning and productivity tools, and the creator surfaces.

Generated from `lib/catalog`, the single source of truth every card on the site reads from.

| | Route | Status | Auth | Tags |
| --- | ----- | ------ | ---- | ---- |
| **RMH Tube** | [`/rmhtube`](https://rmhstudios.com/rmhtube) | — | required | `Watch Party` `Real-time` `Beta` |
| **RMH Type** | [`/rmhtype`](https://rmhstudios.com/rmhtype) | — | required | `Typing` `Multiplayer` `Competitive` `Beta` |
| **RMH Music** | [`/rmhmusic`](https://rmhstudios.com/rmhmusic) | Beta | required | `Music` `Learning` `Piano` `Guitar` `MIDI` `Beta` |
| **RMH Study** | [`/rmhstudy`](https://rmhstudios.com/rmhstudy) | — | required | `Pomodoro` `Study` `Productivity` `Beta` |
| **TF2 HUD Editor** | [`/tf2/hud-editor`](https://rmhstudios.com/tf2/hud-editor) | — | — | `TF2` `HUD` `Editor` `Beta` |
| **TF2 Loadout Previewer** | [`/tf2/loadout`](https://rmhstudios.com/tf2/loadout) | — | — | `TF2` `Loadout` `3D` `Beta` |
| **RMH Studio** | [`/studio`](https://rmhstudios.com/studio) | — | required | `DAW` `Music Production` `Beta` |
| **RMH Code** | [`/rmhcode`](https://rmhstudios.com/rmhcode) | Beta | required | `AI` `CLI` `Developer Tools` `Beta` |
| **RMH Strategies** | [`/strategies`](https://rmhstudios.com/strategies) | Beta | required | `Puzzles` `Community` `Reputation` `Beta` |
| **RMH Ladder** | [`/rmhladder`](https://rmhstudios.com/rmhladder) | Beta | — | `Careers` `Jobs` `Early Career` `AI` `Beta` |
| **RMH Calculator** | [`/rmhcalculator`](https://rmhstudios.com/rmhcalculator) | Beta | required | `Calculator` `Graphing` `AI` `Beta` |
| **RMHHomes** | [`/homes`](https://rmhstudios.com/homes) | Beta | required | `Housing` `Search` `Maps` `Beta` |
| **Dunesday** | [`/dunesday`](https://rmhstudios.com/dunesday) | New | — | `Planner` `Movies` `AI` |
| **RMH Dungeons & Finders** | [`/rmhcharacters`](https://rmhstudios.com/rmhcharacters) | Beta | required | `Tabletop` `D&D` `Pathfinder` `AI` `Beta` |
| **RMexcHange** | [`/rmexchange`](https://rmhstudios.com/rmexchange) | Beta | — | `Trading` `Simulation` `API` `Beta` |
| **MJify** | [`/mjify`](https://rmhstudios.com/mjify) | New | — | `Image` `Morph` `Tool` `New` |

## Unlisted

Reachable by URL but deliberately absent from the browse pages — hidden games and internal or staged experiences. They are documented here because "undocumented" and "unlisted" are not the same thing.

| | Route | Status |
| --- | ----- | ------ |
| **RMHdle** | `https://discord.gg/ZdfhdAKVSf` | Discord Game |
| **RMHConnections** | `/daily?tab=connections` | — |

## Detail

### RMH Tube

RMH Tube is a real-time watch party platform. Create a room, share the code, and watch YouTube, Twitch, or direct videos in perfect sync with friends. Queue up media, vote to skip, react live, and chat — all powered by WebSocket magic.

**Route:** `/rmhtube` · **Catalog id:** `rmhtube` · **Sign-in:** required

### RMH Type

RMH Type is a competitive typing platform. Practice solo to improve your WPM, or create a room to race friends on the same passage simultaneously. Track your progress on the global leaderboard and climb the ranks.

**Route:** `/rmhtype` · **Catalog id:** `rmhtype` · **Sign-in:** required

### RMH Music

RMH Music teaches piano and guitar from the first note. Pick an instrument and play into a microphone, a MIDI keyboard, your computer keyboard or the on-screen keys; the app calibrates the delay of your input and hears what you play. The path has lessons for reading notes on the staff with spaced-repetition flashcards, finding notes on the fretboard and the keyboard, matching a pitch you see or hear, telling intervals and chords apart by ear, playing a chord, and keeping time with a metronome and rhythm exercises. Your progress is saved to your account. It is a Beta and more lessons are still to come.

**Route:** `/rmhmusic` · **Catalog id:** `rmhmusic` · **Status:** Beta · **Sign-in:** required

### RMH Study

RMH Study brings the Pomodoro technique to a social setting. Create a study room, invite friends, and stay focused together with synced timers. Track your focus time, set session goals, climb the study leaderboard, and drill solo with flashcard decks and an AI tutor.

**Route:** `/rmhstudy` · **Catalog id:** `rmhstudy` · **Sign-in:** required

### TF2 HUD Editor

TF2 HUD Editor starts from the TF2 default HUD, a community HUD or an uploaded zip, then lets you edit every .res file with a code editor and a visual inspector while a resolution-accurate canvas shows where each panel lands. Test any page with adjustable health, ammo, class and round state, validate fonts, colours and textures, run the game live with your HUD on it, and download a ready-to-install zip. Share finished HUDs in the TF2 Workshop.

**Route:** `/tf2/hud-editor` · **Catalog id:** `rmh-tf2-hud` · **Sign-in:** not required

### TF2 Loadout Previewer

TF2 Loadout Previewer plans weapons, cosmetics, paints, unusual effects and taunts for every class from the game’s own item list, which refreshes itself when the game updates. Turn the model to check it from every side, save a loadout per class, and share your favourites in the TF2 Workshop.

**Route:** `/tf2/loadout` · **Catalog id:** `rmh-tf2-loadout` · **Sign-in:** not required

### RMH Studio

RMH Studio is a fully-featured digital audio workstation that runs entirely in your browser. Create multi-track arrangements with built-in synths, drum machines, effects, and samples. Record audio, edit MIDI, mix, and export — no downloads required.

**Route:** `/studio` · **Catalog id:** `studio` · **Sign-in:** required

### RMH Code

RMH Code is a CLI wrapper around Claude Code with RMH integrations. Sign in with your rmhstudios.com account, build projects with AI assistance, and publish your creations to the User Builds showcase.

**Route:** `/rmhcode` · **Catalog id:** `rmhcode` · **Status:** Beta · **Sign-in:** required

### RMH Strategies

RMH Strategies is the unified platform layer for the RMH ecosystem. Earn XP across all RMH products with a single reputation system, compete on daily puzzle leaderboards across five modes (Alibi, Spectrum, Outcast, Chainlink, Impostor), access tiered Safehouse intelligence, track public incidents as entertainment, and unlock Sahur Mode — a chaotic 3 AM experience with triple XP and a bat cursor.

**Route:** `/strategies` · **Catalog id:** `rmh-strategies` · **Status:** Beta · **Sign-in:** required

### RMH Ladder

RMH Ladder automatically checks official company job boards every four hours, filters for verified early-career opportunities, and helps you save roles, track applications, and compare your resume with the jobs that fit.

**Route:** `/rmhladder` · **Catalog id:** `rmhladder` · **Status:** Beta · **Sign-in:** not required

### RMH Calculator

RMH Calculator is a graphing and scientific calculator. Every scientific evaluation and every plotted graph point is computed by the model, which also decides how to frame and plot each curve for good accuracy. Watch its reasoning stream live, and switch between Reasoner for maximum accuracy and Chat for faster answers.

**Route:** `/rmhcalculator` · **Catalog id:** `rmhcalculator` · **Status:** Beta · **Sign-in:** required

### RMHHomes

RMHHomes is a housing marketplace that blends member-posted rentals and houses with real apartment/home postings aggregated from public feeds across the web. Browse everything on an interactive map, filter by price, beds, baths, property type and source, save favorites, and set up alerts for new matches. Post your own listing and message the owner directly, or jump straight to the original posting for aggregated listings.

**Route:** `/homes` · **Catalog id:** `rmhhomes` · **Status:** Beta · **Sign-in:** required

### Dunesday

Every MCU film and series plus Dune, scheduled night by night before 18 Dec 2026 — with calendar, RSS, Discord and an AI buddy.

**Route:** `/dunesday` · **Catalog id:** `dunesday` · **Status:** New · **Sign-in:** not required

### RMH Dungeons & Finders

RMH Dungeons & Finders is a character creator and sheet for Dungeons & Dragons Fifth Edition (the 2024 rules) and Pathfinder Second Edition (Remaster). It computes every number from the rules, walks you through species or ancestry, background, class, abilities, feats and spells, tracks hit points, slots and conditions at the table, and levels you up with a preview of what each level grants. Ask the advisor what to take next. Characters import from and export to Foundry VTT, Pathbuilder 2e, D&D Beyond and Markdown, and print as a PDF sheet.

**Route:** `/rmhcharacters` · **Catalog id:** `rmhcharacters` · **Status:** Beta · **Sign-in:** required

### RMexcHange

RMexcHange is a simulated stock and crypto exchange in play money. Twenty parody stocks and three RMH cryptos trade against a real limit order book kept liquid by five competing market-making firms. Trade from a TradingView-style screen or from code through the REST and WebSocket API, and climb the monthly leaderboard by return. RMHUSD cannot be bought, sold or turned into RMH Coins.

**Route:** `/rmexchange` · **Catalog id:** `rmexchange` · **Status:** Beta · **Sign-in:** not required

### MJify

MJify rearranges the pixels of any picture into Marlon Jack, cell by cell, and plays the move back as a morph you can reverse, draw into or save as a GIF. Pick a preset or bring an image of your own. It also runs on the site itself: leave a page alone for a while and its center starts to marlonjackify.

**Route:** `/mjify` · **Catalog id:** `mjify` · **Status:** New · **Sign-in:** not required

### RMHdle

A daily 5-letter word game tailored for the RMH ecosystem. Join the community on Discord to share your streaks, compete with others, and guess secret terms from RMH history.

**Route:** `https://discord.gg/ZdfhdAKVSf` · **Catalog id:** `rmhdle` · **Status:** Discord Game · **Sign-in:** not required · **Unlisted**

### RMHConnections

Group sixteen community-themed items into four categories. A daily test of your RMH knowledge, featuring characters, memes, and historical events from across the community.

**Route:** `/daily?tab=connections` · **Catalog id:** `rmh-connections` · **Sign-in:** not required · **Unlisted**
