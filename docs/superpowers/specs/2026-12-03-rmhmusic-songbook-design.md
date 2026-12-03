# RMH Music songbook: member songs, editor, AI import, audio transcription

Status: draft for approval. Date: 2026-12-03.

## Intent and why

RMH Music (`/rmhmusic`) teaches reading and playing. Its Songs tab is eight
hard-coded public-domain melodies (`lib/rmhmusic/learn/songs/catalog.ts`). Members want to bring their own
music: write it in an editor, scan it from a photo or PDF, or draft it from a recording, keep it private or
share it publicly, and play along to it in the existing play-along (`SongScreen`).

Success: a member can get any single-instrument part (melody, or notation with guitar tab) into the app in a
few minutes, correct it, save it, find other members' public songs, and play along to it.

## Goals

1. A song library backed by the database: private or public songs, search, metadata (title, composer, key,
   tempo, instrument, tags), and user folders.
2. A notation editor for ONE part per song: standard staff, guitar tab, or both, with chord symbols.
3. Import by image or PDF, read by DeepSeek vision, ALWAYS followed by a preview step where the member
   approves or changes the result. Only parsed note data is saved, never the upload.
4. AI limits by tier through the existing AI budget; admins unlimited.
5. Audio to score drafts (stem split, then pitch to notes), running entirely in the member's browser.
6. Interchange: MusicXML import and export. Guitar Pro is optional later.

## Non-goals

- Multi-part scores (piano grand staff, band, orchestral). One part per song; members group instruments
  for one piece with folders.
- Server-side audio processing.
- A marketplace, paid songs, or licensed catalogues.
- Replacing the existing lessons, sprint or tuner.

## Anti-goals

- Saving member uploads (the PDF or image) or audio. Parsed data only.
- AI output saved without the member seeing and approving it.
- Public songs with no way to report or remove them.
- A second, unmetered path to DeepSeek.

## Constraints from the codebase

- All AI calls go through `lib/ai/provider.server.ts` `runTask`, which writes an `AiUsage` row. Budgets are
  monthly micro-dollars per tier in `lib/ai/budget.server.ts` (`free`, `starter`, `pro`, `enterprise`; the
  request's "free/pro/max" is read as free/pro/enterprise, with starter added in between: my call).
  Vision needs a new content-parts path, because the provider seam is text-only today.
- DeepSeek vision (api-docs.deepseek.com/guides/vision, checked 2026-12-03): model `deepseek-flash`; JPEG,
  PNG, GIF, WebP only; each image costs at most about 1,024 tokens and is resized to roughly 1300px; no PDF
  input is documented. So PDFs are rasterised in the browser, and each page is cut into strips (one per line
  of music) so the notation stays legible.
- New JSON endpoints use a typed contract, `implement()` and `api()`. Run `pnpm api:routes` after adding
  handlers. English strings use `t("key", { defaultValue })` then `pnpm i18n:extract`. UI work follows
  design.md and the definition of done in `docs/design-language.md`.
- `MusicSongBest` keys scores by `songId` validated against the built-in list in code; that validation
  moves to the database.
- Moderation already has music report targets (`lib/moderation/report-constants.ts`); songs add a target.

## Approaches considered (notation layer)

- **A. alphaTab renderer and player, own editing UI on top.** Tab and playback built in; large library,
  and the editing UI is still ours.
- **B. VexFlow with everything custom (chosen by the member).** Low-level drawing for staff and tab
  (`Stave`, `TabStave`); we build layout, cursor, editing and playback ourselves, on the audio code in
  `lib/rmhmusic/learn/audio`. Most control and smallest footprint, matches the current hand-built
  `ScoreView`; most work, with page-synced playback the hardest part.
- **C. Verovio or OpenSheetMusicDisplay.** Faithful engraving from MusicXML, poor editing and weak tab.
  Rejected.

Chosen: B. Consequence worth knowing: the member accepted the extra work for control; the plan should
build the score model and playback first and treat VexFlow purely as a drawing layer so it can be swapped.

## Design

### Score model (the source of truth)

A compact, versioned JSON document, validated with Zod, one part per song:
`{ v, meta (key, time, tempo, tuning, capo), clef(s), measures[] }`; each measure has voices of events:
note (one or more pitches, each with optional string and fret), rest, duration (whole to 64th, dots,
triplets), ties, accidentals kept as spelled, chord symbols, repeats and endings, lyrics optional. This
supersedes the string format in `notation.ts`, which has no rests, ties or chords.

- Tab: pitch plus string and fret. When only pitch is known (staff input, MusicXML without tab), a fingering
  helper (extend `fingering.ts`) proposes positions the member can edit.
- Melody line for play-along: derived from the model (top voice, single notes, rests skipped) into the
  existing `ScoreNote` shape so `scoring.ts`, `machine.ts` and `SongScreen` keep working. A song with no
  usable melody line (for example only chords) is playable as display only.
- MusicXML in and out are converters to and from this model. Guitar Pro is a later converter.

### Storage

New tables in `prisma/schema/rmhmusic.prisma`:
`MusicSong` (id, ownerId, title, composer, key/time/bpm, instrument, tags, visibility `private|public`,
score JSON, size, status, createdAt/updatedAt, source `editor|image|musicxml|audio`), `MusicFolder`
(owner, name, optional parent), folder membership (a song can be in several folders), and
`MusicSongBest` re-pointed at `MusicSong`. Search is Postgres full text on title, composer and tags,
public songs only plus the member's own. A size cap per song and a count cap per tier protect storage.
The eight built-in songs and their bests are removed by migration (member's decision: "remove the
defaults").

### Editor (phase 1)

Single-part editor: staff, tab or both; click or keyboard note entry, durations, rests, accidentals, ties,
chord symbols, key/time/tempo, undo/redo, playback with cursor, autosave of drafts. The page is a
full-screen app route using the app theme, not `SiteShell`.

### Image and PDF import (phase 2)

1. Member picks an image or PDF. The browser rasterises PDF pages and cuts each page into line strips.
2. Strips go to a new server endpoint. A vision task runs `deepseek-flash` through the provider seam and
   asks for the score-model JSON for ONE part; the member names which part if the page has several.
3. The result is validated; invalid output is retried once with the validation errors, then reported.
4. **Preview step:** the member sees the parsed score rendered next to the original strip (the upload is
   held in memory in the browser only), edits it in the editor, and chooses Approve (save) or Change
   (re-run with a note such as "this is guitar tab" or "bar 12 is wrong", which counts as another use).
5. Only the approved JSON is stored. Nothing is saved before approval.

Limits: each import is metered through `runTask`. Tier ceilings come from the existing monthly budget, plus
a per-tier monthly page cap shown to the member as "n of m pages left" (exact numbers left to the builder,
checked against real DeepSeek cost). Admins bypass both. Over-limit uses the existing 402 upgrade
envelope. A rate limit applies as for other AI endpoints.

### Audio to score (phase 3)

All in the browser: Demucs (ONNX, WebAssembly or WebGPU) splits stems, Basic Pitch turns a chosen stem to
MIDI, which becomes a draft in the score model and goes through the same preview and editor. No limits
and no server cost, by the member's decision. Needs: model download cached in IndexedDB, progress and
cancel, a 30 to 60 second selection option, graceful failure on weak devices, and a clear label that
tab from audio is a guess.

### Sharing and moderation

Songs are private by default. Making one public needs an attestation (my call): "I wrote this, it is
public domain, or I have permission." Public songs can be reported through the existing flow (new
`music-song` target), unpublished by moderators, and removed with their owner's account. Public pages get
`buildMeta`, canonical URL and noindex until moderated indexing is decided (builder's call).

### Folders

Per-member, private organisation (name, optional nesting). A song may sit in several folders. Public
sharing of a whole folder is out of scope for now (my call).

## Phases and order

1. Score model, editor, DB, Songs tab rebuild (library, search, folders, visibility), playback, MusicXML
   in and out, migration removing built-ins. Play-along adapted to the derived melody line.
2. Image and PDF import with preview and approval, AI limits.
3. Browser audio transcription.

Each phase gets its own plan and is shippable alone.

## Left to the builder

VexFlow version and wrapper structure; exact cap numbers per tier; prompt wording and strip-cutting
heuristics; fingering heuristic; indexing of public songs; schema field details; how drafts autosave.

## Calls made after the builder check (my calls, change any)

- **Vision seam:** extending `provider.server.ts` to accept image content parts is part of phase 2. Cost is
  taken from the token usage DeepSeek returns, so image tokens land in `AiUsage` with no schema change.
  One "page" is one uploaded page or image, however many strips it is cut into. A "Change" re-run counts
  as another page.
- **Play-along derivation:** an adapter flattens ties (merged into one longer note) and turns rests into
  gaps in the timeline. The melody is the highest-pitched single-note voice; the member can mark a different
  voice or staff as "the melody". A part with no usable line is display-only.
- **Built-ins removed:** the Songs tab starts empty. References to built-in ids (history `SongProgress`,
  share and friends, `return-path`, `rmhmusic.history.songs.$songId`) are moved to database songs in phase 1,
  and the old best scores are deleted by migration. The slice-it setlist is a separate feature; verify it
  does not use these ids.
- **Phase 1 scope:** the full list stays in scope but is ordered: pitches, durations, rests, ties, chords
  and tab first; triplets, repeats and chord symbols next; lyrics and multiple voices last. MusicXML
  round trip is best effort, and import never drops notes silently.
- **Demucs:** stem splitting is optional; skipping it runs Basic Pitch on the whole mix. Model files are
  self-hosted and cached. Desktop browsers are the target; phones are best effort.
- **Moderation:** public songs are play-only for other members, with no copy or fork in v1. A report
  threshold hides a song pending review. Unpublishing keeps the owner's private copy and everyone's
  own best scores, which stay private to them.
- **Access:** the whole of `/rmhmusic` is members-only, so public songs are visible to signed-in members only,
  with search rate limited.

## Open items

None blocking.
