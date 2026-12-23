-- Bingo sets: four levels of visibility in place of public or not, invited people, and a flag for a removal.
--
-- migration-safety: acknowledged bingo_set was added a day before this and holds a handful of rows, so its index builds
-- at once. The old `public` column stays for the servers still running the last release, which read a set changed here
-- as private or as it was, never as more open.

CREATE TYPE "BingoVisibility" AS ENUM ('PRIVATE', 'INVITED', 'UNLISTED', 'PUBLIC');

ALTER TABLE "bingo_set" ADD COLUMN "visibility" "BingoVisibility" NOT NULL DEFAULT 'PRIVATE',
ADD COLUMN "hidden" BOOLEAN NOT NULL DEFAULT false;

-- `public` meant anyone with the link, and was never listed anywhere.
UPDATE "bingo_set" SET "visibility" = 'UNLISTED' WHERE "public";

CREATE INDEX "bingo_set_visibility_updatedAt_idx" ON "bingo_set"("visibility", "updatedAt" DESC);

CREATE TABLE "bingo_set_member" (
    "setId" VARCHAR(10) NOT NULL,
    "userId" TEXT NOT NULL,
    "editor" BOOLEAN NOT NULL DEFAULT false,

    CONSTRAINT "bingo_set_member_pkey" PRIMARY KEY ("setId","userId")
);

CREATE INDEX "bingo_set_member_userId_idx" ON "bingo_set_member"("userId");

ALTER TABLE "bingo_set_member" ADD CONSTRAINT "bingo_set_member_setId_fkey" FOREIGN KEY ("setId") REFERENCES "bingo_set"("id") ON DELETE CASCADE ON UPDATE CASCADE;

ALTER TABLE "bingo_set_member" ADD CONSTRAINT "bingo_set_member_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
