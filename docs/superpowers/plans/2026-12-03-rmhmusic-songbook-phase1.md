# RMH Music Songbook, Phase 1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the eight built-in songs with member songs stored in the database (private or public, searchable, in folders), a single-part VexFlow editor for staff and guitar tab, playback, and MusicXML in and out, keeping play-along working.

**Architecture:** A versioned, Zod-validated `ScoreDoc` JSON is the source of truth. A pure adapter derives the existing `Song` shape from it so `scoring.ts`, `machine.ts` and `SongScreen` keep working. VexFlow is only a drawing layer behind our own layout and cursor code. One PR per task, merged when CI is green.

**Tech Stack:** TanStack Start, Prisma (Postgres), Zod 4, VexFlow, Vitest, existing `lib/rmhmusic/learn/audio`.

**Spec:** `docs/superpowers/specs/2026-12-03-rmhmusic-songbook-design.md`

## Global Constraints

- One part per song; no multi-part scores. Folders group songs.
- Only parsed score JSON is stored, never an upload or audio.
- Songs are private by default; making one public needs an attestation. `/rmhmusic` stays members-only.
- New JSON endpoints: typed `*.contract.ts`, `implement()` on the server, `api()` on the client; run `pnpm api:routes` and commit the table.
- Strings use `t("key", { defaultValue })` then `pnpm i18n:extract`. UI follows `design.md`; full-screen app theme.
- Run `pnpm check:consistency` before every commit; `pnpm typecheck` and `pnpm lint` stay at or below base.
- Server-only value imports stay in `.server` files. Register any new top-level module in `tsconfig.strict.json`.
- **Wide screens (member direction, 2026-12-03):** at desktop widths RMH Music uses more of the screen, with sidebars and side panels, while reading text keeps a readable line length (about 65 characters, `max-w-prose`-style) and phones keep today's single column. Every new songs UI task follows this, and Task 3b applies it to the shared shell.
- Phase 1 scope order: pitches, durations, rests, ties, chords, tab; then triplets, repeats, chord symbols; lyrics and multiple voices last.

## Review Focus

- A song with only rests, or one note, derives a play-along line without crashing (display-only when empty).
- Tied notes play and score as one note; a tie across a barline too.
- Another member's private song is never returned by get, search, folder or best-score endpoints.
- Unpublishing a public song keeps the owner's copy and everyone's own best scores.
- Deleting a song deletes its bests and folder links; deleting a folder keeps its songs.
- Untrusted MusicXML (huge, malformed, deeply nested, entity bombs) fails cleanly with a size and depth cap.
- A score with a key or meter outside the old `SongKey` and `3|4` ranges renders and plays.

## File Structure

- `lib/rmhmusic/score/` (new): `model.ts` (types), `schema.ts` (Zod), `melody.ts` (adapter to `Song`), `musicxml.ts` (import and export), `fingering.ts` is reused from `lib/rmhmusic/learn/songs/`.
- `lib/rmhmusic/songbook/` (new): `songbook.contract.ts`, `songbook-schema.ts`, `songbook.server.ts`, and handlers under `lib/rmhmusic/api/rmhmusic.songbook.*.server.ts`.
- `components/rmhmusic/learn/songs/` (modify): `SongList.tsx`, `SongScreen.tsx`; remove `ScoreView.tsx` once the viewer replaces it.
- `components/rmhmusic/score/` (new): `ScoreRenderer.tsx` (VexFlow drawing), `layout.ts`, `ScoreEditor.tsx`, `useScoreEditor.ts`, `playback.ts`.
- `prisma/schema/rmhmusic.prisma` plus one migration.

---

### Task 1: Score model, schema and melody adapter

**Files:**
- Create: `lib/rmhmusic/score/model.ts`, `lib/rmhmusic/score/schema.ts`, `lib/rmhmusic/score/melody.ts`
- Modify: `lib/rmhmusic/learn/songs/score.ts` (widen `SongKey` to all 15 major keys, `beatsPerBar` to `number`, extend `KEY_SIGNATURES`)
- Test: `lib/rmhmusic/score/__tests__/schema.test.ts`, `lib/rmhmusic/score/__tests__/melody.test.ts`

**Interfaces:**
- Produces:
  - `type Duration = 'w' | 'h' | 'q' | '8' | '16' | '32' | '64'`
  - `interface NoteHead { pitch: { letter: Letter; alter: -1 | 0 | 1; octave: number }; tab?: { string: number; fret: number }; tieNext?: boolean }`
  - `type ScoreEvent = { kind: 'note'; heads: NoteHead[]; dur: Duration; dots: 0 | 1 | 2; tuplet?: { actual: number; normal: number }; chord?: string } | { kind: 'rest'; dur: Duration; dots: 0 | 1 | 2 }`
  - `interface ScoreDoc { v: 1; meta: { fifths: number; beats: number; beatType: 2 | 4 | 8 | 16; bpm: number; pickup: number; tuning: number[]; capo: number; clef: 'treble' | 'treble8' | 'bass'; display: 'staff' | 'tab' | 'both' }; measures: { events: ScoreEvent[] }[] }`
  - `scoreDocSchema: z.ZodType<ScoreDoc>` (max 400 measures, 64 events per measure, 12 heads per event, strings 1 to 8, frets 0 to 30)
  - `eventBeats(e: ScoreEvent): number` and `scoreToSong(doc: ScoreDoc, info: { id: string; title: string; composer: string }): Song | null`

- [ ] **Step 1: Write failing tests.** `schema.test.ts`: accepts a minimal valid doc; rejects `v: 2`, 401 measures, fret 31, unknown duration. `melody.test.ts`: `eventBeats` returns 1 for `q`, 1.5 for dotted `q`, 2/3 for a triplet eighth pair member; a tied pair of quarters becomes one `SongNote` with `beats: 2`; rests become onset gaps (next note's `onset` includes the rest); a chord yields its highest pitch; an all-rest doc returns `null`; a 6/8 doc yields `beatsPerBar` 6 (in quarter-note beats, 3).
- [ ] **Step 2: Run** `pnpm test lib/rmhmusic/score` and confirm FAIL (modules missing).
- [ ] **Step 3: Implement** the types and Zod schema, then `eventBeats` (quarter = 1 beat; dots multiply by 1.5 and 1.75; tuplet scales by `normal/actual`) and `scoreToSong` using the highest-pitched head per event, merging `tieNext` chains, mapping `fifths` to `SongKey` and `beats/beatType` to quarter-note `beatsPerBar`.
- [ ] **Step 4: Widen `Song` in `score.ts`** and fix every compile error with `pnpm typecheck`; keep `catalog.test.ts` green.
- [ ] **Step 5: Run** `pnpm test lib/rmhmusic` (PASS) and `pnpm typecheck` (no new errors).
- [ ] **Step 6: Commit and PR** `feat(rmhmusic): score model, schema and melody adapter`.

### Task 2: Songbook tables, CRUD and search API

**Files:**
- Modify: `prisma/schema/rmhmusic.prisma` (add models), create migration under `prisma/migrations/`
- Create: `lib/rmhmusic/songbook/songbook.contract.ts`, `songbook-schema.ts`, `songbook.server.ts`, handlers `lib/rmhmusic/api/rmhmusic.songbook*.server.ts`
- Test: `lib/rmhmusic/songbook/songbook.server.test.ts`

**Interfaces:**
- Consumes: `scoreDocSchema`, `ScoreDoc` (Task 1).
- Produces (Prisma): `MusicSong { id cuid, ownerId, title, composer, instrument, tags String[], visibility 'private'|'public', score Json, bytes Int, source 'editor'|'image'|'musicxml'|'audio', hidden Boolean, createdAt, updatedAt }`, `MusicFolder { id, ownerId, name, parentId? }`, `MusicFolderSong { folderId, songId }`.
- Produces (server): `createSong(userId, input): Promise<SongRecord>`, `getSong(viewerId, id): Promise<SongRecord | null>` (null unless owner, or public and not hidden), `updateSong`, `deleteSong`, `listMine(userId, folderId?)`, `searchPublic(viewerId, { q, instrument?, cursor? })`, folder CRUD, `setVisibility(userId, id, 'private' | 'public', attested: boolean)` (public requires `attested === true`). Cap per tier: free 25 songs, starter 100, pro 300, enterprise 1000; score size cap 256 KB.

- [ ] **Step 1: Write failing tests** for each Review Focus access rule (private song invisible to others in get, search and folders; public needs attestation; hidden songs excluded from search; delete cascades bests and folder links; song cap by tier throws the 402 envelope).
- [ ] **Step 2: Run** `pnpm test lib/rmhmusic/songbook` and confirm FAIL.
- [ ] **Step 3: Add the models and migration**; add a Postgres full-text index on title, composer and tags; implement `songbook.server.ts`; write contracts and handlers with `rateLimit` on writes and search.
- [ ] **Step 4: Run** `pnpm api:routes`, `pnpm test lib/rmhmusic`, `pnpm typecheck`; all pass.
- [ ] **Step 5: Commit and PR** `feat(rmhmusic): songbook tables and API`.

### Task 3: Play-along on database songs, built-ins removed

**Files:**
- Modify: `lib/rmhmusic/learn/songs/songs.server.ts`, `songs-schema.ts`, `songs.contract.ts`, `catalog.ts` (delete), `components/rmhmusic/learn/songs/SongScreen.tsx`, `SongList.tsx`, `app/routes/rmhmusic/songs.$songId.tsx`, history and share modules that reference built-in ids (`components/rmhmusic/learn/history/SongProgress.tsx`, `history-text.ts`, `social/share-text.ts`, `lib/rmhmusic/learn/social/{friends,share,share-schema}.ts`, `lib/rmhmusic/learn/return-path.ts`, `lib/rmhmusic/api/rmhmusic.history.songs.$songId.server.ts`)
- Create: migration deleting `music_song_best` rows whose `songId` is not a `MusicSong` id
- Test: update `songs.server.test.ts`, `catalog.test.ts` removed, add `songs-db.server.test.ts`

**Interfaces:**
- Consumes: `getSong`, `scoreToSong`.
- Produces: `loadPlayableSong(viewerId, id): Promise<Song | null>`; `isSongId` replaced by an async existence check inside `saveSongRun`; `songBestBody.songId` now validated by length only, existence checked server-side.

- [ ] **Step 1: Write failing tests**: `saveSongRun` scores a run on a database song and rejects an id the viewer cannot see; `loadSongBests` returns bests only for songs the viewer can still see; a song deleted after play drops its bests.
- [ ] **Step 2: Confirm FAIL**, then implement `loadPlayableSong` and rewire `saveSongRun`/`loadSongBests`.
- [ ] **Step 3: Rewire `SongScreen`** to fetch its song with a typed `api()` call and show the display-only state when `scoreToSong` is `null`; confirm the slice-it setlist does not use these ids (`rg 'songs/catalog' features/`).
- [ ] **Step 4: Delete `catalog.ts`**, fix imports until `pnpm typecheck` is clean, and run `pnpm test lib/rmhmusic components/rmhmusic`.
- [ ] **Step 5: Commit and PR** `feat(rmhmusic): play-along on member songs; remove built-in songs`.

### Task 3b: Responsive RMH Music shell

**Files:**
- Modify: `components/rmhmusic/learn/LessonScreen.tsx` (`Shell`, today a single `max-w-3xl` column), `components/rmhmusic/rmhmusic.css`
- Test: `components/rmhmusic/learn/Shell.test.tsx`

**Interfaces:**
- Produces: `Shell` gains `aside?: ReactNode` (a sidebar shown beside the content from `lg` up and stacked below it on phones) and `wide?: boolean` (content column grows to `max-w-6xl` from `lg`). Text blocks inside keep their own readable width. Existing callers are unchanged until they pass either prop.

- [ ] **Step 1: Write failing tests**: without `aside` or `wide` the column class is unchanged; with `aside` both regions render and the aside comes after the content in DOM order (so phones stack it below).
- [ ] **Step 2: Implement** the two-column grid with the app tokens; look at it at 390px and 1280px, Day and Night, and Arabic (sidebar flips to the start side).
- [ ] **Step 3: Run** tests, typecheck, lint; **Commit and PR** `feat(rmhmusic): wide-screen shell with a side panel`.

### Task 4: Songs library UI (my songs, public search, folders)

**Files:**
- Modify: `components/rmhmusic/learn/songs/SongList.tsx`; create `SongLibrary.tsx`, `FolderPicker.tsx`, `SongMetaForm.tsx` beside it; new route `app/routes/rmhmusic/songs.new.tsx`
- Test: `SongLibrary.test.tsx`

**Interfaces:**
- Consumes: Task 2 API via typed `api()` callers.
- Layout: from `lg`, folders and filters sit in a sidebar and songs fill a multi-column grid; the list is a single column on phones.
- Produces: `<SongLibrary />` with tabs "Mine" and "Public", search box (debounced 250 ms), folder tree, empty states, and a "New song" action that routes to the editor.

- [ ] **Step 1: Write failing tests**: empty Mine shows the new-song prompt; public search renders results and a no-results message; folder create, rename and delete flows call the API.
- [ ] **Step 2: Implement** with the site tokens and `components/ui/` primitives; strings through `t()` then `pnpm i18n:extract`.
- [ ] **Step 3: Look at it** at 390px and 1280px, Day and Night, and Arabic, per `design.md`.
- [ ] **Step 4: Run** `pnpm test components/rmhmusic`, `pnpm typecheck`, `pnpm lint`.
- [ ] **Step 5: Commit and PR** `feat(rmhmusic): songs library, search and folders`.

### Task 5: VexFlow renderer (staff and tab, read-only)

> **As built:** the pure layout is `lib/rmhmusic/score/layout.ts` (plus `eventAt` for the editor's hit test), the drawing is `components/rmhmusic/score/draw.ts` and `ScoreRenderer.tsx`, loaded on demand (VexFlow is about 2 MB). The play-along keeps `ScoreView` (its right/wrong marks and fixed window are tuned and could not be re-checked by eye here); the song page shows `ScoreRenderer` as a read-only "Written music" section under it. `onPick` moves to Task 6 with the editor's keyboard navigation.

**Files:**
- Modify: `package.json` (add `vexflow`)
- Create: `components/rmhmusic/score/layout.ts`, `ScoreRenderer.tsx`, `components/rmhmusic/score/__tests__/layout.test.ts`

**Interfaces:**
- Produces: `layoutScore(doc: ScoreDoc, width: number): { systems: SystemLayout[]; eventBoxes: EventBox[] }` (pure, no DOM; `EventBox = { measure: number; event: number; x: number; y: number; w: number; h: number; system: number }`); `<ScoreRenderer doc width cursor? onPick? />` drawing staff, tab or both via VexFlow `Stave`/`TabStave`.

- [ ] **Step 1: Write failing tests** for `layoutScore`: measures wrap into systems at the given width; every event has a box; a 1-measure doc yields one system; tab and both modes produce different heights.
- [ ] **Step 2: Implement** layout (our own line breaking) and the VexFlow drawing layer behind `ScoreRenderer`; render in `useEffect` into an SVG.
- [ ] **Step 3: Replace `ScoreView`** use in `SongScreen` with `ScoreRenderer`, then delete `ScoreView.tsx`.
- [ ] **Step 4: Run** tests, typecheck, lint; look at staff-only, tab-only, both, 6/8, and an 8-measure song at 390px.
- [ ] **Step 5: Commit and PR** `feat(rmhmusic): VexFlow score renderer`.

### Task 6: Editor

**Files:**
- Create: `components/rmhmusic/score/useScoreEditor.ts`, `ScoreEditor.tsx`, `EditorToolbar.tsx`; route `app/routes/rmhmusic/songs.$songId.edit.tsx`
- Test: `useScoreEditor.test.ts`

**Interfaces:**
- Produces: `useScoreEditor(initial: ScoreDoc)` returning `{ doc, cursor, canUndo, canRedo, dispatch(action) }` with actions `insertNote(pitch)`, `setDuration(dur)`, `toggleDot`, `insertRest`, `toggleTie`, `setFret(string, fret)`, `addChord(symbol)`, `deleteEvent`, `moveCursor(delta)`, `addMeasure`, `setMeta(patch)`, `undo`, `redo`. Reducer is pure; every action keeps measures filled to the meter or flags them.

- [ ] **Step 1: Write failing reducer tests**: insert fills a measure and rolls to the next; undo restores exactly; toggling a tie on the last note of a bar links the next bar's note; setting a fret recomputes pitch from tuning and capo; invalid fret is rejected.
- [ ] **Step 2: Implement** the reducer, keyboard entry (letters, 1 to 7 for durations, arrows) and click-to-pick via `eventBoxes`; autosave draft to the API every 5 seconds when dirty; unsaved-changes warning.
- [ ] **Step 3: Run** tests; look at it in Day and Night at 390px and 1280px; keyboard-only pass.
- [ ] **Step 4: Commit and PR** `feat(rmhmusic): score editor`.

### Task 7: Playback with cursor

**Files:**
- Create: `components/rmhmusic/score/playback.ts`, `usePlayback.ts`; test `playback.test.ts`
- Consumes: `lib/rmhmusic/learn/audio/sequence.ts`, `metronome.ts`, `eventBoxes`.

**Interfaces:**
- Produces: `buildTimeline(doc: ScoreDoc): { atBeat: number; midis: number[]; beats: number; measure: number; event: number }[]` and `usePlayback(doc)` returning `{ playing, position, play, pause, seek, setTempoScale }`; repeats expand once endings land in a later task.

- [ ] **Step 1: Write failing tests**: timeline length and onsets for a rest-and-tie doc; chords sound all heads; tempo scale changes durations only.
- [ ] **Step 2: Implement** and wire the cursor to the renderer; loop a selected range.
- [ ] **Step 3: Run** tests, typecheck; **Commit and PR** `feat(rmhmusic): score playback`.

### Task 8: MusicXML import and export

**Files:**
- Create: `lib/rmhmusic/score/musicxml.ts`; test `lib/rmhmusic/score/__tests__/musicxml.test.ts`; import/export buttons in `SongMetaForm.tsx`

**Interfaces:**
- Produces: `parseMusicXml(xml: string): { doc: ScoreDoc; warnings: string[] }` (throws `MusicXmlError` over 2 MB, nesting over 64, or with a DOCTYPE/entity declaration), `toMusicXml(doc: ScoreDoc, meta: { title: string; composer: string }): string`.

- [ ] **Step 1: Write failing tests**: round trip keeps pitches, durations, ties, rests, key and meter; a multi-part file uses the first part and warns; a DOCTYPE entity bomb throws `MusicXmlError`; unsupported elements produce warnings, never silent note loss.
- [ ] **Step 2: Implement** with `DOMParser` on the client, a strict size and depth guard first; compressed `.mxl` is out of scope for now.
- [ ] **Step 3: Run** tests and typecheck; **Commit and PR** `feat(rmhmusic): MusicXML import and export`.

### Task 9: Reports and moderation hooks

**Files:**
- Modify: `lib/moderation/report-constants.ts` (add `music-song`), `lib/rmhmusic/learn/moderation.server.ts`, report button on the song screen
- Test: extend `lib/moderation/__tests__/music-reports.test.ts`

- [ ] **Step 1: Write failing tests**: a report on a public song is accepted, on a private song of another member is rejected; reaching the threshold sets `hidden` and removes it from search; the owner still sees it.
- [ ] **Step 2: Implement**, run the moderation tests and typecheck.
- [ ] **Step 3: Commit and PR** `feat(rmhmusic): report and hide public songs`.

---

## Self-review

- Spec coverage: library, search, folders, visibility and attestation (2, 4); editor staff, tab and chords (6); playback (7); MusicXML (8); play-along and removal of built-ins (3); moderation (9). Phases 2 and 3, triplet/repeat/lyrics polish and Guitar Pro are later plans. The `music-song` report threshold number is the builder's call.
- Types match across tasks: `ScoreDoc`, `scoreToSong`, `getSong`, `eventBoxes`.
- Proportion: signatures and test names only; bodies are left to the implementer.
