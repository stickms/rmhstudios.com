-- s17 02: a session journal for RMHCharacters parties. Additive only: one new table, no change to an existing one.
CREATE TABLE "rmh_character_party_journal_entry" (
    "id" TEXT NOT NULL,
    "partyId" TEXT NOT NULL,
    "authorId" TEXT NOT NULL,
    "title" VARCHAR(120) NOT NULL,
    "body" TEXT NOT NULL,
    "sessionOn" VARCHAR(10),
    "pinned" BOOLEAN NOT NULL DEFAULT false,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMP(3) NOT NULL,
    "moderatedAt" TIMESTAMP(3),

    CONSTRAINT "rmh_character_party_journal_entry_pkey" PRIMARY KEY ("id")
);

CREATE INDEX "rmh_character_party_journal_entry_partyId_sessionOn_created_idx" ON "rmh_character_party_journal_entry"("partyId", "sessionOn" DESC, "createdAt" DESC);
CREATE INDEX "rmh_character_party_journal_entry_authorId_idx" ON "rmh_character_party_journal_entry"("authorId");

ALTER TABLE "rmh_character_party_journal_entry" ADD CONSTRAINT "rmh_character_party_journal_entry_partyId_fkey" FOREIGN KEY ("partyId") REFERENCES "rmh_character_party"("id") ON DELETE CASCADE ON UPDATE CASCADE;
ALTER TABLE "rmh_character_party_journal_entry" ADD CONSTRAINT "rmh_character_party_journal_entry_authorId_fkey" FOREIGN KEY ("authorId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
