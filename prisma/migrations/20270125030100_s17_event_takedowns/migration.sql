-- Takedowns of events and event updates (s17-16). Additive: one nullable column on each table, no default and no
-- rewrite. A moderator's takedown stamps the time; a removal review that restores the item clears it.

-- AlterTable
ALTER TABLE "event" ADD COLUMN "moderatedAt" TIMESTAMP(3);

-- AlterTable
ALTER TABLE "event_update" ADD COLUMN "moderatedAt" TIMESTAMP(3);
