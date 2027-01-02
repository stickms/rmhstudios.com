// Written by scripts/db/gen-keys.ts (`pnpm db:types`). Do not edit.
/** Each table's unique keys: the name a `where` uses for it, and its fields. */
export interface Uniques {
  account: {
    id: ['id'];
  };
  accountErasureAttempt: {
    id: ['id'];
  };
  achievementRarity: {
    achievementId: ['achievementId'];
  };
  achievementTip: {
    id: ['id'];
  };
  achievementTipVote: {
    tipId_userId: ['tipId', 'userId'];
  };
  achievementTrack: {
    userId_achievementId: ['userId', 'achievementId'];
  };
  activity: {
    id: ['id'];
  };
  adminAuditLog: {
    id: ['id'];
  };
  adventClaim: {
    id: ['id'];
    userId_year_door: ['userId', 'year', 'door'];
  };
  aiPersona: {
    id: ['id'];
  };
  aiPersonaMessage: {
    id: ['id'];
  };
  aiUsage: {
    id: ['id'];
  };
  album: {
    id: ['id'];
    slug: ['slug'];
  };
  albumSlide: {
    id: ['id'];
    albumId_uploadKey: ['albumId', 'uploadKey'];
  };
  altairCoopProfile: {
    id: ['id'];
    userId: ['userId'];
  };
  altairMatch: {
    id: ['id'];
    runId: ['runId'];
  };
  altairMatchPlayer: {
    id: ['id'];
    matchId_userId: ['matchId', 'userId'];
  };
  altairMetaProgress: {
    id: ['id'];
    userId: ['userId'];
  };
  altairPlayer: {
    id: ['id'];
    username: ['username'];
    userId: ['userId'];
  };
  altairSoloRun: {
    id: ['id'];
    openUserId: ['openUserId'];
  };
  apiIdempotencyKey: {
    id: ['id'];
    keyId_idempotency: ['keyId', 'idempotency'];
  };
  apiKeyRefusalDaily: {
    keyId_day: ['keyId', 'day'];
  };
  apiUsageDaily: {
    id: ['id'];
    keyId_day: ['keyId', 'day'];
  };
  appearancePreference: {
    userId: ['userId'];
  };
  arcadeRival: {
    id: ['id'];
    userId_gameId: ['userId', 'gameId'];
  };
  arcadeSeedRun: {
    id: ['id'];
    kind_gameId_seedKey_userId: ['kind', 'gameId', 'seedKey', 'userId'];
  };
  availabilityPoll: {
    id: ['id'];
  };
  availabilityPollInvitee: {
    id: ['id'];
    pollId_userId: ['pollId', 'userId'];
  };
  availabilityPollResponse: {
    id: ['id'];
    pollId_userId: ['pollId', 'userId'];
  };
  awayMessage: {
    id: ['id'];
    userId: ['userId'];
  };
  awayReplySent: {
    awayId_chatId: ['awayId', 'chatId'];
  };
  backfillCheckpoint: {
    name: ['name'];
  };
  bingoSet: {
    id: ['id'];
  };
  bingoSetMember: {
    setId_userId: ['setId', 'userId'];
  };
  blogAnnouncementSeen: {
    userId_postId: ['userId', 'postId'];
  };
  blogComment: {
    id: ['id'];
  };
  blogPost: {
    id: ['id'];
    slug: ['slug'];
  };
  blogPostRevision: {
    id: ['id'];
  };
  botQueuedComment: {
    id: ['id'];
  };
  botQueuedPost: {
    id: ['id'];
  };
  botReaction: {
    id: ['id'];
    botId_kind_refKey: ['botId', 'kind', 'refKey'];
  };
  botWorkerSettings: {
    id: ['id'];
  };
  bracketPick: {
    id: ['id'];
    tournamentId_userId_entrantId: ['tournamentId', 'userId', 'entrantId'];
  };
  buildCategory: {
    id: ['id'];
    name: ['name'];
    slug: ['slug'];
  };
  buildComment: {
    id: ['id'];
  };
  buildGrant: {
    id: ['id'];
    userId_versionId: ['userId', 'versionId'];
  };
  buildIssue: {
    id: ['id'];
  };
  buildIssueVote: {
    issueId_userId: ['issueId', 'userId'];
  };
  buildLike: {
    id: ['id'];
    buildId_userId: ['buildId', 'userId'];
  };
  buildManifestRecord: {
    id: ['id'];
    versionId: ['versionId'];
  };
  buildScreenshot: {
    id: ['id'];
  };
  buildTag: {
    id: ['id'];
    buildId_name: ['buildId', 'name'];
  };
  buildUnlock: {
    id: ['id'];
    userId_buildId: ['userId', 'buildId'];
  };
  buildVersion: {
    id: ['id'];
    buildId_version: ['buildId', 'version'];
  };
  buildView: {
    id: ['id'];
    buildId_userId: ['buildId', 'userId'];
    buildId_ipHash: ['buildId', 'ipHash'];
  };
  bulkOperation: {
    id: ['id'];
  };
  calcGraph: {
    id: ['id'];
  };
  calcNotebook: {
    id: ['id'];
  };
  calendarFeed: {
    id: ['id'];
    userId: ['userId'];
    token: ['token'];
  };
  call: {
    id: ['id'];
  };
  callMute: {
    id: ['id'];
    userId_mutedUserId: ['userId', 'mutedUserId'];
  };
  canvasCooldown: {
    eventId_userId: ['eventId', 'userId'];
  };
  canvasEvent: {
    id: ['id'];
  };
  canvasPlacement: {
    id: ['id'];
  };
  cardBuyOrder: {
    id: ['id'];
  };
  cardDrop: {
    userId_gameId_dropIndex: ['userId', 'gameId', 'dropIndex'];
  };
  cardTrade: {
    id: ['id'];
  };
  cardTradeItem: {
    tradeId_fromGives_gameId_cardIndex_foil: ['tradeId', 'fromGives', 'gameId', 'cardIndex', 'foil'];
  };
  chart: {
    id: ['id'];
    songId_authorId_difficulty_keys_name: ['songId', 'authorId', 'difficulty', 'keys', 'name'];
  };
  chartPack: {
    id: ['id'];
  };
  chartPackItem: {
    packId_songId: ['packId', 'songId'];
  };
  chartReview: {
    chartId_userId: ['chartId', 'userId'];
  };
  chartRevision: {
    id: ['id'];
  };
  chat: {
    id: ['id'];
    dmKey: ['dmKey'];
  };
  chatFolder: {
    id: ['id'];
  };
  chatFolderItem: {
    folderId_scopeKey: ['folderId', 'scopeKey'];
  };
  chatInvite: {
    id: ['id'];
    code: ['code'];
  };
  chatMember: {
    id: ['id'];
    chatId_userId: ['chatId', 'userId'];
  };
  chatMention: {
    messageId_userId: ['messageId', 'userId'];
  };
  chatMessage: {
    id: ['id'];
  };
  chatMessageEdit: {
    id: ['id'];
  };
  chatMessageReaction: {
    id: ['id'];
    messageId_userId_emoji: ['messageId', 'userId', 'emoji'];
  };
  chatPin: {
    id: ['id'];
    scopeKey_messageId: ['scopeKey', 'messageId'];
  };
  chatPollVote: {
    id: ['id'];
    messageId_userId: ['messageId', 'userId'];
  };
  chatRemoval: {
    chatId_userId: ['chatId', 'userId'];
  };
  clientErrorGroup: {
    id: ['id'];
    fingerprint: ['fingerprint'];
  };
  closeFriend: {
    ownerId_memberId: ['ownerId', 'memberId'];
  };
  cloudSave: {
    id: ['id'];
  };
  cloudSaveVersion: {
    id: ['id'];
    saveId_rev: ['saveId', 'rev'];
  };
  cohortRetention: {
    cohortWeek_weeksLater: ['cohortWeek', 'weeksLater'];
  };
  coinAdjustment: {
    id: ['id'];
    transactionId: ['transactionId'];
    reversesId: ['reversesId'];
    reversedById: ['reversedById'];
  };
  coinStake: {
    id: ['id'];
    userId: ['userId'];
  };
  coinTransaction: {
    id: ['id'];
    idempotencyKey: ['idempotencyKey'];
  };
  community: {
    id: ['id'];
    slug: ['slug'];
  };
  communityAnnouncement: {
    id: ['id'];
  };
  communityAutomodRule: {
    id: ['id'];
  };
  communityBan: {
    id: ['id'];
  };
  communityCensus: {
    id: ['id'];
  };
  communityCensusParticipant: {
    censusId_userId: ['censusId', 'userId'];
  };
  communityCensusTally: {
    censusId_questionId_optionId: ['censusId', 'questionId', 'optionId'];
  };
  communityChallenge: {
    id: ['id'];
  };
  communityChallengeEntry: {
    id: ['id'];
    challengeId_userId: ['challengeId', 'userId'];
    postId: ['postId'];
  };
  communityChallengeVote: {
    id: ['id'];
    challengeId_userId: ['challengeId', 'userId'];
  };
  communityContributorScore: {
    communityId_userId: ['communityId', 'userId'];
  };
  communityFlair: {
    id: ['id'];
    communityId_name: ['communityId', 'name'];
  };
  communityGoal: {
    id: ['id'];
  };
  communityGoalPledge: {
    id: ['id'];
  };
  communityHandover: {
    id: ['id'];
  };
  communityInvite: {
    id: ['id'];
    code: ['code'];
  };
  communityJoinRequest: {
    id: ['id'];
    communityId_userId: ['communityId', 'userId'];
  };
  communityMember: {
    id: ['id'];
    communityId_userId: ['communityId', 'userId'];
  };
  communityMemberEvent: {
    id: ['id'];
  };
  communityMemberNote: {
    id: ['id'];
  };
  communityModAction: {
    id: ['id'];
  };
  communityModItem: {
    id: ['id'];
  };
  communityOnboardingAnswer: {
    id: ['id'];
    questionId_userId: ['questionId', 'userId'];
  };
  communityOnboardingQuestion: {
    id: ['id'];
  };
  communityPage: {
    id: ['id'];
    communityId_slug: ['communityId', 'slug'];
  };
  communityPageRevision: {
    id: ['id'];
  };
  communityPinnedPost: {
    communityId_postId: ['communityId', 'postId'];
  };
  communityPostAlertRun: {
    postId: ['postId'];
  };
  communityPostFlair: {
    postId: ['postId'];
  };
  communityRecurringThread: {
    id: ['id'];
  };
  communityRule: {
    id: ['id'];
  };
  communitySister: {
    communityId_relatedCommunityId: ['communityId', 'relatedCommunityId'];
  };
  communityStarPost: {
    postId: ['postId'];
  };
  computeGrant: {
    id: ['id'];
  };
  connectionsGrid: {
    id: ['id'];
    dailyDate: ['dailyDate'];
  };
  connectionsPlay: {
    id: ['id'];
    gridId_userId: ['gridId', 'userId'];
  };
  contentAward: {
    id: ['id'];
  };
  contentRemoval: {
    id: ['id'];
    reportId: ['reportId'];
  };
  contentReport: {
    id: ['id'];
  };
  contextNote: {
    id: ['id'];
    postId_authorId: ['postId', 'authorId'];
  };
  contextNoteRating: {
    id: ['id'];
    noteId_raterId: ['noteId', 'raterId'];
  };
  conversationPref: {
    userId_scopeKey: ['userId', 'scopeKey'];
  };
  creatorMembership: {
    id: ['id'];
    creatorId_supporterId: ['creatorId', 'supporterId'];
  };
  creatorTier: {
    id: ['id'];
  };
  customFeed: {
    id: ['id'];
  };
  customFeedMember: {
    feedId_userId: ['feedId', 'userId'];
  };
  customFeedSubscription: {
    feedId_userId: ['feedId', 'userId'];
  };
  dailyDigestSnapshot: {
    day: ['day'];
  };
  dailyPuzzle: {
    id: ['id'];
    gameMode_dateKey: ['gameMode', 'dateKey'];
  };
  dailyPuzzleReport: {
    id: ['id'];
    userId_gameMode_dateKey: ['userId', 'gameMode', 'dateKey'];
  };
  dailyPuzzleScore: {
    id: ['id'];
    userId_gameMode_dateKey: ['userId', 'gameMode', 'dateKey'];
  };
  dailyWheelSpin: {
    id: ['id'];
    userId_dateKey: ['userId', 'dateKey'];
  };
  dbCensusSnapshot: {
    month: ['month'];
  };
  deadlockBriefing: {
    day: ['day'];
  };
  deadlockBuild: {
    id: ['id'];
    slug: ['slug'];
  };
  deadlockBuildSave: {
    userId_buildId: ['userId', 'buildId'];
  };
  deadlockPlayer: {
    accountId: ['accountId'];
  };
  deadlockPlayerMatch: {
    accountId_matchId: ['accountId', 'matchId'];
  };
  deadlockSettings: {
    id: ['id'];
  };
  deadlockStackMember: {
    accountId: ['accountId'];
  };
  deckEditor: {
    deckId_userId: ['deckId', 'userId'];
  };
  deckFolder: {
    id: ['id'];
  };
  deckRating: {
    deckId_userId: ['deckId', 'userId'];
  };
  deckSuggestion: {
    id: ['id'];
  };
  deepseekBalanceSnapshot: {
    id: ['id'];
    currency_hourBucket_source: ['currency', 'hourBucket', 'source'];
  };
  deletionHold: {
    userId: ['userId'];
  };
  delightSetting: {
    key: ['key'];
  };
  devRecipe: {
    id: ['id'];
  };
  developerApiKey: {
    id: ['id'];
    hashedKey: ['hashedKey'];
  };
  directMessageHide: {
    messageId_userId: ['messageId', 'userId'];
  };
  discordActivityChannel: {
    id: ['id'];
    guildId_activity: ['guildId', 'activity'];
  };
  discordAlexCaretaker: {
    guildId_userId: ['guildId', 'userId'];
  };
  discordAlexChannelMemory: {
    channelId: ['channelId'];
  };
  discordAlexGuild: {
    guildId: ['guildId'];
  };
  discordAlexPet: {
    guildId: ['guildId'];
  };
  discordChatSession: {
    discordUserId: ['discordUserId'];
  };
  discordDailyParticipant: {
    id: ['id'];
    discordId_guildId_dateKey: ['discordId', 'guildId', 'dateKey'];
  };
  discordDailyProgress: {
    id: ['id'];
    discordId_dateKey: ['discordId', 'dateKey'];
  };
  discordVibeLaunch: {
    id: ['id'];
  };
  discordWatchAlert: {
    id: ['id'];
    userId_discordId_kind: ['userId', 'discordId', 'kind'];
  };
  discordWatchDay: {
    discordId_dateKey: ['discordId', 'dateKey'];
  };
  discordWatchLive: {
    discordId: ['discordId'];
  };
  discordWatchMessage: {
    id: ['id'];
    messageId: ['messageId'];
  };
  discordWatchPresenceSession: {
    id: ['id'];
  };
  discordWatchStatusSession: {
    id: ['id'];
  };
  discordWatchSummary: {
    id: ['id'];
    discordId_period_periodKey: ['discordId', 'period', 'periodKey'];
  };
  discordWatchTypingSession: {
    id: ['id'];
  };
  discordWatchVoiceSession: {
    id: ['id'];
  };
  doctrineAccessLog: {
    id: ['id'];
    userId_contentId: ['userId', 'contentId'];
  };
  doctrineDisclosure: {
    id: ['id'];
  };
  doctrineIncident: {
    id: ['id'];
  };
  doctrineIncidentEvent: {
    id: ['id'];
  };
  doctrineIncidentReport: {
    id: ['id'];
  };
  doctrinePuzzle: {
    id: ['id'];
    mode_date: ['mode', 'date'];
  };
  doctrinePuzzleReplay: {
    id: ['id'];
  };
  doctrinePuzzleSubmission: {
    id: ['id'];
    puzzleId_userId: ['puzzleId', 'userId'];
  };
  doctrineReaction: {
    id: ['id'];
    userId_safehouseId: ['userId', 'safehouseId'];
    userId_disclosureId: ['userId', 'disclosureId'];
    userId_incidentId: ['userId', 'incidentId'];
  };
  doctrineRecruitmentCode: {
    id: ['id'];
    code: ['code'];
  };
  doctrineReputation: {
    id: ['id'];
    userId: ['userId'];
  };
  doctrineReputationLedger: {
    id: ['id'];
  };
  doctrineSafehouseContent: {
    id: ['id'];
  };
  doctrineSahurSession: {
    id: ['id'];
    dateKey_timezone: ['dateKey', 'timezone'];
  };
  dreamRiftCoopRun: {
    id: ['id'];
  };
  dreamRiftPlayer: {
    id: ['id'];
    username: ['username'];
    userId: ['userId'];
  };
  dunesdayPlan: {
    id: ['id'];
    feedId: ['feedId'];
  };
  electionLeague: {
    id: ['id'];
    code: ['code'];
  };
  electionLeagueMember: {
    id: ['id'];
    leagueId_userId: ['leagueId', 'userId'];
  };
  electionRoom: {
    id: ['id'];
    code: ['code'];
  };
  eloRating: {
    id: ['id'];
    userId_game: ['userId', 'game'];
  };
  emailCampaign: {
    id: ['id'];
  };
  emailCampaignRecipient: {
    campaignId_userId: ['campaignId', 'userId'];
  };
  emailDelivery: {
    id: ['id'];
    userId_dedupeKey: ['userId', 'dedupeKey'];
  };
  embedding: {
    id: ['id'];
    kind_entityId: ['kind', 'entityId'];
  };
  emojiPack: {
    id: ['id'];
    slug: ['slug'];
  };
  emojiPackItem: {
    id: ['id'];
    packId_name: ['packId', 'name'];
  };
  emojiPackSubscription: {
    packId_userId: ['packId', 'userId'];
  };
  event: {
    id: ['id'];
    pollId: ['pollId'];
    slotKey: ['slotKey'];
  };
  eventCohost: {
    eventId_userId: ['eventId', 'userId'];
  };
  eventOccurrenceOverride: {
    id: ['id'];
    eventId_occurrenceAt: ['eventId', 'occurrenceAt'];
  };
  eventUpdate: {
    id: ['id'];
  };
  exchangeAccount: {
    id: ['id'];
    seasonId_userId: ['seasonId', 'userId'];
  };
  exchangeArchive: {
    dataset_day: ['dataset', 'day'];
  };
  exchangeBotTrader: {
    botId: ['botId'];
  };
  exchangeCandle: {
    symbol_interval_t: ['symbol', 'interval', 't'];
  };
  exchangeFill: {
    id: ['id'];
  };
  exchangeFirmStats: {
    id: ['id'];
  };
  exchangeJournal: {
    seq: ['seq'];
  };
  exchangeNews: {
    id: ['id'];
  };
  exchangeOrder: {
    id: ['id'];
  };
  exchangePosition: {
    accountId_symbol: ['accountId', 'symbol'];
  };
  exchangeSeason: {
    id: ['id'];
  };
  exchangeSnapshot: {
    id: ['id'];
  };
  exchangeTrade: {
    id: ['id'];
  };
  exchangeTradeShare: {
    id: ['id'];
    postId: ['postId'];
  };
  exchangeVolumeDaily: {
    userId_day: ['userId', 'day'];
  };
  experiment: {
    id: ['id'];
    key: ['key'];
  };
  experimentExposure: {
    experimentId_userId: ['experimentId', 'userId'];
  };
  fanoutRun: {
    id: ['id'];
    kind_subjectId: ['kind', 'subjectId'];
  };
  featureFlag: {
    key: ['key'];
  };
  featureRequest: {
    id: ['id'];
  };
  featureRequestVote: {
    requestId_userId: ['requestId', 'userId'];
  };
  featureRestriction: {
    id: ['id'];
  };
  feedAnnouncement: {
    id: ['id'];
  };
  feedAnnouncementPoll: {
    id: ['id'];
    announcementId: ['announcementId'];
  };
  feedAnnouncementPollOption: {
    id: ['id'];
  };
  feedAnnouncementPollVote: {
    id: ['id'];
    optionId_userId: ['optionId', 'userId'];
  };
  feedSignal: {
    userId_kind_targetId: ['userId', 'kind', 'targetId'];
  };
  feedback: {
    id: ['id'];
  };
  flashcard: {
    id: ['id'];
    deckId_externalId: ['deckId', 'externalId'];
  };
  flashcardDeck: {
    id: ['id'];
  };
  flashcardReminder: {
    userId: ['userId'];
  };
  flashcardReview: {
    id: ['id'];
    userId_cardId: ['userId', 'cardId'];
  };
  flashcardReviewLog: {
    id: ['id'];
  };
  flashcardTestResult: {
    id: ['id'];
  };
  follow: {
    id: ['id'];
    followerId_followingId: ['followerId', 'followingId'];
  };
  followEvent: {
    id: ['id'];
  };
  fortuneCookie: {
    id: ['id'];
    runDate: ['runDate'];
  };
  friendlyChallenge: {
    id: ['id'];
  };
  gabrielsHornPlayer: {
    id: ['id'];
    username: ['username'];
    userId: ['userId'];
  };
  gabrielsHornTableRead: {
    id: ['id'];
    userId: ['userId'];
  };
  gameAssistPreference: {
    userId: ['userId'];
  };
  gameBadge: {
    userId_gameId_foil: ['userId', 'gameId', 'foil'];
  };
  gameCollectionItem: {
    userId_collection_gameId: ['userId', 'collection', 'gameId'];
  };
  gameFollow: {
    userId_gameId: ['userId', 'gameId'];
  };
  gameGuide: {
    id: ['id'];
  };
  gameGuideRevision: {
    id: ['id'];
  };
  gameJam: {
    id: ['id'];
    slug: ['slug'];
  };
  gameJamEntry: {
    id: ['id'];
    jamId_userId: ['jamId', 'userId'];
    jamId_buildId: ['jamId', 'buildId'];
  };
  gameJamFeedback: {
    id: ['id'];
    ratingId: ['ratingId'];
  };
  gameJamRating: {
    id: ['id'];
    entryId_raterId: ['entryId', 'raterId'];
  };
  gameJamTeamMember: {
    entryId_userId: ['entryId', 'userId'];
  };
  gameJamThemeCandidate: {
    id: ['id'];
    jamId_position: ['jamId', 'position'];
  };
  gameJamThemeSuggestion: {
    id: ['id'];
    jamId_userId_text: ['jamId', 'userId', 'text'];
  };
  gameJamThemeVote: {
    candidateId_userId: ['candidateId', 'userId'];
  };
  gamePatchNote: {
    id: ['id'];
    gameId_version: ['gameId', 'version'];
  };
  gamePersonalBest: {
    id: ['id'];
    userId_gameId_score: ['userId', 'gameId', 'score'];
  };
  gamePlayDay: {
    day_version_preset: ['day', 'version', 'preset'];
  };
  gamePlayStatus: {
    id: ['id'];
    userId_gameId: ['userId', 'gameId'];
  };
  gamePlayStep: {
    day_version_step_bucket: ['day', 'version', 'step', 'bucket'];
  };
  gamePlaytime: {
    userId_gameId: ['userId', 'gameId'];
  };
  gamePlaytimeDay: {
    userId_gameId_day: ['userId', 'gameId', 'day'];
  };
  gameProfileShowcase: {
    userId: ['userId'];
  };
  gameReplay: {
    id: ['id'];
  };
  gameReportGroup: {
    id: ['id'];
    fingerprint: ['fingerprint'];
  };
  gameReview: {
    id: ['id'];
    userId_gameId: ['userId', 'gameId'];
  };
  gameReviewVote: {
    reviewId_userId: ['reviewId', 'userId'];
  };
  gameSave: {
    id: ['id'];
    userId_gameId: ['userId', 'gameId'];
  };
  gameSaveSnapshot: {
    id: ['id'];
  };
  gameStat: {
    id: ['id'];
    gameId_userId: ['gameId', 'userId'];
  };
  gameThread: {
    id: ['id'];
  };
  gameThreadPost: {
    id: ['id'];
  };
  gemEntry: {
    id: ['id'];
  };
  giftExchange: {
    id: ['id'];
  };
  giftExchangeMember: {
    id: ['id'];
    exchangeId_userId: ['exchangeId', 'userId'];
  };
  giftMembership: {
    id: ['id'];
  };
  globeSetPlayer: {
    id: ['id'];
    userId: ['userId'];
  };
  glossaryTerm: {
    id: ['id'];
    termKey: ['termKey'];
  };
  groupCall: {
    id: ['id'];
  };
  groupCallMessage: {
    id: ['id'];
  };
  groupCallParticipant: {
    id: ['id'];
    callId_userId: ['callId', 'userId'];
  };
  guestbookEntry: {
    id: ['id'];
  };
  handleChange: {
    id: ['id'];
  };
  harbour: {
    id: ['id'];
    code: ['code'];
  };
  harbourRoute: {
    aId_bId: ['aId', 'bId'];
  };
  harbourVoyage: {
    id: ['id'];
  };
  hashtag: {
    id: ['id'];
    tag: ['tag'];
  };
  heldNotification: {
    id: ['id'];
  };
  highlightCardLink: {
    id: ['id'];
    cardId: ['cardId'];
  };
  historyEntry: {
    id: ['id'];
    userId_entityType_entityId: ['userId', 'entityType', 'entityId'];
  };
  homeFavorite: {
    id: ['id'];
    userId_listingId: ['userId', 'listingId'];
  };
  homeListing: {
    id: ['id'];
  };
  homeListingPriceChange: {
    id: ['id'];
  };
  homeRoommateProfile: {
    userId: ['userId'];
  };
  homeWatch: {
    id: ['id'];
  };
  hostedWorld: {
    id: ['id'];
    code: ['code'];
  };
  hostedWorldMember: {
    worldId_userId: ['worldId', 'userId'];
  };
  hostedWorldSave: {
    id: ['id'];
  };
  hunt: {
    id: ['id'];
  };
  huntClue: {
    id: ['id'];
    huntId_position: ['huntId', 'position'];
  };
  huntProgress: {
    id: ['id'];
    huntId_userId: ['huntId', 'userId'];
  };
  imageGenBudget: {
    day: ['day'];
  };
  jwks: {
    id: ['id'];
  };
  kaikaiDebtEntry: {
    id: ['id'];
  };
  keyboardPreference: {
    userId: ['userId'];
  };
  keywordAlertHit: {
    userId_rmheetId: ['userId', 'rmheetId'];
  };
  kudos: {
    id: ['id'];
  };
  ladderAiTask: {
    id: ['id'];
    dedupeKey: ['dedupeKey'];
  };
  ladderAlert: {
    id: ['id'];
    userId_jobId_type: ['userId', 'jobId', 'type'];
  };
  ladderAlertDelivery: {
    id: ['id'];
    alertId_channel: ['alertId', 'channel'];
  };
  ladderAlertEvent: {
    id: ['id'];
    userId_type_fingerprint: ['userId', 'type', 'fingerprint'];
  };
  ladderAnswerBank: {
    userId: ['userId'];
  };
  ladderApplication: {
    id: ['id'];
    userId_jobId: ['userId', 'jobId'];
  };
  ladderApplicationEvent: {
    id: ['id'];
  };
  ladderCompany: {
    id: ['id'];
    normalizedName: ['normalizedName'];
  };
  ladderInterviewReport: {
    id: ['id'];
  };
  ladderJob: {
    id: ['id'];
    sourceId_externalId: ['sourceId', 'externalId'];
  };
  ladderJobAction: {
    id: ['id'];
    userId_jobId: ['userId', 'jobId'];
  };
  ladderJobMatch: {
    id: ['id'];
    resumeVersionId_jobId: ['resumeVersionId', 'jobId'];
  };
  ladderJobProfile: {
    id: ['id'];
    jobId: ['jobId'];
  };
  ladderKeyword: {
    id: ['id'];
    userId_keyword_type: ['userId', 'keyword', 'type'];
  };
  ladderOffer: {
    id: ['id'];
    applicationId: ['applicationId'];
  };
  ladderProductEvent: {
    id: ['id'];
  };
  ladderReferralOffer: {
    id: ['id'];
  };
  ladderReferralRequest: {
    id: ['id'];
    offerId_applicantId: ['offerId', 'applicantId'];
  };
  ladderRelevanceRule: {
    id: ['id'];
    key: ['key'];
  };
  ladderResume: {
    id: ['id'];
    activeVersionId: ['activeVersionId'];
  };
  ladderResumeReview: {
    id: ['id'];
  };
  ladderResumeVersion: {
    id: ['id'];
    resumeId_versionNumber: ['resumeId', 'versionNumber'];
  };
  ladderReviewTask: {
    id: ['id'];
  };
  ladderSavedSearch: {
    id: ['id'];
  };
  ladderScrapeRun: {
    id: ['id'];
  };
  ladderSource: {
    id: ['id'];
    companyId_platform_slug: ['companyId', 'platform', 'slug'];
  };
  ladderSourceError: {
    id: ['id'];
  };
  ladderUserPrefs: {
    id: ['id'];
    userId: ['userId'];
  };
  ladderVerification: {
    id: ['id'];
  };
  ladderWatchlistEntry: {
    id: ['id'];
    userId_companyId: ['userId', 'companyId'];
  };
  ladderWorkerLease: {
    name: ['name'];
  };
  laundryPlayer: {
    id: ['id'];
    username: ['username'];
    userId: ['userId'];
  };
  layoutPreference: {
    userId: ['userId'];
  };
  libraryCollection: {
    id: ['id'];
    slug: ['slug'];
  };
  libraryCollectionItem: {
    id: ['id'];
    collectionId_bookSlug: ['collectionId', 'bookSlug'];
  };
  libraryDocument: {
    id: ['id'];
    slug: ['slug'];
    originFilename: ['originFilename'];
  };
  libraryQuotaRequest: {
    id: ['id'];
  };
  libraryReaderMark: {
    id: ['id'];
    userId_docSlug_clientId: ['userId', 'docSlug', 'clientId'];
  };
  lightsOutBoard: {
    id: ['id'];
  };
  lightsOutBoardPlay: {
    id: ['id'];
    boardId_userId: ['boardId', 'userId'];
  };
  linkCheck: {
    urlKey: ['urlKey'];
  };
  linkDomainRule: {
    domain: ['domain'];
  };
  listLeave: {
    feedId_userId: ['feedId', 'userId'];
  };
  listing: {
    id: ['id'];
    inventoryId: ['inventoryId'];
  };
  listingPurchase: {
    id: ['id'];
    listingId_buyerId: ['listingId', 'buyerId'];
  };
  loadoutPreset: {
    id: ['id'];
    userId_name: ['userId', 'name'];
  };
  marathonList: {
    id: ['id'];
    shareId: ['shareId'];
  };
  medAdmitCycleTotal: {
    id: ['id'];
    schoolId_cycleYear: ['schoolId', 'cycleYear'];
  };
  medAdmitForumThread: {
    id: ['id'];
    schoolId_cycleYear: ['schoolId', 'cycleYear'];
  };
  medAdmitMember: {
    memberHash: ['memberHash'];
  };
  medAdmitPersonEvent: {
    id: ['id'];
    personHash_schoolId_cycleYear_eventType: ['personHash', 'schoolId', 'cycleYear', 'eventType'];
  };
  medAdmitPersonProfile: {
    personHash: ['personHash'];
  };
  medApplicantActivity: {
    id: ['id'];
  };
  medApplicantHours: {
    id: ['id'];
    profileId_category: ['profileId', 'category'];
  };
  medApplicantProfile: {
    userId: ['userId'];
  };
  medCycle: {
    cycleYear: ['cycleYear'];
  };
  medCycleCount: {
    id: ['id'];
    schoolId_program_cycleYear_date_eventType_source: ['schoolId', 'program', 'cycleYear', 'date', 'eventType', 'source'];
  };
  medCycleEvent: {
    id: ['id'];
    dedupeHash: ['dedupeHash'];
  };
  medForecast: {
    id: ['id'];
    schoolId_program_cycleYear_eventType_source: ['schoolId', 'program', 'cycleYear', 'eventType', 'source'];
  };
  medInterviewProfile: {
    id: ['id'];
    schoolId_source: ['schoolId', 'source'];
  };
  medInterviewQuestion: {
    id: ['id'];
    dedupeHash: ['dedupeHash'];
  };
  medMcatAttempt: {
    id: ['id'];
  };
  medQaLimitRequest: {
    id: ['id'];
  };
  medRequestBudget: {
    key_day: ['key', 'day'];
  };
  medSchool: {
    id: ['id'];
    slug: ['slug'];
  };
  medSchoolAdmissionsPolicy: {
    id: ['id'];
    schoolId_program: ['schoolId', 'program'];
  };
  medSchoolAlias: {
    id: ['id'];
    source_sourceKey: ['source', 'sourceKey'];
  };
  medSchoolAliasMiss: {
    id: ['id'];
    source_sourceKey: ['source', 'sourceKey'];
  };
  medSchoolFact: {
    id: ['id'];
    schoolId_program_cycleYear_kind_source: ['schoolId', 'program', 'cycleYear', 'kind', 'source'];
  };
  medSchoolList: {
    id: ['id'];
  };
  medSchoolListItem: {
    id: ['id'];
    listId_schoolId_program: ['listId', 'schoolId', 'program'];
  };
  medSchoolStats: {
    id: ['id'];
    schoolId_program_cycleYear_source_residence: ['schoolId', 'program', 'cycleYear', 'source', 'residence'];
  };
  medSdnThread: {
    threadId: ['threadId'];
  };
  medSecondaryCheck: {
    id: ['id'];
    schoolId_source: ['schoolId', 'source'];
  };
  medSecondaryObservation: {
    id: ['id'];
    promptId_cycleYear_source: ['promptId', 'cycleYear', 'source'];
  };
  medSecondaryPrompt: {
    id: ['id'];
    schoolId_program_key: ['schoolId', 'program', 'key'];
  };
  medSecondaryTurnaround: {
    id: ['id'];
    schoolId_program: ['schoolId', 'program'];
  };
  medSourceRun: {
    id: ['id'];
  };
  medTrackerApplication: {
    id: ['id'];
    cycleId_schoolId_program: ['cycleId', 'schoolId', 'program'];
  };
  medTrackerCycle: {
    id: ['id'];
    userId_cycleYear: ['userId', 'cycleYear'];
  };
  medTrackerMilestone: {
    id: ['id'];
    applicationId_type: ['applicationId', 'type'];
  };
  medUserPrefs: {
    userId: ['userId'];
  };
  medWaitCurve: {
    id: ['id'];
    schoolId_program: ['schoolId', 'program'];
  };
  media: {
    id: ['id'];
  };
  memberMemory: {
    id: ['id'];
    userId_key: ['userId', 'key'];
  };
  memoriesOptIn: {
    userId: ['userId'];
  };
  messageRequest: {
    id: ['id'];
    chatId: ['chatId'];
  };
  modMacro: {
    id: ['id'];
  };
  moderationSweep: {
    id: ['id'];
  };
  moderationSweepItem: {
    sweepId_entityType_entityId: ['sweepId', 'entityType', 'entityId'];
  };
  moderatorNote: {
    id: ['id'];
  };
  musicFolder: {
    id: ['id'];
  };
  musicFolderSong: {
    folderId_songId: ['folderId', 'songId'];
  };
  musicLearnCard: {
    id: ['id'];
    userId_cardId: ['userId', 'cardId'];
  };
  musicLearnLessonProgress: {
    id: ['id'];
    userId_lessonId: ['userId', 'lessonId'];
  };
  musicLearnProfile: {
    id: ['id'];
    userId: ['userId'];
  };
  musicPracticeEntry: {
    id: ['id'];
  };
  musicShare: {
    id: ['id'];
    token: ['token'];
  };
  musicSocial: {
    userId: ['userId'];
  };
  musicSong: {
    id: ['id'];
  };
  musicSongBest: {
    id: ['id'];
    userId_songId_mode: ['userId', 'songId', 'mode'];
  };
  musicSprintBest: {
    id: ['id'];
    userId_level: ['userId', 'level'];
  };
  musicSprintDaily: {
    id: ['id'];
    userId_date: ['userId', 'date'];
  };
  ndwLivery: {
    userId: ['userId'];
  };
  neonDriftwayPlayer: {
    id: ['id'];
    username: ['username'];
    userId: ['userId'];
  };
  newsArticle: {
    id: ['id'];
    slug: ['slug'];
    postId: ['postId'];
  };
  newsStory: {
    id: ['id'];
    slug: ['slug'];
  };
  newsStoryArticle: {
    id: ['id'];
    articleSlug: ['articleSlug'];
  };
  newsStoryFollow: {
    storyId_userId: ['storyId', 'userId'];
  };
  nightrailPlayer: {
    id: ['id'];
    username: ['username'];
    userId: ['userId'];
  };
  nightrailTrick: {
    id: ['id'];
    week_authorId: ['week', 'authorId'];
  };
  nightrailTrickVote: {
    trickId_userId: ['trickId', 'userId'];
    week_userId: ['week', 'userId'];
  };
  notification: {
    id: ['id'];
  };
  notificationPreference: {
    userId: ['userId'];
  };
  oauthAccessToken: {
    id: ['id'];
    token: ['token'];
  };
  oauthClient: {
    id: ['id'];
    clientId: ['clientId'];
  };
  oauthClientAssertion: {
    id: ['id'];
  };
  oauthClientResource: {
    id: ['id'];
    clientId_resourceId: ['clientId', 'resourceId'];
  };
  oauthConsent: {
    id: ['id'];
  };
  oauthRefreshToken: {
    id: ['id'];
    token: ['token'];
  };
  oauthResource: {
    id: ['id'];
    identifier: ['identifier'];
  };
  officeHoursConfig: {
    id: ['id'];
    userId: ['userId'];
  };
  officeHoursWindow: {
    id: ['id'];
  };
  opsAlarmOverride: {
    key: ['key'];
  };
  opsDeployEvent: {
    id: ['id'];
  };
  opsMetricMinute: {
    id: ['id'];
    metric_dim_at: ['metric', 'dim', 'at'];
  };
  outboxEvent: {
    id: ['id'];
  };
  pageSpeedDay: {
    day_route_device_metric_bucket: ['day', 'route', 'device', 'metric', 'bucket'];
  };
  passkey: {
    id: ['id'];
  };
  photoNomination: {
    id: ['id'];
    userId_dayKey: ['userId', 'dayKey'];
  };
  photoVote: {
    id: ['id'];
    userId_dayKey: ['userId', 'dayKey'];
  };
  pileOnGuard: {
    postId: ['postId'];
  };
  player: {
    id: ['id'];
    username: ['username'];
    userId: ['userId'];
  };
  playlist: {
    id: ['id'];
  };
  playlistCollaborator: {
    id: ['id'];
    playlistId_userId: ['playlistId', 'userId'];
  };
  playlistItem: {
    id: ['id'];
  };
  pool: {
    id: ['id'];
  };
  poolContribution: {
    id: ['id'];
  };
  postAutoDelete: {
    userId: ['userId'];
  };
  postCodeEmbed: {
    postId: ['postId'];
  };
  postHashtag: {
    id: ['id'];
    hashtagId_rmheetId: ['hashtagId', 'rmheetId'];
  };
  postLifecycle: {
    postId: ['postId'];
  };
  postSeries: {
    id: ['id'];
  };
  postSeriesFollow: {
    seriesId_userId: ['seriesId', 'userId'];
  };
  postSeriesItem: {
    postId: ['postId'];
  };
  postUnlock: {
    id: ['id'];
    userId_rmheetId: ['userId', 'rmheetId'];
  };
  postVibeEmbed: {
    postId: ['postId'];
  };
  prediction: {
    id: ['id'];
  };
  predictionComment: {
    id: ['id'];
  };
  predictionPosition: {
    id: ['id'];
    predictionId_userId: ['predictionId', 'userId'];
  };
  predictionSeason: {
    id: ['id'];
  };
  predictionSeasonMarket: {
    seasonId_predictionId: ['seasonId', 'predictionId'];
  };
  profileLayout: {
    userId: ['userId'];
  };
  profileLink: {
    id: ['id'];
  };
  profilePlus: {
    userId: ['userId'];
  };
  profileStamp: {
    userId_stampId: ['userId', 'stampId'];
  };
  profileVisitDay: {
    profileId_day_visitor: ['profileId', 'day', 'visitor'];
  };
  promoClaim: {
    id: ['id'];
    userId_promo: ['userId', 'promo'];
  };
  pushSubscription: {
    id: ['id'];
    endpoint: ['endpoint'];
  };
  qotdAnswer: {
    postId: ['postId'];
  };
  qotdPrompt: {
    id: ['id'];
    dayKey: ['dayKey'];
  };
  qotdThread: {
    dayKey: ['dayKey'];
    postId: ['postId'];
  };
  rMHark: {
    id: ['id'];
  };
  rMHarkComment: {
    id: ['id'];
  };
  rMHarkCommentLike: {
    id: ['id'];
    commentId_userId: ['commentId', 'userId'];
  };
  rMHarkCommentReaction: {
    id: ['id'];
    commentId_userId_emoji: ['commentId', 'userId', 'emoji'];
  };
  rMHarkCommentRepost: {
    id: ['id'];
    commentId_userId: ['commentId', 'userId'];
  };
  rMHarkCommentView: {
    id: ['id'];
    commentId_userId: ['commentId', 'userId'];
    commentId_ipHash: ['commentId', 'ipHash'];
  };
  rMHarkEdit: {
    id: ['id'];
  };
  rMHarkLike: {
    id: ['id'];
    rmheetId_userId: ['rmheetId', 'userId'];
  };
  rMHarkPoll: {
    id: ['id'];
    rmheetId: ['rmheetId'];
  };
  rMHarkPollOption: {
    id: ['id'];
  };
  rMHarkPollVote: {
    id: ['id'];
    optionId_userId: ['optionId', 'userId'];
  };
  rMHarkReaction: {
    id: ['id'];
    rmheetId_userId_emoji: ['rmheetId', 'userId', 'emoji'];
  };
  rMHarkRepost: {
    id: ['id'];
    rmheetId_userId: ['rmheetId', 'userId'];
  };
  rMHarkTakeVote: {
    id: ['id'];
    rmheetId_userId: ['rmheetId', 'userId'];
  };
  rMHboxMatch: {
    id: ['id'];
  };
  rMHboxMatchPlayer: {
    id: ['id'];
    matchId_userId: ['matchId', 'userId'];
  };
  rMHboxProfile: {
    id: ['id'];
    userId: ['userId'];
  };
  rankedChallenge: {
    id: ['id'];
  };
  rankedSeasonRating: {
    id: ['id'];
    userId_game_season: ['userId', 'game', 'season'];
  };
  readAlong: {
    id: ['id'];
  };
  readAlongPart: {
    id: ['id'];
    readAlongId_position: ['readAlongId', 'position'];
  };
  readAlongReader: {
    readAlongId_userId: ['readAlongId', 'userId'];
  };
  readingFanoutCursor: {
    name: ['name'];
  };
  readingGoal: {
    id: ['id'];
    userId_year: ['userId', 'year'];
  };
  readingHighlight: {
    id: ['id'];
  };
  readingHighlightPassage: {
    highlightId_statId: ['highlightId', 'statId'];
  };
  readingPassageStat: {
    id: ['id'];
    docKind_docKey_unit_passage: ['docKind', 'docKey', 'unit', 'passage'];
  };
  readingPrefs: {
    userId: ['userId'];
  };
  readingShelfEntry: {
    id: ['id'];
    userId_docSlug: ['userId', 'docSlug'];
  };
  readingSubscription: {
    id: ['id'];
    userId_kind_target: ['userId', 'kind', 'target'];
  };
  readingTimeDay: {
    userId_day_docKind_docKey: ['userId', 'day', 'docKind', 'docKey'];
  };
  rebarReservation: {
    id: ['id'];
  };
  recoveryCode: {
    id: ['id'];
  };
  recoveryRequest: {
    id: ['id'];
  };
  redemptionRequest: {
    id: ['id'];
  };
  referral: {
    id: ['id'];
    refereeId: ['refereeId'];
  };
  releaseNote: {
    id: ['id'];
    commitSha: ['commitSha'];
  };
  reminder: {
    id: ['id'];
    userId_kind_targetId: ['userId', 'kind', 'targetId'];
  };
  remixEdge: {
    id: ['id'];
    kind_derivedId: ['kind', 'derivedId'];
  };
  repostMute: {
    id: ['id'];
    userId_targetId: ['userId', 'targetId'];
  };
  researchAuthorMetric: {
    authorId: ['authorId'];
  };
  researchHighlight: {
    id: ['id'];
  };
  researchSavedWork: {
    id: ['id'];
    userId_workId: ['userId', 'workId'];
  };
  researchWatch: {
    id: ['id'];
    userId_picks: ['userId', 'picks'];
  };
  ride: {
    id: ['id'];
  };
  rideMessage: {
    id: ['id'];
  };
  rideSavedPlace: {
    id: ['id'];
  };
  rideshareDriver: {
    id: ['id'];
    userId: ['userId'];
  };
  rmhCharacter: {
    id: ['id'];
  };
  rmhCharacterParty: {
    id: ['id'];
    inviteCode: ['inviteCode'];
  };
  rmhCharacterPartyMember: {
    partyId_userId: ['partyId', 'userId'];
  };
  rmhCharacterPartyRoll: {
    id: ['id'];
  };
  rmhCodeToken: {
    id: ['id'];
    token: ['token'];
  };
  rmhStudyProfile: {
    id: ['id'];
    userId: ['userId'];
  };
  rmhStudySession: {
    id: ['id'];
  };
  rmhTubeChatMessage: {
    id: ['id'];
  };
  rmhTubeCommentaryTrack: {
    id: ['id'];
  };
  rmhTubeHeatBucket: {
    mediaUrl_bucket: ['mediaUrl', 'bucket'];
  };
  rmhTubeQueueItem: {
    id: ['id'];
  };
  rmhTubeRoom: {
    id: ['id'];
  };
  rmhTubeRoomMember: {
    id: ['id'];
    roomId_userId: ['roomId', 'userId'];
  };
  rmhTubeRoomRsvp: {
    roomId_userId: ['roomId', 'userId'];
  };
  rmhTubeSubscription: {
    id: ['id'];
    subscriberId_channelId: ['subscriberId', 'channelId'];
  };
  rmhTubeSubtitle: {
    id: ['id'];
    queueItemId_label: ['queueItemId', 'label'];
  };
  rmhTubeTimedComment: {
    id: ['id'];
  };
  rmhTubeUserStats: {
    userId: ['userId'];
  };
  rmhTubeWatchDay: {
    userId_day: ['userId', 'day'];
  };
  rmhTubeWatchLater: {
    id: ['id'];
    userId_url: ['userId', 'url'];
  };
  rmhTypeChallenge: {
    id: ['id'];
  };
  rmhTypeChallengeOptOut: {
    userId: ['userId'];
  };
  rmhTypeDailyEntry: {
    id: ['id'];
    userId_day: ['userId', 'day'];
  };
  rmhTypeGhost: {
    userId_passageId: ['userId', 'passageId'];
  };
  rmhTypeKeyStat: {
    userId_key_layout: ['userId', 'key', 'layout'];
  };
  rmhTypeLessonProgress: {
    userId_lessonId: ['userId', 'lessonId'];
  };
  rmhTypeMatch: {
    id: ['id'];
  };
  rmhTypeMatchPlayer: {
    id: ['id'];
    matchId_userId: ['matchId', 'userId'];
  };
  rmhTypeProfile: {
    id: ['id'];
    userId_difficulty: ['userId', 'difficulty'];
  };
  rmhTypeText: {
    id: ['id'];
  };
  rmhTypeTextRun: {
    id: ['id'];
  };
  rmhboxPack: {
    id: ['id'];
    code: ['code'];
  };
  rmhboxPackReport: {
    id: ['id'];
    packId_reporterId: ['packId', 'reporterId'];
  };
  rmhboxSettingsPreset: {
    id: ['id'];
    userId_minigameId_name: ['userId', 'minigameId', 'name'];
  };
  routeViewDay: {
    route_day: ['route', 'day'];
  };
  rsvp: {
    id: ['id'];
    eventId_userId_occurrenceAt: ['eventId', 'userId', 'occurrenceAt'];
  };
  sSLobby: {
    id: ['id'];
    code: ['code'];
  };
  sSLobbyMember: {
    id: ['id'];
    lobbyId_userId: ['lobbyId', 'userId'];
  };
  sSMatch: {
    id: ['id'];
  };
  sSPlayerMatch: {
    id: ['id'];
    matchId_userId: ['matchId', 'userId'];
  };
  saveFolder: {
    id: ['id'];
  };
  savedItem: {
    id: ['id'];
    userId_entityType_entityId: ['userId', 'entityType', 'entityId'];
  };
  savedReply: {
    id: ['id'];
  };
  savingsGoal: {
    id: ['id'];
  };
  scheduledChatMessage: {
    id: ['id'];
  };
  scheduledGift: {
    id: ['id'];
  };
  scheduledPost: {
    id: ['id'];
  };
  securityEvent: {
    id: ['id'];
  };
  securityReport: {
    id: ['id'];
  };
  seenLinkDomain: {
    domain: ['domain'];
  };
  session: {
    id: ['id'];
    token: ['token'];
  };
  sharedMoment: {
    id: ['id'];
  };
  signalForgePlayer: {
    id: ['id'];
    username: ['username'];
    userId: ['userId'];
  };
  siteEra: {
    id: ['id'];
  };
  siteIdempotencyKey: {
    id: ['id'];
    userId_idempotency: ['userId', 'idempotency'];
  };
  skillEndorsement: {
    endorserId_targetId_skill: ['endorserId', 'targetId', 'skill'];
  };
  sliceDailyEntry: {
    id: ['id'];
    dayKey_userId: ['dayKey', 'userId'];
  };
  sliceNoteStat: {
    chartId_chartHash_noteMs: ['chartId', 'chartHash', 'noteMs'];
  };
  sliceRun: {
    id: ['id'];
  };
  sliceSetlist: {
    id: ['id'];
  };
  song: {
    id: ['id'];
    uploadedBy_contentHash: ['uploadedBy', 'contentHash'];
  };
  songComment: {
    id: ['id'];
  };
  songLeaderboard: {
    id: ['id'];
    songId_difficulty_modPool_userId: ['songId', 'difficulty', 'modPool', 'userId'];
  };
  songLike: {
    id: ['id'];
    songId_userId: ['songId', 'userId'];
  };
  songPlay: {
    id: ['id'];
    songId_userId: ['songId', 'userId'];
  };
  speedrunCategory: {
    id: ['id'];
    game_slug_version: ['game', 'slug', 'version'];
  };
  speedrunEntry: {
    id: ['id'];
    replayId: ['replayId'];
  };
  stamp: {
    id: ['id'];
  };
  streak: {
    userId_kind: ['userId', 'kind'];
  };
  studioChallenge: {
    id: ['id'];
  };
  studioChallengeEntry: {
    id: ['id'];
    challengeId_userId: ['challengeId', 'userId'];
  };
  studioChallengeVote: {
    challengeId_voterId: ['challengeId', 'voterId'];
  };
  studioProject: {
    id: ['id'];
  };
  studioProjectRevision: {
    id: ['id'];
    projectId_revision: ['projectId', 'revision'];
  };
  studioProjectShare: {
    id: ['id'];
    token: ['token'];
  };
  studioProjectShareOpen: {
    shareId_userId: ['shareId', 'userId'];
  };
  studyBuddyMatch: {
    id: ['id'];
    roomCode: ['roomCode'];
  };
  studyBuddyRequest: {
    id: ['id'];
  };
  studyPlan: {
    id: ['id'];
  };
  subscription: {
    id: ['id'];
  };
  synapseStormPlayer: {
    id: ['id'];
    userId: ['userId'];
  };
  syncTombstone: {
    id: ['id'];
  };
  targetedNotice: {
    id: ['id'];
  };
  targetedNoticeDismissal: {
    noticeId_userId: ['noticeId', 'userId'];
  };
  templeOfJoySave: {
    id: ['id'];
    userId: ['userId'];
  };
  tf2Hud: {
    id: ['id'];
    slug: ['slug'];
  };
  tf2HudBlob: {
    sha1: ['sha1'];
  };
  tf2HudLike: {
    userId_hudId: ['userId', 'hudId'];
  };
  tf2HudShare: {
    id: ['id'];
    token: ['token'];
  };
  tf2HudUserBlob: {
    userId_sha1: ['userId', 'sha1'];
  };
  tf2HudVersion: {
    id: ['id'];
    hudId_number: ['hudId', 'number'];
  };
  tf2Loadout: {
    id: ['id'];
    slug: ['slug'];
  };
  tf2LoadoutCatalog: {
    id: ['id'];
  };
  tf2LoadoutLike: {
    userId_loadoutId: ['userId', 'loadoutId'];
  };
  tournament: {
    id: ['id'];
  };
  tournamentEntrant: {
    id: ['id'];
    tournamentId_userId: ['tournamentId', 'userId'];
  };
  tournamentMatch: {
    id: ['id'];
    tournamentId_round_slot: ['tournamentId', 'round', 'slot'];
  };
  tournamentPayout: {
    id: ['id'];
    tournamentId_userId: ['tournamentId', 'userId'];
  };
  translationSuggestion: {
    id: ['id'];
    userId_locale_ns_key: ['userId', 'locale', 'ns', 'key'];
  };
  translationVote: {
    id: ['id'];
    suggestionId_userId: ['suggestionId', 'userId'];
  };
  trustedContact: {
    id: ['id'];
    userId_contactId: ['userId', 'contactId'];
  };
  twoFactor: {
    id: ['id'];
    userId: ['userId'];
  };
  user: {
    id: ['id'];
    username: ['username'];
    handle: ['handle'];
    email: ['email'];
    referralCode: ['referralCode'];
  };
  userAchievement: {
    id: ['id'];
    userId_achievementId: ['userId', 'achievementId'];
  };
  userBirthday: {
    userId: ['userId'];
  };
  userBlock: {
    id: ['id'];
    blockerId_blockedId: ['blockerId', 'blockedId'];
  };
  userBuild: {
    id: ['id'];
    slug: ['slug'];
  };
  userCard: {
    userId_gameId_cardIndex_foil: ['userId', 'gameId', 'cardIndex', 'foil'];
  };
  userGems: {
    userId: ['userId'];
  };
  userInventory: {
    id: ['id'];
    userId_itemId: ['userId', 'itemId'];
  };
  userMute: {
    id: ['id'];
    muterId_mutedId: ['muterId', 'mutedId'];
  };
  userPlayLimits: {
    userId: ['userId'];
  };
  userProfile: {
    id: ['id'];
    userId: ['userId'];
  };
  userQuest: {
    id: ['id'];
    userId_questId_periodKey: ['userId', 'questId', 'periodKey'];
  };
  userSeasonProgress: {
    id: ['id'];
    userId_seasonId: ['userId', 'seasonId'];
  };
  userStrike: {
    id: ['id'];
  };
  userTheme: {
    id: ['id'];
  };
  vegaPlayer: {
    id: ['id'];
    username: ['username'];
    userId: ['userId'];
  };
  velumContract: {
    id: ['id'];
    pickupX_pickupZ_dropX_dropZ: ['pickupX', 'pickupZ', 'dropX', 'dropZ'];
  };
  verification: {
    id: ['id'];
  };
  versecraftGenChapter: {
    id: ['id'];
    seed_index_choicePathHash: ['seed', 'index', 'choicePathHash'];
  };
  versecraftProgress: {
    id: ['id'];
    userId: ['userId'];
  };
  versecraftSave: {
    id: ['id'];
    userId: ['userId'];
  };
  versecraftSeedListing: {
    id: ['id'];
    seed: ['seed'];
  };
  versecraftSeedRating: {
    listingId_userId: ['listingId', 'userId'];
  };
  versecraftWorld: {
    id: ['id'];
    seed: ['seed'];
  };
  vibeKv: {
    id: ['id'];
    pageId_scope_ownerKey_key: ['pageId', 'scope', 'ownerKey', 'key'];
  };
  vibePage: {
    id: ['id'];
    slug: ['slug'];
  };
  vibePageVersion: {
    id: ['id'];
  };
  voidBreakerPlayer: {
    id: ['id'];
    username: ['username'];
    userId: ['userId'];
  };
  wagerMatch: {
    id: ['id'];
  };
  watch: {
    id: ['id'];
    userId_kind_targetId: ['userId', 'kind', 'targetId'];
  };
  webhookDelivery: {
    id: ['id'];
  };
  webhookEndpoint: {
    id: ['id'];
  };
  webring: {
    id: ['id'];
    slug: ['slug'];
  };
  webringMember: {
    ringId_userId: ['ringId', 'userId'];
  };
  wishlistEntry: {
    id: ['id'];
    userId_entityType_entityId: ['userId', 'entityType', 'entityId'];
  };
}

/** For each relation whose key the other table holds, the fields of that key: a nested create fills them in. */
export interface ChildKeys {
  achievementTip: {
    vote: 'tipId';
  };
  aiPersona: {
    messages: 'personaId';
  };
  album: {
    slides: 'albumId';
  };
  altairMatch: {
    players: 'matchId';
  };
  availabilityPoll: {
    responses: 'pollId';
    invitees: 'pollId';
  };
  awayMessage: {
    replies: 'awayId';
  };
  bingoSet: {
    people: 'setId';
  };
  blogPost: {
    seenBy: 'postId';
    comments: 'postId';
    revisions: 'postId';
  };
  botQueuedComment: {
    children: 'parentId';
  };
  botQueuedPost: {
    comments: 'queuedPostId';
  };
  buildCategory: {
    builds: 'categoryId';
  };
  buildComment: {
    replies: 'parentId';
  };
  buildIssue: {
    duplicates: 'duplicateOfId';
    votes: 'issueId';
  };
  buildVersion: {
    manifest: 'versionId';
    issuesFound: 'versionId';
    issuesFixedIn: 'fixedInId';
  };
  canvasEvent: {
    placements: 'eventId';
    cooldowns: 'eventId';
  };
  cardTrade: {
    items: 'tradeId';
  };
  chart: {
    revisions: 'chartId';
    noteStats: 'chartId';
    reviews: 'chartId';
    scores: 'chartId';
    runs: 'chartId';
    packItems: 'chartId';
  };
  chartPack: {
    items: 'packId';
  };
  chat: {
    members: 'chatId';
    messages: 'chatId';
    scheduledMessages: 'chatId';
    messageRequest: 'chatId';
    invites: 'chatId';
    removals: 'chatId';
  };
  chatFolder: {
    items: 'folderId';
  };
  chatMessage: {
    reactions: 'messageId';
    pollVotes: 'messageId';
    threadReplies: 'threadParentId';
    mentions: 'messageId';
    edits: 'messageId';
  };
  cloudSave: {
    versions: 'saveId';
  };
  community: {
    flairsP06: 'communityId';
    starPostsP06: 'communityId';
    onboardingQsP06: 'communityId';
    automodRulesP06: 'communityId';
    modItemsP06: 'communityId';
    challengesP06: 'communityId';
    censusesP06: 'communityId';
    contributorScoresP06: 'communityId';
    sistersOutP06: 'communityId';
    sistersInP06: 'relatedCommunityId';
    rules: 'communityId';
    modActions: 'communityId';
    memberEvents: 'communityId';
    handovers: 'communityId';
    bans: 'communityId';
    memberNotes: 'communityId';
    recurringThreads: 'communityId';
    readAlongs: 'communityId';
    members: 'communityId';
    invites: 'communityId';
    joinRequests: 'communityId';
    posts: 'communityId';
    announcements: 'communityId';
    calendarEvents: 'communityId';
    communityPages: 'communityId';
    groupCalls: 'communityId';
    pinnedPosts: 'communityId';
  };
  communityChallenge: {
    entries: 'challengeId';
  };
  communityChallengeEntry: {
    votes: 'entryId';
  };
  communityFlair: {
    posts: 'flairId';
  };
  communityGoal: {
    pledges: 'goalId';
  };
  communityOnboardingQuestion: {
    answers: 'questionId';
  };
  communityPage: {
    revisions: 'pageId';
  };
  connectionsGrid: {
    plays: 'gridId';
  };
  contextNote: {
    ratings: 'noteId';
  };
  creatorTier: {
    memberships: 'tierId';
  };
  customFeed: {
    subscriptions: 'feedId';
    members: 'feedId';
    leaves: 'feedId';
  };
  deadlockBuild: {
    forks: 'forkOfId';
    saves: 'buildId';
  };
  deadlockPlayer: {
    member: 'accountId';
    matches: 'accountId';
  };
  deckFolder: {
    decks: 'folderId';
  };
  developerApiKey: {
    idempotencyKeys: 'keyId';
    usage: 'keyId';
    refusals: 'keyId';
  };
  doctrineDisclosure: {
    reactions: 'disclosureId';
  };
  doctrineIncident: {
    timeline: 'incidentId';
    reports: 'incidentId';
    reactions: 'incidentId';
  };
  doctrinePuzzle: {
    submissions: 'puzzleId';
  };
  doctrineReputation: {
    ledger: 'reputationId';
  };
  doctrineSafehouseContent: {
    reactions: 'safehouseId';
    accessLogs: 'contentId';
  };
  electionLeague: {
    members: 'leagueId';
  };
  emailCampaign: {
    recipients: 'campaignId';
  };
  emojiPack: {
    items: 'packId';
    subscriptions: 'packId';
  };
  event: {
    rsvps: 'eventId';
    cohosts: 'eventId';
    overrides: 'eventId';
    updates: 'eventId';
  };
  exchangeAccount: {
    positions: 'accountId';
  };
  exchangeSeason: {
    accounts: 'seasonId';
  };
  experiment: {
    exposures: 'experimentId';
  };
  featureRequest: {
    duplicates: 'mergedIntoId';
    votes: 'requestId';
  };
  feedAnnouncement: {
    poll: 'announcementId';
  };
  feedAnnouncementPoll: {
    options: 'pollId';
  };
  feedAnnouncementPollOption: {
    votes: 'optionId';
  };
  flashcard: {
    siblings: 'sourceId';
    reviews: 'cardId';
    reviewLogs: 'cardId';
    highlightLink: 'cardId';
    suggestions: 'cardId';
  };
  flashcardDeck: {
    cards: 'deckId';
    testResults: 'deckId';
    suggestions: 'deckId';
    editors: 'deckId';
    ratings: 'deckId';
  };
  gameGuide: {
    revisions: 'guideId';
  };
  gameJam: {
    entries: 'jamId';
    themeCandidates: 'jamId';
    themeVotes: 'jamId';
    themeSuggestions: 'jamId';
  };
  gameJamEntry: {
    ratings: 'entryId';
    team: 'entryId';
    feedback: 'entryId';
  };
  gameJamRating: {
    feedback: 'ratingId';
  };
  gameJamThemeCandidate: {
    votes: 'candidateId';
  };
  gameReview: {
    votes: 'reviewId';
  };
  gameThread: {
    posts: 'threadId';
  };
  giftExchange: {
    members: 'exchangeId';
  };
  groupCall: {
    participants: 'callId';
    messages: 'callId';
  };
  hashtag: {
    posts: 'hashtagId';
  };
  homeListing: {
    favorites: 'listingId';
    priceChanges: 'listingId';
  };
  hostedWorld: {
    members: 'worldId';
    saves: 'worldId';
  };
  hunt: {
    clues: 'huntId';
    progress: 'huntId';
  };
  ladderAlertEvent: {
    deliveries: 'alertId';
  };
  ladderApplication: {
    events: 'applicationId';
    offer: 'applicationId';
  };
  ladderCompany: {
    sources: 'companyId';
    jobs: 'companyId';
    watchlistEntries: 'companyId';
    interviewReports: 'companyId';
  };
  ladderJob: {
    verifications: 'jobId';
    reviewTasks: 'jobId';
    actions: 'jobId';
    applications: 'jobId';
    alerts: 'jobId';
    profile: 'jobId';
    matches: 'jobId';
    aiTasks: 'jobId';
    alertEvents: 'jobId';
    productEvents: 'jobId';
  };
  ladderReferralOffer: {
    requests: 'offerId';
  };
  ladderResume: {
    versions: 'resumeId';
  };
  ladderResumeVersion: {
    activeFor: 'activeVersionId';
    reviews: 'resumeVersionId';
    matches: 'resumeVersionId';
    aiTasks: 'resumeVersionId';
    applications: 'resumeVersionId';
  };
  ladderScrapeRun: {
    errors: 'runId';
  };
  ladderSource: {
    errors: 'sourceId';
    reviewTasks: 'sourceId';
    jobs: 'sourceId';
  };
  libraryCollection: {
    items: 'collectionId';
  };
  lightsOutBoard: {
    plays: 'boardId';
  };
  listing: {
    purchases: 'listingId';
  };
  medApplicantProfile: {
    attempts: 'profileId';
    hours: 'profileId';
    activities: 'profileId';
  };
  medSchool: {
    aliases: 'schoolId';
    counts: 'schoolId';
    events: 'schoolId';
    personEvents: 'schoolId';
    stats: 'schoolId';
    interviewQuestions: 'schoolId';
    interviewProfiles: 'schoolId';
    sdnThreads: 'schoolId';
    admitForumThreads: 'schoolId';
    trackerApplications: 'schoolId';
    listItems: 'schoolId';
    forecasts: 'schoolId';
    admitCycleTotals: 'schoolId';
    waitCurves: 'schoolId';
    secondaryPrompts: 'schoolId';
    secondaryChecks: 'schoolId';
    admissionsPolicies: 'schoolId';
    secondaryTurnarounds: 'schoolId';
    facts: 'schoolId';
  };
  medSchoolList: {
    items: 'listId';
  };
  medSecondaryPrompt: {
    observations: 'promptId';
  };
  medTrackerApplication: {
    milestones: 'applicationId';
  };
  medTrackerCycle: {
    applications: 'cycleId';
  };
  moderationSweep: {
    items: 'sweepId';
  };
  musicFolder: {
    children: 'parentId';
    songs: 'folderId';
  };
  musicSong: {
    folders: 'songId';
  };
  newsStory: {
    articles: 'storyId';
    follows: 'storyId';
  };
  nightrailTrick: {
    voteRows: 'trickId';
  };
  oauthClient: {
    consents: 'clientId';
  };
  officeHoursConfig: {
    windows: 'configId';
  };
  photoNomination: {
    casts: 'nominationId';
  };
  playlist: {
    items: 'playlistId';
    collaborators: 'playlistId';
  };
  pool: {
    contributions: 'poolId';
  };
  postSeries: {
    items: 'seriesId';
    followers: 'seriesId';
  };
  prediction: {
    positions: 'predictionId';
    seasonMarkets: 'predictionId';
    comments: 'predictionId';
  };
  predictionSeason: {
    markets: 'seasonId';
  };
  profilePlus: {
    visits: 'profileId';
  };
  rMHark: {
    likes: 'rmheetId';
    comments: 'rmheetId';
    reposts: 'rmheetId';
    media: 'postId';
    poll: 'rmheetId';
    qotdThread: 'postId';
    unlocks: 'rmheetId';
    repostedBy: 'originalId';
    edits: 'rmheetId';
    reactions: 'rmheetId';
    hashtags: 'rmheetId';
    takeVotes: 'rmheetId';
    communityFlair: 'postId';
    communityStar: 'postId';
    communityPins: 'postId';
    communityChallengeEntry: 'postId';
    lifecycle: 'postId';
    seriesItem: 'postId';
    qotdAnswer: 'postId';
    contextNotes: 'postId';
    codeEmbed: 'postId';
    vibeEmbed: 'postId';
    tradeShare: 'postId';
  };
  rMHarkComment: {
    replies: 'parentId';
    likes: 'commentId';
    reposts: 'commentId';
    views: 'commentId';
    reactions: 'commentId';
  };
  rMHarkPoll: {
    options: 'pollId';
  };
  rMHarkPollOption: {
    votes: 'optionId';
  };
  rMHboxMatch: {
    players: 'matchId';
  };
  rMHboxProfile: {
    matches: 'profileId';
  };
  readAlong: {
    parts: 'readAlongId';
    readers: 'readAlongId';
  };
  readingHighlight: {
    passages: 'highlightId';
    cardLinks: 'highlightId';
  };
  readingPassageStat: {
    links: 'statId';
  };
  researchSavedWork: {
    highlights: 'savedWorkId';
  };
  ride: {
    messages: 'rideId';
  };
  rmhCharacter: {
    partyMemberships: 'characterId';
  };
  rmhCharacterParty: {
    members: 'partyId';
    rolls: 'partyId';
  };
  rmhStudyProfile: {
    sessions: 'profileId';
  };
  rmhTubeChatMessage: {
    replies: 'replyToId';
  };
  rmhTubeQueueItem: {
    subtitles: 'queueItemId';
  };
  rmhTubeRoom: {
    members: 'roomId';
    messages: 'roomId';
    queue: 'roomId';
    rsvps: 'roomId';
  };
  rmhTypeMatch: {
    players: 'matchId';
  };
  rmhTypeProfile: {
    matches: 'profileId';
  };
  rmhTypeText: {
    textRuns: 'textId';
  };
  rmhboxPack: {
    reports: 'packId';
  };
  sSLobby: {
    members: 'lobbyId';
    matches: 'lobbyId';
  };
  sSMatch: {
    players: 'matchId';
  };
  saveFolder: {
    items: 'folderId';
  };
  song: {
    packItems: 'songId';
    comments: 'songId';
    scores: 'songId';
    likes: 'songId';
    songPlays: 'songId';
    charts: 'songId';
    runs: 'songId';
    dailyEntries: 'songId';
  };
  speedrunCategory: {
    entries: 'categoryId';
  };
  stamp: {
    placements: 'stampId';
  };
  studioChallenge: {
    entries: 'challengeId';
    votes: 'challengeId';
  };
  studioChallengeEntry: {
    votes: 'entryId';
  };
  studioProject: {
    versions: 'projectId';
  };
  studioProjectShare: {
    openers: 'shareId';
  };
  targetedNotice: {
    dismissals: 'noticeId';
  };
  tf2Hud: {
    forks: 'forkOfId';
    versions: 'hudId';
    likes: 'hudId';
    shares: 'hudId';
  };
  tf2HudBlob: {
    owners: 'sha1';
  };
  tf2Loadout: {
    forks: 'forkOfId';
    likes: 'loadoutId';
  };
  tournament: {
    entrants: 'tournamentId';
    matches: 'tournamentId';
    payouts: 'tournamentId';
    picks: 'tournamentId';
  };
  tournamentEntrant: {
    matchesAsA: 'entrantAId';
    matchesAsB: 'entrantBId';
    matchesWon: 'winnerEntrantId';
    picks: 'entrantId';
  };
  translationSuggestion: {
    casts: 'suggestionId';
  };
  user: {
    tf2Huds: 'ownerId';
    tf2HudLikes: 'userId';
    tf2HudBlobs: 'userId';
    tf2Loadouts: 'ownerId';
    tf2LoadoutLikes: 'userId';
    deadlockBuilds: 'ownerId';
    deadlockSaves: 'userId';
    sessions: 'userId';
    accounts: 'userId';
    altairProfile: 'userId';
    altairMetaProgress: 'userId';
    altairCoopProfile: 'userId';
    altairMatchPlayers: 'userId';
    altairSoloRuns: 'userId';
    laundryProfile: 'userId';
    globesetProfile: 'userId';
    sliceItProfile: 'userId';
    vegaProfile: 'userId';
    signalForgeProfile: 'userId';
    templeOfJoyProfile: 'userId';
    gameSaves: 'userId';
    gameSaveSnapshots: 'userId';
    neonDriftwayProfile: 'userId';
    nightrailProfile: 'userId';
    synapseStormProfile: 'userId';
    rmhboxProfile: 'userId';
    rmhtypeProfiles: 'userId';
    rmhCharacters: 'userId';
    libraryUploads: 'uploadedByUserId';
    libraryCollections: 'ownerUserId';
    libraryQuotaRequests: 'userId';
    rmhstudyProfile: 'userId';
    voidBreakerProfile: 'userId';
    dailyPuzzleScores: 'userId';
    versecraftSave: 'userId';
    versecraftProgress: 'userId';
    dreamRiftProfile: 'userId';
    dreamRiftCoopRuns: 'hostUserId';
    gabrielsHornProfile: 'userId';
    uploadedSongs: 'uploadedBy';
    songLikes: 'userId';
    songComments: 'userId';
    songScores: 'userId';
    songPlays: 'userId';
    sliceRuns: 'userId';
    authoredCharts: 'authorId';
    chartReviews: 'userId';
    sliceDailyEntries: 'userId';
    sliceSetlists: 'ownerId';
    curatedChartPacks: 'curatorId';
    rmhtubeHostedRooms: 'hostId';
    rmhtubeRoomMembers: 'userId';
    rmhtubeQueueItems: 'addedById';
    rmhtubeStats: 'userId';
    feedbacks: 'userId';
    rmharks: 'userId';
    rmharkLikes: 'userId';
    rmharkComments: 'userId';
    rmharkReposts: 'userId';
    rmharkCommentLikes: 'userId';
    rmharkCommentReposts: 'userId';
    rmharkCommentViews: 'userId';
    rmharkPollVotes: 'userId';
    announcementPollVotes: 'userId';
    rmharkReactions: 'userId';
    rmharkCommentReactions: 'userId';
    profile: 'userId';
    followers: 'followingId';
    following: 'followerId';
    creatorMemberships: 'creatorId';
    supportedCreators: 'supporterId';
    notifications: 'userId';
    notificationsSent: 'actorId';
    achievements: 'userId';
    achievementTracks: 'userId';
    streaks: 'userId';
    postUnlocks: 'userId';
    communitiesCreated: 'createdById';
    communityMembers: 'userId';
    communityInvitesCreated: 'createdById';
    communityJoinRequests: 'userId';
    communityAnnouncements: 'authorId';
    quests: 'userId';
    seasonProgress: 'userId';
    scheduledPosts: 'userId';
    wheelSpins: 'userId';
    coinStake: 'userId';
    aiPersonas: 'ownerId';
    aiPersonaMessages: 'userId';
    buildUnlocks: 'userId';
    eloRatings: 'userId';
    challengesIssued: 'challengerId';
    challengesReceived: 'opponentId';
    giftMembershipsReceived: 'userId';
    giftMembershipsSent: 'gifterId';
    flashcardDecks: 'userId';
    flashcardReviews: 'userId';
    flashcardReviewLogs: 'userId';
    flashcardTestResults: 'userId';
    playlists: 'userId';
    playlistCollaborations: 'userId';
    rmhtubeSubscriptions: 'subscriberId';
    rmhtubeSubscribers: 'channelId';
    developerApiKeys: 'userId';
    webhookEndpoints: 'userId';
    promoClaims: 'userId';
    inventory: 'userId';
    coinsSent: 'senderId';
    coinsReceived: 'recipientId';
    predictionsCreated: 'creatorId';
    predictionPositions: 'userId';
    wagerMatchesChallenged: 'challengerId';
    wagerMatchesOpposed: 'opponentId';
    wagerMatchesWon: 'winnerId';
    tournamentsCreated: 'createdById';
    tournamentEntries: 'userId';
    redemptionRequests: 'userId';
    redemptionsReviewed: 'reviewedById';
    feedAnnouncements: 'createdById';
    blogAnnouncementsSeen: 'userId';
    blogComments: 'userId';
    botReactions: 'botId';
    exchangeBotTrader: 'botId';
    botQueuedPosts: 'botId';
    botQueuedComments: 'botId';
    auditLogs: 'adminId';
    strikes: 'userId';
    strikesIssued: 'adminId';
    featureRestrictions: 'userId';
    featureRestrictionsIssued: 'adminId';
    appealsDecided: 'appealAdminId';
    reportsFiled: 'reporterId';
    reportsResolved: 'resolvedById';
    blocksMade: 'blockerId';
    blocksReceived: 'blockedId';
    mutesMade: 'muterId';
    mutesReceived: 'mutedId';
    callMutesMade: 'userId';
    callMutesReceived: 'mutedUserId';
    musicLearnProfile: 'userId';
    musicLearnLessons: 'userId';
    musicLearnCards: 'userId';
    musicSprintBests: 'userId';
    musicSprintDaily: 'userId';
    musicSongBests: 'userId';
    musicSocial: 'userId';
    musicShares: 'userId';
    musicSongs: 'ownerId';
    musicFolders: 'ownerId';
    chatsOwned: 'ownerId';
    chatMemberships: 'userId';
    chatMessages: 'senderId';
    chatReactions: 'userId';
    chatPollVotes: 'userId';
    rmhCodeTokens: 'userId';
    userBuilds: 'userId';
    buildLikes: 'userId';
    buildComments: 'userId';
    buildViews: 'userId';
    doctrineRecruits: 'doctrineRecruitedById';
    doctrineReputation: 'userId';
    doctrinePuzzleSubmissions: 'userId';
    doctrinePuzzleReplays: 'userId';
    doctrineSafehouseAccessLogs: 'userId';
    doctrineIncidentReports: 'userId';
    doctrineReactions: 'userId';
    doctrineRecruitmentCodes: 'recruiterId';
    ladderPrefs: 'userId';
    ladderKeywords: 'userId';
    ladderWatchlist: 'userId';
    ladderJobActions: 'userId';
    ladderApplications: 'userId';
    ladderAlerts: 'userId';
    ladderResumes: 'userId';
    ladderResumeVersions: 'userId';
    ladderResumeReviews: 'userId';
    ladderJobMatches: 'userId';
    ladderAiTasks: 'userId';
    ladderSavedSearches: 'userId';
    ladderApplicationEvents: 'userId';
    ladderAlertEvents: 'userId';
    ladderProductEvents: 'userId';
    rideshareDriver: 'userId';
    rideshareApplications: 'reviewedById';
    ridesRequested: 'riderId';
    ridesDriven: 'driverId';
    rideMessages: 'senderId';
    rideSavedPlaces: 'userId';
    homeListings: 'authorId';
    homeFavorites: 'userId';
    homeWatches: 'userId';
    medTrackerCycles: 'userId';
    medSchoolLists: 'userId';
    medUserPrefs: 'userId';
    medQaLimitRequests: 'userId';
    medApplicantProfile: 'userId';
    media: 'userId';
    passkeys: 'userId';
    twoFactor: 'userId';
    oauthClients: 'userId';
    oauthRefreshTokens: 'userId';
    oauthAccessTokens: 'userId';
    oauthConsents: 'userId';
    hostedWorlds: 'ownerId';
    hostedWorldMembers: 'userId';
    hostedWorldSaves: 'byId';
    cloudSaves: 'userId';
    harbours: 'ownerId';
    pushSubscriptions: 'userId';
    discordWatchAlerts: 'userId';
    referralsMade: 'referrerId';
    referralReceived: 'refereeId';
    notificationPreference: 'userId';
    emailCampaignsSent: 'authorId';
    emailCampaignReceipts: 'userId';
    emailDeliveries: 'userId';
    appearancePreference: 'userId';
    layoutPreference: 'userId';
    bingoSets: 'userId';
    bingoSetShares: 'userId';
    keyboardPreference: 'userId';
    creatorTiers: 'creatorId';
    groupCallMessages: 'userId';
    eventsHostedV2: 'hostId';
    rsvps: 'userId';
    gameReplays: 'userId';
    listingsSold: 'sellerId';
    listingsBought: 'buyerId';
    listingPurchases: 'buyerId';
    sharedMoments: 'userId';
    reminders: 'userId';
    guestbookOwned: 'ownerId';
    guestbookSigned: 'authorId';
    saveFolders: 'userId';
    savedItems: 'userId';
    historyEntries: 'userId';
    contentAwardsGiven: 'giverId';
    wishlistEntries: 'userId';
    closeFriendsOwned: 'ownerId';
    closeFriendOf: 'memberId';
    feedSignals: 'userId';
    gameReviews: 'userId';
    gameReviewVotes: 'userId';
    gameGuides: 'authorId';
    userThemes: 'authorId';
    profileLayout: 'userId';
    emojiPacks: 'ownerId';
    bulkOperations: 'userId';
    recoveryCodes: 'userId';
    trustedContacts: 'userId';
    trustedFor: 'contactId';
    recoveryRequests: 'userId';
    messageHides: 'userId';
    typingKeyStats: 'userId';
    typingLessons: 'userId';
    typingDaily: 'userId';
    profileLinks: 'userId';
    handleChanges: 'userId';
    securityEvents: 'userId';
    speedrunEntries: 'userId';
    ladderAnswers: 'userId';
    emojiPackSubs: 'userId';
    callsPlaced: 'callerId';
    callsReceived: 'calleeId';
    groupCallsHosted: 'hostId';
    groupCalls: 'userId';
    aiUsage: 'userId';
    activities: 'userId';
    gameStats: 'userId';
    playLimits: 'userId';
    rebarReservations: 'userId';
    seasonRatings: 'userId';
    gameAssists: 'userId';
    memories: 'userId';
    computeGrants: 'userId';
    vibePages: 'ownerId';
    buildGrants: 'userId';
    heldNotifications: 'userId';
    conversationPrefs: 'userId';
    idempotencyKeys: 'userId';
    featureRequests: 'authorId';
    featureRequestVotes: 'userId';
    remixEdges: 'authorId';
    pools: 'creatorId';
    poolContributions: 'userId';
    communityPageRevisions: 'editorId';
    kaikaiDebtEntries: 'addedById';
    kaikaiDebtsOwed: 'creditorId';
    rmhboxPacks: 'ownerId';
    rmhboxPackReports: 'reporterId';
    connectionsGrids: 'authorId';
    connectionsPlays: 'userId';
    studioChallengeEntries: 'userId';
    studioChallengeVotes: 'voterId';
    ndwLivery: 'userId';
    canvasPlacements: 'userId';
    canvasCooldowns: 'userId';
    contextNotes: 'authorId';
    contextNoteRatings: 'raterId';
    huntProgress: 'userId';
    fortuneCookies: 'userId';
    photoNominations: 'userId';
    photoVotes: 'userId';
    translationSuggestions: 'userId';
    hornTableRead: 'userId';
    velumContractsMade: 'creatorId';
    velumContractsHeld: 'holderId';
    versecraftSeedListings: 'authorId';
    versecraftSeedRatings: 'userId';
    nightrailTricks: 'authorId';
    nightrailTrickVotes: 'userId';
    translationVotes: 'userId';
    ladderReferralOffers: 'userId';
    ladderReferralRequests: 'applicantId';
    ladderInterviewReports: 'userId';
    homeRoommateProfile: 'userId';
    devRecipes: 'userId';
    noticeDismissals: 'userId';
    experimentExposures: 'userId';
    studyPlans: 'userId';
    calcNotebooks: 'userId';
    marathonLists: 'userId';
    pileOnGuards: 'authorId';
    predictionComments: 'userId';
    electionRooms: 'ownerId';
    electionLeaguesOwned: 'ownerId';
    electionLeagueMemberships: 'userId';
    arcadeSeedRuns: 'userId';
    gamePlayStatuses: 'userId';
    achievementTips: 'userId';
    achievementTipVotes: 'userId';
    arcadeRivals: 'userId';
    arcadeRivalOf: 'rivalUserId';
    rmhtubeTimedComments: 'userId';
    rmhtubeWatchLater: 'userId';
    rmhtubeCommentaryTracks: 'userId';
    birthday: 'userId';
    adventClaims: 'userId';
    giftExchangesOrganised: 'organizerId';
    giftExchangeMemberships: 'userId';
    giftExchangeRecipientOf: 'recipientId';
    kudosSent: 'fromId';
    kudosReceived: 'toId';
    customFeeds: 'ownerId';
    customFeedSubscriptions: 'userId';
    customFeedMemberships: 'userId';
    memoriesOptIn: 'userId';
    keywordAlertHits: 'userId';
    watches: 'userId';
    communityOnboardingAnswers: 'userId';
    communityModItems: 'authorId';
    communityChallengeEntries: 'userId';
    bracketPicks: 'userId';
    gameJamsCreated: 'createdById';
    gameJamEntries: 'userId';
    gameJamRatings: 'raterId';
    friendlyChallengesSent: 'challengerId';
    friendlyChallengesReceived: 'opponentId';
    communityChallengeVotes: 'userId';
    communityCensusAnswered: 'userId';
    readingHighlights: 'userId';
    readingGoals: 'userId';
    readingShelfEntries: 'userId';
    readingPrefs: 'userId';
    glossaryTermsCreated: 'createdById';
    newsStoriesCreated: 'createdById';
    readingSubscriptions: 'userId';
    communityContributorScores: 'userId';
    availabilityPolls: 'creatorId';
    availabilityResponses: 'userId';
    availabilityInvites: 'userId';
    officeHoursConfig: 'userId';
    calendarFeed: 'userId';
    studyBuddyRequests: 'userId';
    studyBuddyMatchesA: 'userAId';
    studyBuddyMatchesB: 'userBId';
    qotdPromptsCreated: 'createdById';
    qotdAnswers: 'userId';
    postSeries: 'userId';
    postSeriesFollows: 'userId';
    postAutoDelete: 'userId';
    chatFolders: 'userId';
    chatPins: 'pinnedById';
    rmharkTakeVotes: 'userId';
    savingsGoals: 'userId';
    loadoutPresets: 'userId';
    communityGoalPledges: 'userId';
    scheduledGiftsSent: 'senderId';
    scheduledGiftsReceived: 'recipientId';
    profilePlus: 'userId';
    stampsCreated: 'creatorId';
    profileStamps: 'userId';
    webringsOwned: 'ownerId';
    webringMemberships: 'userId';
    endorsementsGiven: 'endorserId';
    endorsementsReceived: 'targetId';
    gamePlaytime: 'userId';
    gamePlaytimeDays: 'userId';
    userCards: 'userId';
    cardDrops: 'userId';
    gameBadges: 'userId';
    cardBuyOrders: 'buyerId';
    gameCollectionItems: 'userId';
    gameProfileShowcase: 'userId';
    userGems: 'userId';
    gemEntries: 'userId';
    cardTradesSent: 'fromId';
    cardTradesReceived: 'toId';
    gameThreads: 'authorId';
    gameThreadPosts: 'authorId';
    musicPracticeEntries: 'userId';
    moderatorNotesAbout: 'subjectId';
    moderatorNotesWritten: 'authorId';
    rmhTubeRoomRsvps: 'userId';
    rmhTubeSubtitles: 'addedById';
    gameFollows: 'userId';
    scheduledChatMessages: 'senderId';
    ladderOffers: 'userId';
    coinAdjustments: 'userId';
    coinAdjustmentsMade: 'adminId';
    readerMarks: 'userId';
    rmhboxPresets: 'userId';
    messageRequestsSent: 'senderId';
    messageRequestsReceived: 'recipientId';
    handoversOffered: 'fromId';
    handoversReceived: 'toId';
    gamePersonalBests: 'userId';
    eventCohosts: 'userId';
    studioProjects: 'userId';
    repostMutesMade: 'userId';
    repostMutesReceived: 'targetId';
    savedReplies: 'userId';
    jamTeamMemberships: 'userId';
    flashcardReminder: 'userId';
    communityBansAbout: 'userId';
    jamFeedbackWritten: 'authorId';
    chatInvitesCreated: 'createdById';
    buildCommentsHidden: 'hiddenById';
    awayMessage: 'userId';
    chatMentions: 'userId';
    jamThemeVotes: 'userId';
    deckFolders: 'userId';
    readingTimeDays: 'userId';
    rmhTubeWatchDays: 'userId';
    recurringThreads: 'createdById';
    rmhTypeGhosts: 'userId';
    sweepsAsSubject: 'subjectId';
    sweepsAsAdmin: 'adminId';
    communityPins: 'pinnedById';
    syncTombstones: 'userId';
    deletionHold: 'userId';
    deckSuggestions: 'suggesterId';
    rmhTypeTexts: 'userId';
    rmhTypeTextRuns: 'userId';
    buildIssuesReported: 'reporterId';
    buildIssueVotes: 'userId';
    rmhCharacterPartiesRun: 'ownerId';
    rmhCharacterPartyMemberships: 'userId';
    lightsOutBoards: 'authorId';
    lightsOutBoardPlays: 'userId';
    studioProjectShares: 'userId';
    readAlongsStarted: 'createdById';
    readAlongReaders: 'userId';
    deckEditorOf: 'userId';
    deckEditorInvites: 'invitedById';
    rmhTypeChallengesSent: 'challengerId';
    rmhTypeChallengesReceived: 'opponentId';
    rmhTypeChallengeOptOut: 'userId';
    rmhCharacterPartyRolls: 'userId';
    deckRatings: 'userId';
    ladderOwnJobs: 'ownerId';
    ladderOwnCompanies: 'ownerId';
    listLeaves: 'userId';
    newsStoryFollows: 'userId';
    dailyPuzzleReports: 'userId';
    calcGraphs: 'userId';
    gameJamThemeSuggestions: 'userId';
    contentRemovals: 'authorId';
    researchSavedWorks: 'userId';
    researchHighlights: 'userId';
    researchWatches: 'userId';
  };
  userBuild: {
    versions: 'buildId';
    grants: 'buildId';
    tags: 'buildId';
    likes: 'buildId';
    jamEntries: 'buildId';
    comments: 'buildId';
    views: 'buildId';
    unlocks: 'buildId';
    screenshots: 'buildId';
    issues: 'buildId';
  };
  versecraftSeedListing: {
    ratings: 'listingId';
  };
  versecraftWorld: {
    chapters: 'seed';
    seedListing: 'seed';
  };
  vibePage: {
    remixes: 'parentPageId';
    versions: 'pageId';
    kv: 'pageId';
    postEmbeds: 'pageId';
  };
  webhookEndpoint: {
    deliveries: 'endpointId';
  };
  webring: {
    members: 'ringId';
  };
}
