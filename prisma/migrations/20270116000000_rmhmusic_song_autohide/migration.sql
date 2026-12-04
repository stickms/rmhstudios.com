-- RMH Music songs: hide a public song for review once enough trusted members reported it (the RMHBox pack rule).
-- Additive only: one nullable column and one column with a default, so the old image running during a blue/green swap
-- never names them.
-- AlterTable
ALTER TABLE "music_song" ADD COLUMN "autoHiddenAt" TIMESTAMP(3),
ADD COLUMN "reportCount" INTEGER NOT NULL DEFAULT 0;
