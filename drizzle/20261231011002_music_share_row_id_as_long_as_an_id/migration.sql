-- A song best's id is a UUID of 36 characters: sharing one failed. Longer only, so the table is not rewritten, and code of
-- before this migration goes on working.
ALTER TABLE "music_share" ALTER COLUMN "rowId" SET DATA TYPE varchar(64);
