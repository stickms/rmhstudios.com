-- Index 31 foreign keys that running code looks rows up by, and that no index starts with: a member's liked songs, the
-- replies under a build comment, the decks' card reviews that go when a card does. The other 78 stay without one,
-- because nothing finds rows by them alone.
--
-- Built CONCURRENTLY, so no table stops taking writes. There is no `$$` body here on purpose: the runner then sends one
-- statement at a time, which CONCURRENTLY needs.
--
-- Each index is dropped before it is built. That does nothing on a first run; if a build was cut off, it clears the
-- INVALID index that is left behind, so the file can be run again from the top.
--
-- A concurrent build waits for the transactions that were open when it began, and deploy.sh's lock_timeout of 5 s would
-- end that wait and fail the release. The wait holds up no reads or writes, so it may take longer here.
SET lock_timeout = '5min';

DROP INDEX CONCURRENTLY IF EXISTS "ai_persona_message_userId_idx";
CREATE INDEX CONCURRENTLY "ai_persona_message_userId_idx" ON "ai_persona_message" ("userId");
DROP INDEX CONCURRENTLY IF EXISTS "bot_queued_comment_parentId_idx";
CREATE INDEX CONCURRENTLY "bot_queued_comment_parentId_idx" ON "bot_queued_comment" ("parentId");
DROP INDEX CONCURRENTLY IF EXISTS "build_comment_userId_idx";
CREATE INDEX CONCURRENTLY "build_comment_userId_idx" ON "build_comment" ("userId");
DROP INDEX CONCURRENTLY IF EXISTS "build_comment_parentId_createdAt_idx";
CREATE INDEX CONCURRENTLY "build_comment_parentId_createdAt_idx" ON "build_comment" ("parentId", "createdAt");
DROP INDEX CONCURRENTLY IF EXISTS "build_view_userId_idx";
CREATE INDEX CONCURRENTLY "build_view_userId_idx" ON "build_view" ("userId");
DROP INDEX CONCURRENTLY IF EXISTS "community_createdById_idx";
CREATE INDEX CONCURRENTLY "community_createdById_idx" ON "community" ("createdById");
DROP INDEX CONCURRENTLY IF EXISTS "community_contributor_score_userId_idx";
CREATE INDEX CONCURRENTLY "community_contributor_score_userId_idx" ON "community_contributor_score" ("userId");
DROP INDEX CONCURRENTLY IF EXISTS "doctrine_reaction_incidentId_idx";
CREATE INDEX CONCURRENTLY "doctrine_reaction_incidentId_idx" ON "doctrine_reaction" ("incidentId");
DROP INDEX CONCURRENTLY IF EXISTS "flashcard_deck_folderId_idx";
CREATE INDEX CONCURRENTLY "flashcard_deck_folderId_idx" ON "flashcard_deck" ("folderId");
DROP INDEX CONCURRENTLY IF EXISTS "flashcard_review_cardId_idx";
CREATE INDEX CONCURRENTLY "flashcard_review_cardId_idx" ON "flashcard_review" ("cardId");
DROP INDEX CONCURRENTLY IF EXISTS "flashcard_review_log_cardId_idx";
CREATE INDEX CONCURRENTLY "flashcard_review_log_cardId_idx" ON "flashcard_review_log" ("cardId");
DROP INDEX CONCURRENTLY IF EXISTS "flashcard_test_result_deckId_idx";
CREATE INDEX CONCURRENTLY "flashcard_test_result_deckId_idx" ON "flashcard_test_result" ("deckId");
DROP INDEX CONCURRENTLY IF EXISTS "game_stat_userId_idx";
CREATE INDEX CONCURRENTLY "game_stat_userId_idx" ON "game_stat" ("userId");
DROP INDEX CONCURRENTLY IF EXISTS "home_favorite_listingId_idx";
CREATE INDEX CONCURRENTLY "home_favorite_listingId_idx" ON "home_favorite" ("listingId");
DROP INDEX CONCURRENTLY IF EXISTS "ladder_alert_event_jobId_idx";
CREATE INDEX CONCURRENTLY "ladder_alert_event_jobId_idx" ON "ladder_alert_event" ("jobId");
DROP INDEX CONCURRENTLY IF EXISTS "ladder_application_jobId_idx";
CREATE INDEX CONCURRENTLY "ladder_application_jobId_idx" ON "ladder_application" ("jobId");
DROP INDEX CONCURRENTLY IF EXISTS "ladder_company_ownerId_idx";
CREATE INDEX CONCURRENTLY "ladder_company_ownerId_idx" ON "ladder_company" ("ownerId");
DROP INDEX CONCURRENTLY IF EXISTS "ladder_job_action_jobId_idx";
CREATE INDEX CONCURRENTLY "ladder_job_action_jobId_idx" ON "ladder_job_action" ("jobId");
DROP INDEX CONCURRENTLY IF EXISTS "ladder_product_event_jobId_idx";
CREATE INDEX CONCURRENTLY "ladder_product_event_jobId_idx" ON "ladder_product_event" ("jobId");
DROP INDEX CONCURRENTLY IF EXISTS "ladder_review_task_jobId_idx";
CREATE INDEX CONCURRENTLY "ladder_review_task_jobId_idx" ON "ladder_review_task" ("jobId");
DROP INDEX CONCURRENTLY IF EXISTS "ladder_review_task_sourceId_idx";
CREATE INDEX CONCURRENTLY "ladder_review_task_sourceId_idx" ON "ladder_review_task" ("sourceId");
DROP INDEX CONCURRENTLY IF EXISTS "listing_buyerId_idx";
CREATE INDEX CONCURRENTLY "listing_buyerId_idx" ON "listing" ("buyerId");
DROP INDEX CONCURRENTLY IF EXISTS "notification_actorId_idx";
CREATE INDEX CONCURRENTLY "notification_actorId_idx" ON "notification" ("actorId");
DROP INDEX CONCURRENTLY IF EXISTS "research_highlight_savedWorkId_idx";
CREATE INDEX CONCURRENTLY "research_highlight_savedWorkId_idx" ON "research_highlight" ("savedWorkId");
DROP INDEX CONCURRENTLY IF EXISTS "rmhtube_chat_message_replyToId_idx";
CREATE INDEX CONCURRENTLY "rmhtube_chat_message_replyToId_idx" ON "rmhtube_chat_message" ("replyToId");
DROP INDEX CONCURRENTLY IF EXISTS "rmhtube_room_hostId_idx";
CREATE INDEX CONCURRENTLY "rmhtube_room_hostId_idx" ON "rmhtube_room" ("hostId");
DROP INDEX CONCURRENTLY IF EXISTS "saved_item_folderId_idx";
CREATE INDEX CONCURRENTLY "saved_item_folderId_idx" ON "saved_item" ("folderId");
DROP INDEX CONCURRENTLY IF EXISTS "slice_daily_entry_songId_idx";
CREATE INDEX CONCURRENTLY "slice_daily_entry_songId_idx" ON "slice_daily_entry" ("songId");
DROP INDEX CONCURRENTLY IF EXISTS "SongLike_userId_createdAt_idx";
CREATE INDEX CONCURRENTLY "SongLike_userId_createdAt_idx" ON "SongLike" ("userId", "createdAt" DESC);
DROP INDEX CONCURRENTLY IF EXISTS "user_build_categoryId_visibility_idx";
CREATE INDEX CONCURRENTLY "user_build_categoryId_visibility_idx" ON "user_build" ("categoryId", "visibility");
DROP INDEX CONCURRENTLY IF EXISTS "user_mute_mutedId_idx";
CREATE INDEX CONCURRENTLY "user_mute_mutedId_idx" ON "user_mute" ("mutedId");

RESET lock_timeout;
