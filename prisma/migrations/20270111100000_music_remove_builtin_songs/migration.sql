-- The eight built-in songs are gone: songs are members' own now (music_song). Results that pointed at a
-- built-in id have nothing to point at, so they go: song bests, the practice-log entries of song runs and
-- the shared links of song results. Data only; no table changes.
DELETE FROM "music_song_best" WHERE "songId" NOT IN (SELECT "id" FROM "music_song");
DELETE FROM "music_practice_entry" WHERE "kind" = 'song';
DELETE FROM "music_share" WHERE "kind" = 'song';
