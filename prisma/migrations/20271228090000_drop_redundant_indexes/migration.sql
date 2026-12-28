-- Drop 50 indexes that another index already covers: the same leading columns, operator classes, collations and sort
-- order, and not unique themselves. Every lookup they serve is served by the covering index, so they only cost writes
-- and disk.
--
-- One statement, so that each drop can COMMIT on its own: DROP INDEX takes an ACCESS EXCLUSIVE lock, and in one shared
-- transaction the first table would stay locked while the migration waited for the last. A drop that cannot get its lock
-- in 2 s is retried, and one that never gets it, or whose covering index is missing or invalid here, is left in place
-- with a WARNING: an extra index is harmless, a failed deploy is not.
DO $$
DECLARE
  -- [index to drop, index that covers it]
  pairs text[][] := ARRAY[
    ['Song_uploadedBy_idx', 'Song_uploadedBy_contentHash_key'],
    ['bracket_pick_tournamentId_userId_idx', 'bracket_pick_tournamentId_userId_entrantId_key'],
    ['build_unlock_buildId_idx', 'build_unlock_buildId_createdAt_idx'],
    ['chat_message_reaction_messageId_idx', 'chat_message_reaction_messageId_userId_emoji_key'],
    ['chat_poll_vote_messageId_idx', 'chat_poll_vote_messageId_userId_key'],
    ['content_report_reporterId_idx', 'content_report_reporterId_createdAt_idx'],
    ['creator_membership_creatorId_idx', 'creator_membership_creatorId_supporterId_key'],
    ['custom_feed_ownerId_idx', 'custom_feed_ownerId_kind_idx'],
    ['daily_puzzle_report_userId_idx', 'daily_puzzle_report_userId_gameMode_dateKey_key'],
    ['daily_wheel_spin_userId_idx', 'daily_wheel_spin_userId_dateKey_key'],
    ['doctrine_puzzle_mode_date_idx', 'doctrine_puzzle_mode_date_key'],
    ['doctrine_recruitment_code_code_idx', 'doctrine_recruitment_code_code_key'],
    ['doctrine_sahur_session_dateKey_idx', 'doctrine_sahur_session_dateKey_timezone_key'],
    ['event_occurrence_override_eventId_idx', 'event_occurrence_override_eventId_occurrenceAt_key'],
    ['feed_announcement_poll_vote_optionId_idx', 'feed_announcement_poll_vote_optionId_userId_key'],
    ['feed_signal_userId_kind_idx', 'feed_signal_pkey'],
    ['flashcard_deckId_idx', 'flashcard_deckId_externalId_key'],
    ['flashcard_deck_userId_idx', 'flashcard_deck_userId_clonedFromId_idx'],
    ['follow_followerId_idx', 'follow_followerId_followingId_key'],
    ['follow_followingId_idx', 'follow_followingId_createdAt_idx'],
    ['game_save_userId_idx', 'game_save_userId_gameId_key'],
    ['library_collection_item_collectionId_idx', 'library_collection_item_collectionId_bookSlug_key'],
    ['library_reader_mark_userId_docSlug_idx', 'library_reader_mark_userId_docSlug_clientId_key'],
    ['med_admit_person_event_personHash_idx', 'med_admit_person_event_personHash_schoolId_cycleYear_eventT_key'],
    ['med_school_fact_schoolId_idx', 'med_school_fact_schoolId_program_cycleYear_kind_source_key'],
    ['med_secondary_prompt_schoolId_idx', 'med_secondary_prompt_schoolId_program_key_key'],
    ['med_tracker_cycle_userId_idx', 'med_tracker_cycle_userId_cycleYear_key'],
    ['news_article_slug_idx', 'news_article_slug_key'],
    ['reading_time_day_userId_day_idx', 'reading_time_day_pkey'],
    ['rmhbox_settings_preset_userId_minigameId_idx', 'rmhbox_settings_preset_userId_minigameId_name_key'],
    ['rmhcode_token_token_idx', 'rmhcode_token_token_key'],
    ['rmheet_createdAt_idx', 'rmheet_createdAt_id_idx'],
    ['rmheet_userId_idx', 'rmheet_userId_pinnedAt_idx'],
    ['rmheet_comment_reaction_commentId_idx', 'rmheet_comment_reaction_commentId_userId_emoji_key'],
    ['rmheet_comment_view_commentId_idx', 'rmheet_comment_view_commentId_ipHash_key'],
    ['rmheet_poll_vote_optionId_idx', 'rmheet_poll_vote_optionId_userId_key'],
    ['rmheet_reaction_rmheetId_idx', 'rmheet_reaction_rmheetId_userId_emoji_key'],
    ['rmheet_repost_userId_idx', 'rmheet_repost_userId_createdAt_id_idx'],
    ['rmhstudy_session_userId_idx', 'rmhstudy_session_userId_startedAt_idx'],
    ['rmhtype_match_player_userId_idx', 'rmhtype_match_player_userId_createdAt_idx'],
    ['rsvp_eventId_occurrenceAt_status_idx', 'rsvp_eventId_occurrenceAt_status_waitlistedAt_idx'],
    ['session_userId_idx', 'session_userId_deviceFp_idx'],
    ['slice_note_stat_chartId_chartHash_noteMs_idx', 'slice_note_stat_pkey'],
    ['ss_lobby_member_lobbyId_idx', 'ss_lobby_member_lobbyId_userId_key'],
    ['ss_player_match_matchId_idx', 'ss_player_match_matchId_userId_key'],
    ['user_block_blockerId_idx', 'user_block_blockerId_blockedId_key'],
    ['user_build_slug_idx', 'user_build_slug_key'],
    ['user_mute_muterId_idx', 'user_mute_muterId_mutedId_key'],
    ['vibe_kv_pageId_scope_ownerKey_idx', 'vibe_kv_pageId_scope_ownerKey_key_key'],
    ['vibe_page_slug_idx', 'vibe_page_slug_key']
  ];
  dropped boolean;
BEGIN
  FOR i IN 1 .. array_length(pairs, 1) LOOP
    CONTINUE WHEN to_regclass(format('public.%I', pairs[i][1])) IS NULL;
    dropped := false;

    IF EXISTS (
      SELECT 1 FROM pg_index
      WHERE indexrelid = to_regclass(format('public.%I', pairs[i][2])) AND indisvalid AND indisready
    ) THEN
      FOR attempt IN 1 .. 5 LOOP
        BEGIN
          SET LOCAL lock_timeout = '2s';
          EXECUTE format('DROP INDEX IF EXISTS public.%I', pairs[i][1]);
          dropped := true;
        EXCEPTION WHEN lock_not_available THEN
          NULL;
        END;
        COMMIT;
        EXIT WHEN dropped;
        PERFORM pg_sleep(0.5);
      END LOOP;
    END IF;

    IF NOT dropped THEN
      RAISE WARNING 'redundant index % was left in place (covering index %)', pairs[i][1], pairs[i][2];
    END IF;
  END LOOP;
END $$;
