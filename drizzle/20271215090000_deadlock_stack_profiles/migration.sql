-- RMH Deadlock: editable stack profiles (a callsign, a short bio and a display order) and the admin settings row that
-- holds how much ranked, unranked and Street Brawl games count toward impact. Additive: three nullable or defaulted
-- columns and one new table. Nothing existing is rewritten.

-- AlterTable
ALTER TABLE "deadlock_stack_member" ADD COLUMN "nickname" VARCHAR(32),
ADD COLUMN "bio" VARCHAR(240),
ADD COLUMN "sortOrder" INTEGER NOT NULL DEFAULT 0;

-- CreateTable
CREATE TABLE "deadlock_settings" (
    "id" INTEGER NOT NULL DEFAULT 1,
    "rankedWeight" DOUBLE PRECISION NOT NULL DEFAULT 1,
    "unrankedWeight" DOUBLE PRECISION NOT NULL DEFAULT 0.7,
    "brawlWeight" DOUBLE PRECISION NOT NULL DEFAULT 0.3,
    "updatedById" TEXT,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "deadlock_settings_pkey" PRIMARY KEY ("id")
);
