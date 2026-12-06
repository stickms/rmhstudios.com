-- Chart boards (s17-03): the best run per player on one chart is a DISTINCT ON ("userId") read over one chartId ordered by score.
-- Built CONCURRENTLY so it never blocks writes to the large slice_run table, so this file holds exactly ONE statement.
CREATE INDEX CONCURRENTLY IF NOT EXISTS "slice_run_chartId_score_idx"
  ON "slice_run" ("chartId", "score" DESC);
