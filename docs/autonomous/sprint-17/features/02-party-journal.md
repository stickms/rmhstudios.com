# 02 — A session journal for RMHCharacters parties

Surface: RMHCharacters (`/rmhcharacters`), a party's view gains a "Journal" tab the GM writes and the party reads.
Wave 2. Namespace `party-journal`. App tier (L8).

**Who, how often, what before:** a GM who runs a weekly campaign in an RMHCharacters party writes up each session, and
every player reads it before the next one; before, a party had a roster, initiative and a roll log but nowhere to keep
what happened, so recaps lived in other apps.

## User story

As the GM of a party, I want to write a short entry after each session — what happened, who we met, the loot — and pin
the one that matters, so that my players arrive at the next session knowing where they are. As a player, I want to read
the journal on my phone and be told when a new entry is up.

## Requirements elicitation

- **What exists (verified):**
  - `prisma/schema/rmhcharacters.prisma`: `RmhCharacterParty` (`ownerId` is the GM, `name`, `system`, `inviteCode`,
    `initiative`, `turnIndex`, `orderVersion`), `RmhCharacterPartyMember` (`@@id([partyId, userId])`, `sheetShared`),
    `RmhCharacterPartyRoll`. No notes or journal of any kind.
  - `features/rmhcharacters/engine/party.server.ts` (`getParty`, `listParties`, `deleteParty`, `removeMember`,
    `exportCharacterParties`), `party-access.server.ts` (who may read a party), `party.contract.ts`,
    `party-schema.ts`; endpoints in `features/rmhcharacters/api/rmhcharacters.parties.$id*.server.ts`; the UI in
    `features/rmhcharacters/ui/PartyView.tsx`, `useParty.ts`.
  - The report path (`lib/moderation/report-constants.ts` `REPORT_ENTITY_TYPES`, `REMOVABLE_REPORT_ENTITY_TYPES`,
    `MEMBER_ITEM_REPORT_TYPES`; `moderation.report.server.ts`; `triage.server.ts`; `my-reports.server.ts`;
    `components/moderation/MyReportsPanel.tsx`; `components/feed/report-kind-label.ts`), with `moderatedAt` takedowns
    and the reversible removals of sprint 15 16 (`REVERSIBLE_REMOVAL_TYPES`, `lib/moderation/removal-reviews.ts`).
  - Member-text timeouts: `lib/moderation/restriction-paths.ts` (`RESTRICTION_WRITERS`, `MEMBER_TEXT_MODELS`).
- **Decisions:**
  - **Only the GM writes;** every current member reads. A member who leaves or is removed loses access at once (reads go
    through `party-access.server.ts`).
  - **An entry** is a title (1–120), a body (1–8,000 characters, plain text, paragraphs kept, links not made live), an
    optional session date (`YYYY-MM-DD`, the GM's day) and a pinned flag (at most one pinned entry a party). Entries list
    newest session first; the pinned one leads.
  - **Cap:** 500 entries a party, checked under `lockKey(tx, 'party-journal:<partyId>')`; the refusal is the new code
    `PARTY_JOURNAL_LIMIT` ("This journal is full. Delete an entry to write another.", param `max`).
  - **Notices:** a new entry notifies every member except the GM with the keyed notice `party-journal-entry`
    (`{{party}}: {{title}}`), one unread notice per party (a second entry before the first is read updates it, the
    way `notifyThreadReply` keys thread replies). Editing never notifies.
  - **Reports:** a party member may report an entry (`party-journal-entry`, a member-item type, removable). A takedown
    stamps `moderatedAt`; the entry disappears for the party and the GM sees "Removed by a moderator"; it is
    reversible through the sprint 15 16 removal reviews.
  - **Timeouts:** a GM under a `comment` timeout cannot write or edit entries (`FEATURE_RESTRICTED_UNTIL`).
  - **Erasure:** entries authored by the erased member are deleted (they are the GM's writing about a party the erasure
    also removes). **Export:** the member's own entries (title, body, date, party name).

## Functional requirements

1. FR-1 Schema `RmhCharacterPartyJournalEntry` (`id`, `partyId` → party Cascade, `authorId` → `User`
   `@relation("RmhCharacterPartyJournal")`, `title` VarChar(120), `body` Text, `sessionOn` VarChar(10)?, `pinned`,
   `createdAt`, `updatedAt`, `moderatedAt`?; `@@index([partyId, sessionOn(sort: Desc), createdAt(sort: Desc)])`,
   `@@index([authorId])`; table `rmh_character_party_journal_entry`). Migration
   `20270125020100_s17_party_journal`.
2. FR-2 `features/rmhcharacters/engine/journal.server.ts`, `journal.ts` (pure: ordering, pin rule, validation),
   `journal-schema.ts`, `journal.contract.ts`.
3. FR-3 Registered endpoints `features/rmhcharacters/api/rmhcharacters.parties.$id.journal.server.ts` (GET members,
   POST GM) and `rmhcharacters.parties.$id.journal.$entryId.server.ts` (PATCH, DELETE GM), all `implement()`, private
   (no cache), `rateLimit: 'write'` on writes.
4. FR-4 UI `features/rmhcharacters/ui/PartyJournal.tsx` (list, reader, editor) as a tab of `PartyView.tsx`; the editor
   is lazy-loaded (zod stays off the route's first chunk); Report on each entry for members (opens
   `components/moderation/ReportDialog.tsx` with the entity type).
5. FR-5 The report path lines, the notice, the refusal code, the restriction writer, the erasure and export lines, each
   under its Wave 0 anchor.

## Non-functional requirements

- **Query shapes:** `sessionOn` and `moderatedAt` are optional (null comparisons allowed); the list is bounded (`take`
  50 with a keyset cursor on `(sessionOn, createdAt, id)`).
- **Direction:** titles and bodies render with `dir="auto"`; the component is in `USER_TEXT_RENDERERS`.
- **Phones at 390 px:** an entry row's date and menu wrap below a long title; the title truncates in the list.

## Testing requirements

- Main suite `features/rmhcharacters/engine/__tests__/journal.test.ts` (fakes through `shapeChecked`, bodies through
  `assertJsonSafe`): only the GM writes; a removed member cannot read; the 500 cap under the lock; one pinned entry;
  the timeout refusal; taken-down entries hidden from members and marked for the GM.
- Product suite `features/rmhcharacters/engine/__tests__/journal.product.test.ts`: ordering and validation.
- Main suite `lib/account/__tests__/party-journal-erasure.test.ts` (copy `study-erasure.test.ts`).
- The report path's `lib/moderation/__tests__/music-reports.test.ts` (a removable type without a takedown branch
  fails it), `removal-restore-coverage.test.ts`, `notification-labels.test.ts`, the notice-key and refusal catalogue
  tests, `restriction-paths.test.ts`.

## Acceptance criteria

- [ ] A GM writes an entry; each player gets one notice and reads it in the party's Journal tab on a phone.
- [ ] A player cannot write, edit or delete; a removed player can no longer read.
- [ ] A reported entry taken down by a moderator disappears for players and can be restored through a removal review.
- [ ] Erasing the GM's account deletes their entries; the export lists them.

## Out of scope

Player-written entries, comments on entries, images, rich text, sharing an entry outside the party.
