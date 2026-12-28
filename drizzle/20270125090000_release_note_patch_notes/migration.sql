-- Patch notes from deploys (scripts/gen-patch-notes.mjs): the commit a note was written for, its pull request and the
-- games and apps it added. Additive: three nullable or defaulted columns and one unique index.

-- migration-safety: acknowledged[create-index-not-concurrent] release_note holds a few dozen rows and is written only
-- by admins and by deploy.sh once per release, so the index builds in milliseconds and blocks no member's write.

-- AlterTable
ALTER TABLE "release_note" ADD COLUMN "commitSha" VARCHAR(40),
ADD COLUMN "prNumber" INTEGER,
ADD COLUMN "catalogIds" TEXT[] DEFAULT ARRAY[]::TEXT[];

-- CreateIndex
CREATE UNIQUE INDEX "release_note_commitSha_key" ON "release_note"("commitSha");
