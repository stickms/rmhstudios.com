-- Flyover setting (Sprint 16, 03): 'on' | 'off'. Additive only: one nullable column with no default and no backfill,
-- so the old image running during a blue/green swap never names it and NULL means the built-in default (on). The
-- retired `reduceMotion` column is deliberately NOT reused: it holds stale values with different semantics.
-- AlterTable
ALTER TABLE "appearance_preference" ADD COLUMN "flyover" VARCHAR(8);
