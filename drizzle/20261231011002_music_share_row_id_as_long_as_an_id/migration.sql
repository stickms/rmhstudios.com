-- rmh:contract-ok varchar(32) to varchar(64) only makes the column longer: the running release reads and writes it as before, and PostgreSQL does not rewrite the table.
-- A song best's id is a UUID of 36 characters: sharing one failed. Longer only, so the table is not rewritten, and code of
-- before this migration goes on working.
ALTER TABLE "music_share" ALTER COLUMN "rowId" SET DATA TYPE varchar(64);
