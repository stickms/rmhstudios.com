/**
 * How the tables point at each other, for reads that include a relation and writes that nest one. Both sides are named
 * here. The foreign keys themselves are in the table files; `pnpm db:types` follows a change (scripts/db/gen-keys.ts).
 */
import { defineRelations } from 'drizzle-orm';
import * as tables from './tables';

export const relations = defineRelations(tables, (r) => ({
  user: {
    tf2Huds: r.many.tf2Hud({ from: r.user.id, to: r.tf2Hud.ownerId }),
    tf2HudLikes: r.many.tf2HudLike({ from: r.user.id, to: r.tf2HudLike.userId }),
    tf2HudBlobs: r.many.tf2HudUserBlob({ from: r.user.id, to: r.tf2HudUserBlob.userId }),
    tf2Loadouts: r.many.tf2Loadout({ from: r.user.id, to: r.tf2Loadout.ownerId }),
    tf2LoadoutLikes: r.many.tf2LoadoutLike({ from: r.user.id, to: r.tf2LoadoutLike.userId }),
    deadlockBuilds: r.many.deadlockBuild({ from: r.user.id, to: r.deadlockBuild.ownerId }),
    deadlockSaves: r.many.deadlockBuildSave({ from: r.user.id, to: r.deadlockBuildSave.userId }),
    sessions: r.many.session({ from: r.user.id, to: r.session.userId }),
    accounts: r.many.account({ from: r.user.id, to: r.account.userId }),
    altairProfile: r.one.altairPlayer({ from: r.user.id, to: r.altairPlayer.userId }),
    altairMetaProgress: r.one.altairMetaProgress({ from: r.user.id, to: r.altairMetaProgress.userId }),
    altairCoopProfile: r.one.altairCoopProfile({ from: r.user.id, to: r.altairCoopProfile.userId }),
    altairMatchPlayers: r.many.altairMatchPlayer({ from: r.user.id, to: r.altairMatchPlayer.userId }),
    altairSoloRuns: r.many.altairSoloRun({ from: r.user.id, to: r.altairSoloRun.userId }),
    laundryProfile: r.one.laundryPlayer({ from: r.user.id, to: r.laundryPlayer.userId }),
    globesetProfile: r.one.globeSetPlayer({ from: r.user.id, to: r.globeSetPlayer.userId }),
    sliceItProfile: r.one.player({ from: r.user.id, to: r.player.userId }),
    vegaProfile: r.one.vegaPlayer({ from: r.user.id, to: r.vegaPlayer.userId }),
    signalForgeProfile: r.one.signalForgePlayer({ from: r.user.id, to: r.signalForgePlayer.userId }),
    templeOfJoyProfile: r.one.templeOfJoySave({ from: r.user.id, to: r.templeOfJoySave.userId }),
    gameSaves: r.many.gameSave({ from: r.user.id, to: r.gameSave.userId }),
    gameSaveSnapshots: r.many.gameSaveSnapshot({ from: r.user.id, to: r.gameSaveSnapshot.userId }),
    neonDriftwayProfile: r.one.neonDriftwayPlayer({ from: r.user.id, to: r.neonDriftwayPlayer.userId }),
    nightrailProfile: r.one.nightrailPlayer({ from: r.user.id, to: r.nightrailPlayer.userId }),
    synapseStormProfile: r.one.synapseStormPlayer({ from: r.user.id, to: r.synapseStormPlayer.userId }),
    rmhboxProfile: r.one.rMHboxProfile({ from: r.user.id, to: r.rMHboxProfile.userId }),
    rmhtypeProfiles: r.many.rmhTypeProfile({ from: r.user.id, to: r.rmhTypeProfile.userId }),
    rmhCharacters: r.many.rmhCharacter({ from: r.user.id, to: r.rmhCharacter.userId }),
    libraryUploads: r.many.libraryDocument({ from: r.user.id, to: r.libraryDocument.uploadedByUserId }),
    libraryCollections: r.many.libraryCollection({ from: r.user.id, to: r.libraryCollection.ownerUserId }),
    libraryQuotaRequests: r.many.libraryQuotaRequest({ from: r.user.id, to: r.libraryQuotaRequest.userId }),
    rmhstudyProfile: r.one.rmhStudyProfile({ from: r.user.id, to: r.rmhStudyProfile.userId }),
    voidBreakerProfile: r.one.voidBreakerPlayer({ from: r.user.id, to: r.voidBreakerPlayer.userId }),
    dailyPuzzleScores: r.many.dailyPuzzleScore({ from: r.user.id, to: r.dailyPuzzleScore.userId }),
    versecraftSave: r.one.versecraftSave({ from: r.user.id, to: r.versecraftSave.userId }),
    versecraftProgress: r.one.versecraftProgress({ from: r.user.id, to: r.versecraftProgress.userId }),
    dreamRiftProfile: r.one.dreamRiftPlayer({ from: r.user.id, to: r.dreamRiftPlayer.userId }),
    dreamRiftCoopRuns: r.many.dreamRiftCoopRun({ from: r.user.id, to: r.dreamRiftCoopRun.hostUserId }),
    gabrielsHornProfile: r.one.gabrielsHornPlayer({ from: r.user.id, to: r.gabrielsHornPlayer.userId }),
    uploadedSongs: r.many.song({ from: r.user.id, to: r.song.uploadedBy }),
    songLikes: r.many.songLike({ from: r.user.id, to: r.songLike.userId }),
    songComments: r.many.songComment({ from: r.user.id, to: r.songComment.userId }),
    songScores: r.many.songLeaderboard({ from: r.user.id, to: r.songLeaderboard.userId }),
    songPlays: r.many.songPlay({ from: r.user.id, to: r.songPlay.userId }),
    sliceRuns: r.many.sliceRun({ from: r.user.id, to: r.sliceRun.userId }),
    authoredCharts: r.many.chart({ from: r.user.id, to: r.chart.authorId }),
    chartReviews: r.many.chartReview({ from: r.user.id, to: r.chartReview.userId }),
    sliceDailyEntries: r.many.sliceDailyEntry({ from: r.user.id, to: r.sliceDailyEntry.userId }),
    sliceSetlists: r.many.sliceSetlist({ from: r.user.id, to: r.sliceSetlist.ownerId }),
    curatedChartPacks: r.many.chartPack({ from: r.user.id, to: r.chartPack.curatorId }),
    rmhtubeHostedRooms: r.many.rmhTubeRoom({ from: r.user.id, to: r.rmhTubeRoom.hostId }),
    rmhtubeRoomMembers: r.many.rmhTubeRoomMember({ from: r.user.id, to: r.rmhTubeRoomMember.userId }),
    rmhtubeQueueItems: r.many.rmhTubeQueueItem({ from: r.user.id, to: r.rmhTubeQueueItem.addedById }),
    rmhtubeStats: r.one.rmhTubeUserStats({ from: r.user.id, to: r.rmhTubeUserStats.userId }),
    feedbacks: r.many.feedback({ from: r.user.id, to: r.feedback.userId }),
    rmharks: r.many.rMHark({ from: r.user.id, to: r.rMHark.userId }),
    rmharkLikes: r.many.rMHarkLike({ from: r.user.id, to: r.rMHarkLike.userId }),
    rmharkComments: r.many.rMHarkComment({ from: r.user.id, to: r.rMHarkComment.userId }),
    rmharkReposts: r.many.rMHarkRepost({ from: r.user.id, to: r.rMHarkRepost.userId }),
    rmharkCommentLikes: r.many.rMHarkCommentLike({ from: r.user.id, to: r.rMHarkCommentLike.userId }),
    rmharkCommentReposts: r.many.rMHarkCommentRepost({ from: r.user.id, to: r.rMHarkCommentRepost.userId }),
    rmharkCommentViews: r.many.rMHarkCommentView({ from: r.user.id, to: r.rMHarkCommentView.userId }),
    rmharkPollVotes: r.many.rMHarkPollVote({ from: r.user.id, to: r.rMHarkPollVote.userId }),
    announcementPollVotes: r.many.feedAnnouncementPollVote({ from: r.user.id, to: r.feedAnnouncementPollVote.userId }),
    rmharkReactions: r.many.rMHarkReaction({ from: r.user.id, to: r.rMHarkReaction.userId }),
    rmharkCommentReactions: r.many.rMHarkCommentReaction({ from: r.user.id, to: r.rMHarkCommentReaction.userId }),
    profile: r.one.userProfile({ from: r.user.id, to: r.userProfile.userId }),
    followers: r.many.follow({ from: r.user.id, to: r.follow.followingId }),
    following: r.many.follow({ from: r.user.id, to: r.follow.followerId }),
    creatorMemberships: r.many.creatorMembership({ from: r.user.id, to: r.creatorMembership.creatorId }),
    supportedCreators: r.many.creatorMembership({ from: r.user.id, to: r.creatorMembership.supporterId }),
    notifications: r.many.notification({ from: r.user.id, to: r.notification.userId }),
    notificationsSent: r.many.notification({ from: r.user.id, to: r.notification.actorId }),
    achievements: r.many.userAchievement({ from: r.user.id, to: r.userAchievement.userId }),
    achievementTracks: r.many.achievementTrack({ from: r.user.id, to: r.achievementTrack.userId }),
    streaks: r.many.streak({ from: r.user.id, to: r.streak.userId }),
    postUnlocks: r.many.postUnlock({ from: r.user.id, to: r.postUnlock.userId }),
    communitiesCreated: r.many.community({ from: r.user.id, to: r.community.createdById }),
    communityMembers: r.many.communityMember({ from: r.user.id, to: r.communityMember.userId }),
    communityInvitesCreated: r.many.communityInvite({ from: r.user.id, to: r.communityInvite.createdById }),
    communityJoinRequests: r.many.communityJoinRequest({ from: r.user.id, to: r.communityJoinRequest.userId }),
    communityAnnouncements: r.many.communityAnnouncement({ from: r.user.id, to: r.communityAnnouncement.authorId }),
    quests: r.many.userQuest({ from: r.user.id, to: r.userQuest.userId }),
    seasonProgress: r.many.userSeasonProgress({ from: r.user.id, to: r.userSeasonProgress.userId }),
    scheduledPosts: r.many.scheduledPost({ from: r.user.id, to: r.scheduledPost.userId }),
    wheelSpins: r.many.dailyWheelSpin({ from: r.user.id, to: r.dailyWheelSpin.userId }),
    coinStake: r.one.coinStake({ from: r.user.id, to: r.coinStake.userId }),
    aiPersonas: r.many.aiPersona({ from: r.user.id, to: r.aiPersona.ownerId }),
    aiPersonaMessages: r.many.aiPersonaMessage({ from: r.user.id, to: r.aiPersonaMessage.userId }),
    buildUnlocks: r.many.buildUnlock({ from: r.user.id, to: r.buildUnlock.userId }),
    eloRatings: r.many.eloRating({ from: r.user.id, to: r.eloRating.userId }),
    challengesIssued: r.many.rankedChallenge({ from: r.user.id, to: r.rankedChallenge.challengerId }),
    challengesReceived: r.many.rankedChallenge({ from: r.user.id, to: r.rankedChallenge.opponentId }),
    giftMembershipsReceived: r.many.giftMembership({ from: r.user.id, to: r.giftMembership.userId }),
    giftMembershipsSent: r.many.giftMembership({ from: r.user.id, to: r.giftMembership.gifterId }),
    flashcardDecks: r.many.flashcardDeck({ from: r.user.id, to: r.flashcardDeck.userId }),
    flashcardReviews: r.many.flashcardReview({ from: r.user.id, to: r.flashcardReview.userId }),
    flashcardReviewLogs: r.many.flashcardReviewLog({ from: r.user.id, to: r.flashcardReviewLog.userId }),
    flashcardTestResults: r.many.flashcardTestResult({ from: r.user.id, to: r.flashcardTestResult.userId }),
    playlists: r.many.playlist({ from: r.user.id, to: r.playlist.userId }),
    playlistCollaborations: r.many.playlistCollaborator({ from: r.user.id, to: r.playlistCollaborator.userId }),
    rmhtubeSubscriptions: r.many.rmhTubeSubscription({ from: r.user.id, to: r.rmhTubeSubscription.subscriberId }),
    rmhtubeSubscribers: r.many.rmhTubeSubscription({ from: r.user.id, to: r.rmhTubeSubscription.channelId }),
    developerApiKeys: r.many.developerApiKey({ from: r.user.id, to: r.developerApiKey.userId }),
    webhookEndpoints: r.many.webhookEndpoint({ from: r.user.id, to: r.webhookEndpoint.userId }),
    promoClaims: r.many.promoClaim({ from: r.user.id, to: r.promoClaim.userId }),
    inventory: r.many.userInventory({ from: r.user.id, to: r.userInventory.userId }),
    coinsSent: r.many.coinTransaction({ from: r.user.id, to: r.coinTransaction.senderId }),
    coinsReceived: r.many.coinTransaction({ from: r.user.id, to: r.coinTransaction.recipientId }),
    predictionsCreated: r.many.prediction({ from: r.user.id, to: r.prediction.creatorId }),
    predictionPositions: r.many.predictionPosition({ from: r.user.id, to: r.predictionPosition.userId }),
    wagerMatchesChallenged: r.many.wagerMatch({ from: r.user.id, to: r.wagerMatch.challengerId }),
    wagerMatchesOpposed: r.many.wagerMatch({ from: r.user.id, to: r.wagerMatch.opponentId }),
    wagerMatchesWon: r.many.wagerMatch({ from: r.user.id, to: r.wagerMatch.winnerId }),
    tournamentsCreated: r.many.tournament({ from: r.user.id, to: r.tournament.createdById }),
    tournamentEntries: r.many.tournamentEntrant({ from: r.user.id, to: r.tournamentEntrant.userId }),
    redemptionRequests: r.many.redemptionRequest({ from: r.user.id, to: r.redemptionRequest.userId }),
    redemptionsReviewed: r.many.redemptionRequest({ from: r.user.id, to: r.redemptionRequest.reviewedById }),
    feedAnnouncements: r.many.feedAnnouncement({ from: r.user.id, to: r.feedAnnouncement.createdById }),
    blogAnnouncementsSeen: r.many.blogAnnouncementSeen({ from: r.user.id, to: r.blogAnnouncementSeen.userId }),
    blogComments: r.many.blogComment({ from: r.user.id, to: r.blogComment.userId }),
    botReactions: r.many.botReaction({ from: r.user.id, to: r.botReaction.botId }),
    exchangeBotTrader: r.one.exchangeBotTrader({ from: r.user.id, to: r.exchangeBotTrader.botId }),
    botQueuedPosts: r.many.botQueuedPost({ from: r.user.id, to: r.botQueuedPost.botId }),
    botQueuedComments: r.many.botQueuedComment({ from: r.user.id, to: r.botQueuedComment.botId }),
    auditLogs: r.many.adminAuditLog({ from: r.user.id, to: r.adminAuditLog.adminId }),
    strikes: r.many.userStrike({ from: r.user.id, to: r.userStrike.userId }),
    strikesIssued: r.many.userStrike({ from: r.user.id, to: r.userStrike.adminId }),
    featureRestrictions: r.many.featureRestriction({ from: r.user.id, to: r.featureRestriction.userId }),
    featureRestrictionsIssued: r.many.featureRestriction({ from: r.user.id, to: r.featureRestriction.adminId }),
    appealsDecided: r.many.userStrike({ from: r.user.id, to: r.userStrike.appealAdminId }),
    reportsFiled: r.many.contentReport({ from: r.user.id, to: r.contentReport.reporterId }),
    reportsResolved: r.many.contentReport({ from: r.user.id, to: r.contentReport.resolvedById }),
    blocksMade: r.many.userBlock({ from: r.user.id, to: r.userBlock.blockerId }),
    blocksReceived: r.many.userBlock({ from: r.user.id, to: r.userBlock.blockedId }),
    mutesMade: r.many.userMute({ from: r.user.id, to: r.userMute.muterId }),
    mutesReceived: r.many.userMute({ from: r.user.id, to: r.userMute.mutedId }),
    callMutesMade: r.many.callMute({ from: r.user.id, to: r.callMute.userId }),
    callMutesReceived: r.many.callMute({ from: r.user.id, to: r.callMute.mutedUserId }),
    musicLearnProfile: r.one.musicLearnProfile({ from: r.user.id, to: r.musicLearnProfile.userId }),
    musicLearnLessons: r.many.musicLearnLessonProgress({ from: r.user.id, to: r.musicLearnLessonProgress.userId }),
    musicLearnCards: r.many.musicLearnCard({ from: r.user.id, to: r.musicLearnCard.userId }),
    musicSprintBests: r.many.musicSprintBest({ from: r.user.id, to: r.musicSprintBest.userId }),
    musicSprintDaily: r.many.musicSprintDaily({ from: r.user.id, to: r.musicSprintDaily.userId }),
    musicSongBests: r.many.musicSongBest({ from: r.user.id, to: r.musicSongBest.userId }),
    musicSocial: r.one.musicSocial({ from: r.user.id, to: r.musicSocial.userId }),
    musicShares: r.many.musicShare({ from: r.user.id, to: r.musicShare.userId }),
    musicSongs: r.many.musicSong({ from: r.user.id, to: r.musicSong.ownerId }),
    musicFolders: r.many.musicFolder({ from: r.user.id, to: r.musicFolder.ownerId }),
    chatsOwned: r.many.chat({ from: r.user.id, to: r.chat.ownerId }),
    chatMemberships: r.many.chatMember({ from: r.user.id, to: r.chatMember.userId }),
    chatMessages: r.many.chatMessage({ from: r.user.id, to: r.chatMessage.senderId }),
    chatReactions: r.many.chatMessageReaction({ from: r.user.id, to: r.chatMessageReaction.userId }),
    chatPollVotes: r.many.chatPollVote({ from: r.user.id, to: r.chatPollVote.userId }),
    rmhCodeTokens: r.many.rmhCodeToken({ from: r.user.id, to: r.rmhCodeToken.userId }),
    userBuilds: r.many.userBuild({ from: r.user.id, to: r.userBuild.userId }),
    buildLikes: r.many.buildLike({ from: r.user.id, to: r.buildLike.userId }),
    buildComments: r.many.buildComment({ from: r.user.id, to: r.buildComment.userId }),
    buildViews: r.many.buildView({ from: r.user.id, to: r.buildView.userId }),
    doctrineRecruitedBy: r.one.user({ from: r.user.doctrineRecruitedById, to: r.user.id }),
    doctrineRecruits: r.many.user({ from: r.user.id, to: r.user.doctrineRecruitedById }),
    doctrineReputation: r.one.doctrineReputation({ from: r.user.id, to: r.doctrineReputation.userId }),
    doctrinePuzzleSubmissions: r.many.doctrinePuzzleSubmission({
      from: r.user.id,
      to: r.doctrinePuzzleSubmission.userId,
    }),
    doctrinePuzzleReplays: r.many.doctrinePuzzleReplay({ from: r.user.id, to: r.doctrinePuzzleReplay.userId }),
    doctrineSafehouseAccessLogs: r.many.doctrineAccessLog({ from: r.user.id, to: r.doctrineAccessLog.userId }),
    doctrineIncidentReports: r.many.doctrineIncidentReport({ from: r.user.id, to: r.doctrineIncidentReport.userId }),
    doctrineReactions: r.many.doctrineReaction({ from: r.user.id, to: r.doctrineReaction.userId }),
    doctrineRecruitmentCodes: r.many.doctrineRecruitmentCode({
      from: r.user.id,
      to: r.doctrineRecruitmentCode.recruiterId,
    }),
    ladderPrefs: r.one.ladderUserPrefs({ from: r.user.id, to: r.ladderUserPrefs.userId }),
    ladderKeywords: r.many.ladderKeyword({ from: r.user.id, to: r.ladderKeyword.userId }),
    ladderWatchlist: r.many.ladderWatchlistEntry({ from: r.user.id, to: r.ladderWatchlistEntry.userId }),
    ladderJobActions: r.many.ladderJobAction({ from: r.user.id, to: r.ladderJobAction.userId }),
    ladderApplications: r.many.ladderApplication({ from: r.user.id, to: r.ladderApplication.userId }),
    ladderAlerts: r.many.ladderAlert({ from: r.user.id, to: r.ladderAlert.userId }),
    ladderResumes: r.many.ladderResume({ from: r.user.id, to: r.ladderResume.userId }),
    ladderResumeVersions: r.many.ladderResumeVersion({ from: r.user.id, to: r.ladderResumeVersion.userId }),
    ladderResumeReviews: r.many.ladderResumeReview({ from: r.user.id, to: r.ladderResumeReview.userId }),
    ladderJobMatches: r.many.ladderJobMatch({ from: r.user.id, to: r.ladderJobMatch.userId }),
    ladderAiTasks: r.many.ladderAiTask({ from: r.user.id, to: r.ladderAiTask.userId }),
    ladderSavedSearches: r.many.ladderSavedSearch({ from: r.user.id, to: r.ladderSavedSearch.userId }),
    ladderApplicationEvents: r.many.ladderApplicationEvent({ from: r.user.id, to: r.ladderApplicationEvent.userId }),
    ladderAlertEvents: r.many.ladderAlertEvent({ from: r.user.id, to: r.ladderAlertEvent.userId }),
    ladderProductEvents: r.many.ladderProductEvent({ from: r.user.id, to: r.ladderProductEvent.userId }),
    rideshareDriver: r.one.rideshareDriver({ from: r.user.id, to: r.rideshareDriver.userId }),
    rideshareApplications: r.many.rideshareDriver({ from: r.user.id, to: r.rideshareDriver.reviewedById }),
    ridesRequested: r.many.ride({ from: r.user.id, to: r.ride.riderId }),
    ridesDriven: r.many.ride({ from: r.user.id, to: r.ride.driverId }),
    rideMessages: r.many.rideMessage({ from: r.user.id, to: r.rideMessage.senderId }),
    rideSavedPlaces: r.many.rideSavedPlace({ from: r.user.id, to: r.rideSavedPlace.userId }),
    homeListings: r.many.homeListing({ from: r.user.id, to: r.homeListing.authorId }),
    homeFavorites: r.many.homeFavorite({ from: r.user.id, to: r.homeFavorite.userId }),
    homeWatches: r.many.homeWatch({ from: r.user.id, to: r.homeWatch.userId }),
    medTrackerCycles: r.many.medTrackerCycle({ from: r.user.id, to: r.medTrackerCycle.userId }),
    medSchoolLists: r.many.medSchoolList({ from: r.user.id, to: r.medSchoolList.userId }),
    medUserPrefs: r.one.medUserPrefs({ from: r.user.id, to: r.medUserPrefs.userId }),
    medQaLimitRequests: r.many.medQaLimitRequest({ from: r.user.id, to: r.medQaLimitRequest.userId }),
    medApplicantProfile: r.one.medApplicantProfile({ from: r.user.id, to: r.medApplicantProfile.userId }),
    media: r.many.media({ from: r.user.id, to: r.media.userId }),
    passkeys: r.many.passkey({ from: r.user.id, to: r.passkey.userId }),
    twoFactor: r.one.twoFactor({ from: r.user.id, to: r.twoFactor.userId }),
    oauthClients: r.many.oauthClient({ from: r.user.id, to: r.oauthClient.userId }),
    oauthRefreshTokens: r.many.oauthRefreshToken({ from: r.user.id, to: r.oauthRefreshToken.userId }),
    oauthAccessTokens: r.many.oauthAccessToken({ from: r.user.id, to: r.oauthAccessToken.userId }),
    oauthConsents: r.many.oauthConsent({ from: r.user.id, to: r.oauthConsent.userId }),
    hostedWorlds: r.many.hostedWorld({ from: r.user.id, to: r.hostedWorld.ownerId }),
    hostedWorldMembers: r.many.hostedWorldMember({ from: r.user.id, to: r.hostedWorldMember.userId }),
    hostedWorldSaves: r.many.hostedWorldSave({ from: r.user.id, to: r.hostedWorldSave.byId }),
    cloudSaves: r.many.cloudSave({ from: r.user.id, to: r.cloudSave.userId }),
    harbours: r.many.harbour({ from: r.user.id, to: r.harbour.ownerId }),
    pushSubscriptions: r.many.pushSubscription({ from: r.user.id, to: r.pushSubscription.userId }),
    discordWatchAlerts: r.many.discordWatchAlert({ from: r.user.id, to: r.discordWatchAlert.userId }),
    referralsMade: r.many.referral({ from: r.user.id, to: r.referral.referrerId }),
    referralReceived: r.one.referral({ from: r.user.id, to: r.referral.refereeId }),
    notificationPreference: r.one.notificationPreference({ from: r.user.id, to: r.notificationPreference.userId }),
    emailCampaignsSent: r.many.emailCampaign({ from: r.user.id, to: r.emailCampaign.authorId }),
    emailCampaignReceipts: r.many.emailCampaignRecipient({ from: r.user.id, to: r.emailCampaignRecipient.userId }),
    emailDeliveries: r.many.emailDelivery({ from: r.user.id, to: r.emailDelivery.userId }),
    appearancePreference: r.one.appearancePreference({ from: r.user.id, to: r.appearancePreference.userId }),
    layoutPreference: r.one.layoutPreference({ from: r.user.id, to: r.layoutPreference.userId }),
    bingoSets: r.many.bingoSet({ from: r.user.id, to: r.bingoSet.userId }),
    bingoSetShares: r.many.bingoSetMember({ from: r.user.id, to: r.bingoSetMember.userId }),
    keyboardPreference: r.one.keyboardPreference({ from: r.user.id, to: r.keyboardPreference.userId }),
    creatorTiers: r.many.creatorTier({ from: r.user.id, to: r.creatorTier.creatorId }),
    groupCallMessages: r.many.groupCallMessage({ from: r.user.id, to: r.groupCallMessage.userId }),
    eventsHostedV2: r.many.event({ from: r.user.id, to: r.event.hostId }),
    rsvps: r.many.rsvp({ from: r.user.id, to: r.rsvp.userId }),
    gameReplays: r.many.gameReplay({ from: r.user.id, to: r.gameReplay.userId }),
    listingsSold: r.many.listing({ from: r.user.id, to: r.listing.sellerId }),
    listingsBought: r.many.listing({ from: r.user.id, to: r.listing.buyerId }),
    listingPurchases: r.many.listingPurchase({ from: r.user.id, to: r.listingPurchase.buyerId }),
    sharedMoments: r.many.sharedMoment({ from: r.user.id, to: r.sharedMoment.userId }),
    reminders: r.many.reminder({ from: r.user.id, to: r.reminder.userId }),
    guestbookOwned: r.many.guestbookEntry({ from: r.user.id, to: r.guestbookEntry.ownerId }),
    guestbookSigned: r.many.guestbookEntry({ from: r.user.id, to: r.guestbookEntry.authorId }),
    saveFolders: r.many.saveFolder({ from: r.user.id, to: r.saveFolder.userId }),
    savedItems: r.many.savedItem({ from: r.user.id, to: r.savedItem.userId }),
    historyEntries: r.many.historyEntry({ from: r.user.id, to: r.historyEntry.userId }),
    contentAwardsGiven: r.many.contentAward({ from: r.user.id, to: r.contentAward.giverId }),
    wishlistEntries: r.many.wishlistEntry({ from: r.user.id, to: r.wishlistEntry.userId }),
    closeFriendsOwned: r.many.closeFriend({ from: r.user.id, to: r.closeFriend.ownerId }),
    closeFriendOf: r.many.closeFriend({ from: r.user.id, to: r.closeFriend.memberId }),
    feedSignals: r.many.feedSignal({ from: r.user.id, to: r.feedSignal.userId }),
    gameReviews: r.many.gameReview({ from: r.user.id, to: r.gameReview.userId }),
    gameReviewVotes: r.many.gameReviewVote({ from: r.user.id, to: r.gameReviewVote.userId }),
    gameGuides: r.many.gameGuide({ from: r.user.id, to: r.gameGuide.authorId }),
    userThemes: r.many.userTheme({ from: r.user.id, to: r.userTheme.authorId }),
    profileLayout: r.one.profileLayout({ from: r.user.id, to: r.profileLayout.userId }),
    emojiPacks: r.many.emojiPack({ from: r.user.id, to: r.emojiPack.ownerId }),
    bulkOperations: r.many.bulkOperation({ from: r.user.id, to: r.bulkOperation.userId }),
    recoveryCodes: r.many.recoveryCode({ from: r.user.id, to: r.recoveryCode.userId }),
    trustedContacts: r.many.trustedContact({ from: r.user.id, to: r.trustedContact.userId }),
    trustedFor: r.many.trustedContact({ from: r.user.id, to: r.trustedContact.contactId }),
    recoveryRequests: r.many.recoveryRequest({ from: r.user.id, to: r.recoveryRequest.userId }),
    messageHides: r.many.directMessageHide({ from: r.user.id, to: r.directMessageHide.userId }),
    typingKeyStats: r.many.rmhTypeKeyStat({ from: r.user.id, to: r.rmhTypeKeyStat.userId }),
    typingLessons: r.many.rmhTypeLessonProgress({ from: r.user.id, to: r.rmhTypeLessonProgress.userId }),
    typingDaily: r.many.rmhTypeDailyEntry({ from: r.user.id, to: r.rmhTypeDailyEntry.userId }),
    profileLinks: r.many.profileLink({ from: r.user.id, to: r.profileLink.userId }),
    handleChanges: r.many.handleChange({ from: r.user.id, to: r.handleChange.userId }),
    securityEvents: r.many.securityEvent({ from: r.user.id, to: r.securityEvent.userId }),
    speedrunEntries: r.many.speedrunEntry({ from: r.user.id, to: r.speedrunEntry.userId }),
    ladderAnswers: r.one.ladderAnswerBank({ from: r.user.id, to: r.ladderAnswerBank.userId }),
    emojiPackSubs: r.many.emojiPackSubscription({ from: r.user.id, to: r.emojiPackSubscription.userId }),
    callsPlaced: r.many.call({ from: r.user.id, to: r.call.callerId }),
    callsReceived: r.many.call({ from: r.user.id, to: r.call.calleeId }),
    groupCallsHosted: r.many.groupCall({ from: r.user.id, to: r.groupCall.hostId }),
    groupCalls: r.many.groupCallParticipant({ from: r.user.id, to: r.groupCallParticipant.userId }),
    aiUsage: r.many.aiUsage({ from: r.user.id, to: r.aiUsage.userId }),
    activities: r.many.activity({ from: r.user.id, to: r.activity.userId }),
    gameStats: r.many.gameStat({ from: r.user.id, to: r.gameStat.userId }),
    playLimits: r.one.userPlayLimits({ from: r.user.id, to: r.userPlayLimits.userId }),
    rebarReservations: r.many.rebarReservation({ from: r.user.id, to: r.rebarReservation.userId }),
    seasonRatings: r.many.rankedSeasonRating({ from: r.user.id, to: r.rankedSeasonRating.userId }),
    gameAssists: r.one.gameAssistPreference({ from: r.user.id, to: r.gameAssistPreference.userId }),
    memories: r.many.memberMemory({ from: r.user.id, to: r.memberMemory.userId }),
    computeGrants: r.many.computeGrant({ from: r.user.id, to: r.computeGrant.userId }),
    vibePages: r.many.vibePage({ from: r.user.id, to: r.vibePage.ownerId }),
    buildGrants: r.many.buildGrant({ from: r.user.id, to: r.buildGrant.userId }),
    heldNotifications: r.many.heldNotification({ from: r.user.id, to: r.heldNotification.userId }),
    conversationPrefs: r.many.conversationPref({ from: r.user.id, to: r.conversationPref.userId }),
    idempotencyKeys: r.many.siteIdempotencyKey({ from: r.user.id, to: r.siteIdempotencyKey.userId }),
    featureRequests: r.many.featureRequest({ from: r.user.id, to: r.featureRequest.authorId }),
    featureRequestVotes: r.many.featureRequestVote({ from: r.user.id, to: r.featureRequestVote.userId }),
    remixEdges: r.many.remixEdge({ from: r.user.id, to: r.remixEdge.authorId }),
    pools: r.many.pool({ from: r.user.id, to: r.pool.creatorId }),
    poolContributions: r.many.poolContribution({ from: r.user.id, to: r.poolContribution.userId }),
    communityPageRevisions: r.many.communityPageRevision({ from: r.user.id, to: r.communityPageRevision.editorId }),
    kaikaiDebtEntries: r.many.kaikaiDebtEntry({ from: r.user.id, to: r.kaikaiDebtEntry.addedById }),
    kaikaiDebtsOwed: r.many.kaikaiDebtEntry({ from: r.user.id, to: r.kaikaiDebtEntry.creditorId }),
    rmhboxPacks: r.many.rmhboxPack({ from: r.user.id, to: r.rmhboxPack.ownerId }),
    rmhboxPackReports: r.many.rmhboxPackReport({ from: r.user.id, to: r.rmhboxPackReport.reporterId }),
    connectionsGrids: r.many.connectionsGrid({ from: r.user.id, to: r.connectionsGrid.authorId }),
    connectionsPlays: r.many.connectionsPlay({ from: r.user.id, to: r.connectionsPlay.userId }),
    studioChallengeEntries: r.many.studioChallengeEntry({ from: r.user.id, to: r.studioChallengeEntry.userId }),
    studioChallengeVotes: r.many.studioChallengeVote({ from: r.user.id, to: r.studioChallengeVote.voterId }),
    ndwLivery: r.one.ndwLivery({ from: r.user.id, to: r.ndwLivery.userId }),
    canvasPlacements: r.many.canvasPlacement({ from: r.user.id, to: r.canvasPlacement.userId }),
    canvasCooldowns: r.many.canvasCooldown({ from: r.user.id, to: r.canvasCooldown.userId }),
    contextNotes: r.many.contextNote({ from: r.user.id, to: r.contextNote.authorId }),
    contextNoteRatings: r.many.contextNoteRating({ from: r.user.id, to: r.contextNoteRating.raterId }),
    huntProgress: r.many.huntProgress({ from: r.user.id, to: r.huntProgress.userId }),
    fortuneCookies: r.many.fortuneCookie({ from: r.user.id, to: r.fortuneCookie.userId }),
    photoNominations: r.many.photoNomination({ from: r.user.id, to: r.photoNomination.userId }),
    photoVotes: r.many.photoVote({ from: r.user.id, to: r.photoVote.userId }),
    translationSuggestions: r.many.translationSuggestion({ from: r.user.id, to: r.translationSuggestion.userId }),
    hornTableRead: r.one.gabrielsHornTableRead({ from: r.user.id, to: r.gabrielsHornTableRead.userId }),
    velumContractsMade: r.many.velumContract({ from: r.user.id, to: r.velumContract.creatorId }),
    velumContractsHeld: r.many.velumContract({ from: r.user.id, to: r.velumContract.holderId }),
    versecraftSeedListings: r.many.versecraftSeedListing({ from: r.user.id, to: r.versecraftSeedListing.authorId }),
    versecraftSeedRatings: r.many.versecraftSeedRating({ from: r.user.id, to: r.versecraftSeedRating.userId }),
    nightrailTricks: r.many.nightrailTrick({ from: r.user.id, to: r.nightrailTrick.authorId }),
    nightrailTrickVotes: r.many.nightrailTrickVote({ from: r.user.id, to: r.nightrailTrickVote.userId }),
    translationVotes: r.many.translationVote({ from: r.user.id, to: r.translationVote.userId }),
    ladderReferralOffers: r.many.ladderReferralOffer({ from: r.user.id, to: r.ladderReferralOffer.userId }),
    ladderReferralRequests: r.many.ladderReferralRequest({ from: r.user.id, to: r.ladderReferralRequest.applicantId }),
    ladderInterviewReports: r.many.ladderInterviewReport({ from: r.user.id, to: r.ladderInterviewReport.userId }),
    homeRoommateProfile: r.one.homeRoommateProfile({ from: r.user.id, to: r.homeRoommateProfile.userId }),
    devRecipes: r.many.devRecipe({ from: r.user.id, to: r.devRecipe.userId }),
    noticeDismissals: r.many.targetedNoticeDismissal({ from: r.user.id, to: r.targetedNoticeDismissal.userId }),
    experimentExposures: r.many.experimentExposure({ from: r.user.id, to: r.experimentExposure.userId }),
    studyPlans: r.many.studyPlan({ from: r.user.id, to: r.studyPlan.userId }),
    calcNotebooks: r.many.calcNotebook({ from: r.user.id, to: r.calcNotebook.userId }),
    marathonLists: r.many.marathonList({ from: r.user.id, to: r.marathonList.userId }),
    pileOnGuards: r.many.pileOnGuard({ from: r.user.id, to: r.pileOnGuard.authorId }),
    predictionComments: r.many.predictionComment({ from: r.user.id, to: r.predictionComment.userId }),
    electionRooms: r.many.electionRoom({ from: r.user.id, to: r.electionRoom.ownerId }),
    electionLeaguesOwned: r.many.electionLeague({ from: r.user.id, to: r.electionLeague.ownerId }),
    electionLeagueMemberships: r.many.electionLeagueMember({ from: r.user.id, to: r.electionLeagueMember.userId }),
    arcadeSeedRuns: r.many.arcadeSeedRun({ from: r.user.id, to: r.arcadeSeedRun.userId }),
    gamePlayStatuses: r.many.gamePlayStatus({ from: r.user.id, to: r.gamePlayStatus.userId }),
    achievementTips: r.many.achievementTip({ from: r.user.id, to: r.achievementTip.userId }),
    achievementTipVotes: r.many.achievementTipVote({ from: r.user.id, to: r.achievementTipVote.userId }),
    arcadeRivals: r.many.arcadeRival({ from: r.user.id, to: r.arcadeRival.userId }),
    arcadeRivalOf: r.many.arcadeRival({ from: r.user.id, to: r.arcadeRival.rivalUserId }),
    rmhtubeTimedComments: r.many.rmhTubeTimedComment({ from: r.user.id, to: r.rmhTubeTimedComment.userId }),
    rmhtubeWatchLater: r.many.rmhTubeWatchLater({ from: r.user.id, to: r.rmhTubeWatchLater.userId }),
    rmhtubeCommentaryTracks: r.many.rmhTubeCommentaryTrack({ from: r.user.id, to: r.rmhTubeCommentaryTrack.userId }),
    birthday: r.one.userBirthday({ from: r.user.id, to: r.userBirthday.userId }),
    adventClaims: r.many.adventClaim({ from: r.user.id, to: r.adventClaim.userId }),
    giftExchangesOrganised: r.many.giftExchange({ from: r.user.id, to: r.giftExchange.organizerId }),
    giftExchangeMemberships: r.many.giftExchangeMember({ from: r.user.id, to: r.giftExchangeMember.userId }),
    giftExchangeRecipientOf: r.many.giftExchangeMember({ from: r.user.id, to: r.giftExchangeMember.recipientId }),
    kudosSent: r.many.kudos({ from: r.user.id, to: r.kudos.fromId }),
    kudosReceived: r.many.kudos({ from: r.user.id, to: r.kudos.toId }),
    customFeeds: r.many.customFeed({ from: r.user.id, to: r.customFeed.ownerId }),
    customFeedSubscriptions: r.many.customFeedSubscription({ from: r.user.id, to: r.customFeedSubscription.userId }),
    customFeedMemberships: r.many.customFeedMember({ from: r.user.id, to: r.customFeedMember.userId }),
    memoriesOptIn: r.one.memoriesOptIn({ from: r.user.id, to: r.memoriesOptIn.userId }),
    keywordAlertHits: r.many.keywordAlertHit({ from: r.user.id, to: r.keywordAlertHit.userId }),
    watches: r.many.watch({ from: r.user.id, to: r.watch.userId }),
    communityOnboardingAnswers: r.many.communityOnboardingAnswer({
      from: r.user.id,
      to: r.communityOnboardingAnswer.userId,
    }),
    communityModItems: r.many.communityModItem({ from: r.user.id, to: r.communityModItem.authorId }),
    communityChallengeEntries: r.many.communityChallengeEntry({
      from: r.user.id,
      to: r.communityChallengeEntry.userId,
    }),
    bracketPicks: r.many.bracketPick({ from: r.user.id, to: r.bracketPick.userId }),
    gameJamsCreated: r.many.gameJam({ from: r.user.id, to: r.gameJam.createdById }),
    gameJamEntries: r.many.gameJamEntry({ from: r.user.id, to: r.gameJamEntry.userId }),
    gameJamRatings: r.many.gameJamRating({ from: r.user.id, to: r.gameJamRating.raterId }),
    friendlyChallengesSent: r.many.friendlyChallenge({ from: r.user.id, to: r.friendlyChallenge.challengerId }),
    friendlyChallengesReceived: r.many.friendlyChallenge({ from: r.user.id, to: r.friendlyChallenge.opponentId }),
    communityChallengeVotes: r.many.communityChallengeVote({ from: r.user.id, to: r.communityChallengeVote.userId }),
    communityCensusAnswered: r.many.communityCensusParticipant({
      from: r.user.id,
      to: r.communityCensusParticipant.userId,
    }),
    readingHighlights: r.many.readingHighlight({ from: r.user.id, to: r.readingHighlight.userId }),
    readingGoals: r.many.readingGoal({ from: r.user.id, to: r.readingGoal.userId }),
    readingShelfEntries: r.many.readingShelfEntry({ from: r.user.id, to: r.readingShelfEntry.userId }),
    readingPrefs: r.one.readingPrefs({ from: r.user.id, to: r.readingPrefs.userId }),
    glossaryTermsCreated: r.many.glossaryTerm({ from: r.user.id, to: r.glossaryTerm.createdById }),
    newsStoriesCreated: r.many.newsStory({ from: r.user.id, to: r.newsStory.createdById }),
    readingSubscriptions: r.many.readingSubscription({ from: r.user.id, to: r.readingSubscription.userId }),
    communityContributorScores: r.many.communityContributorScore({
      from: r.user.id,
      to: r.communityContributorScore.userId,
    }),
    availabilityPolls: r.many.availabilityPoll({ from: r.user.id, to: r.availabilityPoll.creatorId }),
    availabilityResponses: r.many.availabilityPollResponse({ from: r.user.id, to: r.availabilityPollResponse.userId }),
    availabilityInvites: r.many.availabilityPollInvitee({ from: r.user.id, to: r.availabilityPollInvitee.userId }),
    officeHoursConfig: r.one.officeHoursConfig({ from: r.user.id, to: r.officeHoursConfig.userId }),
    calendarFeed: r.one.calendarFeed({ from: r.user.id, to: r.calendarFeed.userId }),
    studyBuddyRequests: r.many.studyBuddyRequest({ from: r.user.id, to: r.studyBuddyRequest.userId }),
    studyBuddyMatchesA: r.many.studyBuddyMatch({ from: r.user.id, to: r.studyBuddyMatch.userAId }),
    studyBuddyMatchesB: r.many.studyBuddyMatch({ from: r.user.id, to: r.studyBuddyMatch.userBId }),
    qotdPromptsCreated: r.many.qotdPrompt({ from: r.user.id, to: r.qotdPrompt.createdById }),
    qotdAnswers: r.many.qotdAnswer({ from: r.user.id, to: r.qotdAnswer.userId }),
    postSeries: r.many.postSeries({ from: r.user.id, to: r.postSeries.userId }),
    postSeriesFollows: r.many.postSeriesFollow({ from: r.user.id, to: r.postSeriesFollow.userId }),
    postAutoDelete: r.one.postAutoDelete({ from: r.user.id, to: r.postAutoDelete.userId }),
    chatFolders: r.many.chatFolder({ from: r.user.id, to: r.chatFolder.userId }),
    chatPins: r.many.chatPin({ from: r.user.id, to: r.chatPin.pinnedById }),
    rmharkTakeVotes: r.many.rMHarkTakeVote({ from: r.user.id, to: r.rMHarkTakeVote.userId }),
    savingsGoals: r.many.savingsGoal({ from: r.user.id, to: r.savingsGoal.userId }),
    loadoutPresets: r.many.loadoutPreset({ from: r.user.id, to: r.loadoutPreset.userId }),
    communityGoalPledges: r.many.communityGoalPledge({ from: r.user.id, to: r.communityGoalPledge.userId }),
    scheduledGiftsSent: r.many.scheduledGift({ from: r.user.id, to: r.scheduledGift.senderId }),
    scheduledGiftsReceived: r.many.scheduledGift({ from: r.user.id, to: r.scheduledGift.recipientId }),
    profilePlus: r.one.profilePlus({ from: r.user.id, to: r.profilePlus.userId }),
    stampsCreated: r.many.stamp({ from: r.user.id, to: r.stamp.creatorId }),
    profileStamps: r.many.profileStamp({ from: r.user.id, to: r.profileStamp.userId }),
    webringsOwned: r.many.webring({ from: r.user.id, to: r.webring.ownerId }),
    webringMemberships: r.many.webringMember({ from: r.user.id, to: r.webringMember.userId }),
    endorsementsGiven: r.many.skillEndorsement({ from: r.user.id, to: r.skillEndorsement.endorserId }),
    endorsementsReceived: r.many.skillEndorsement({ from: r.user.id, to: r.skillEndorsement.targetId }),
    gamePlaytime: r.many.gamePlaytime({ from: r.user.id, to: r.gamePlaytime.userId }),
    gamePlaytimeDays: r.many.gamePlaytimeDay({ from: r.user.id, to: r.gamePlaytimeDay.userId }),
    userCards: r.many.userCard({ from: r.user.id, to: r.userCard.userId }),
    cardDrops: r.many.cardDrop({ from: r.user.id, to: r.cardDrop.userId }),
    gameBadges: r.many.gameBadge({ from: r.user.id, to: r.gameBadge.userId }),
    cardBuyOrders: r.many.cardBuyOrder({ from: r.user.id, to: r.cardBuyOrder.buyerId }),
    gameCollectionItems: r.many.gameCollectionItem({ from: r.user.id, to: r.gameCollectionItem.userId }),
    gameProfileShowcase: r.one.gameProfileShowcase({ from: r.user.id, to: r.gameProfileShowcase.userId }),
    userGems: r.one.userGems({ from: r.user.id, to: r.userGems.userId }),
    gemEntries: r.many.gemEntry({ from: r.user.id, to: r.gemEntry.userId }),
    cardTradesSent: r.many.cardTrade({ from: r.user.id, to: r.cardTrade.fromId }),
    cardTradesReceived: r.many.cardTrade({ from: r.user.id, to: r.cardTrade.toId }),
    gameThreads: r.many.gameThread({ from: r.user.id, to: r.gameThread.authorId }),
    gameThreadPosts: r.many.gameThreadPost({ from: r.user.id, to: r.gameThreadPost.authorId }),
    musicPracticeEntries: r.many.musicPracticeEntry({ from: r.user.id, to: r.musicPracticeEntry.userId }),
    moderatorNotesAbout: r.many.moderatorNote({ from: r.user.id, to: r.moderatorNote.subjectId }),
    moderatorNotesWritten: r.many.moderatorNote({ from: r.user.id, to: r.moderatorNote.authorId }),
    rmhTubeRoomRsvps: r.many.rmhTubeRoomRsvp({ from: r.user.id, to: r.rmhTubeRoomRsvp.userId }),
    rmhTubeSubtitles: r.many.rmhTubeSubtitle({ from: r.user.id, to: r.rmhTubeSubtitle.addedById }),
    gameFollows: r.many.gameFollow({ from: r.user.id, to: r.gameFollow.userId }),
    scheduledChatMessages: r.many.scheduledChatMessage({ from: r.user.id, to: r.scheduledChatMessage.senderId }),
    ladderOffers: r.many.ladderOffer({ from: r.user.id, to: r.ladderOffer.userId }),
    coinAdjustments: r.many.coinAdjustment({ from: r.user.id, to: r.coinAdjustment.userId }),
    coinAdjustmentsMade: r.many.coinAdjustment({ from: r.user.id, to: r.coinAdjustment.adminId }),
    readerMarks: r.many.libraryReaderMark({ from: r.user.id, to: r.libraryReaderMark.userId }),
    rmhboxPresets: r.many.rmhboxSettingsPreset({ from: r.user.id, to: r.rmhboxSettingsPreset.userId }),
    messageRequestsSent: r.many.messageRequest({ from: r.user.id, to: r.messageRequest.senderId }),
    messageRequestsReceived: r.many.messageRequest({ from: r.user.id, to: r.messageRequest.recipientId }),
    handoversOffered: r.many.communityHandover({ from: r.user.id, to: r.communityHandover.fromId }),
    handoversReceived: r.many.communityHandover({ from: r.user.id, to: r.communityHandover.toId }),
    gamePersonalBests: r.many.gamePersonalBest({ from: r.user.id, to: r.gamePersonalBest.userId }),
    eventCohosts: r.many.eventCohost({ from: r.user.id, to: r.eventCohost.userId }),
    studioProjects: r.many.studioProject({ from: r.user.id, to: r.studioProject.userId }),
    repostMutesMade: r.many.repostMute({ from: r.user.id, to: r.repostMute.userId }),
    repostMutesReceived: r.many.repostMute({ from: r.user.id, to: r.repostMute.targetId }),
    savedReplies: r.many.savedReply({ from: r.user.id, to: r.savedReply.userId }),
    jamTeamMemberships: r.many.gameJamTeamMember({ from: r.user.id, to: r.gameJamTeamMember.userId }),
    flashcardReminder: r.one.flashcardReminder({ from: r.user.id, to: r.flashcardReminder.userId }),
    communityBansAbout: r.many.communityBan({ from: r.user.id, to: r.communityBan.userId }),
    jamFeedbackWritten: r.many.gameJamFeedback({ from: r.user.id, to: r.gameJamFeedback.authorId }),
    chatInvitesCreated: r.many.chatInvite({ from: r.user.id, to: r.chatInvite.createdById }),
    buildCommentsHidden: r.many.buildComment({ from: r.user.id, to: r.buildComment.hiddenById }),
    awayMessage: r.one.awayMessage({ from: r.user.id, to: r.awayMessage.userId }),
    chatMentions: r.many.chatMention({ from: r.user.id, to: r.chatMention.userId }),
    jamThemeVotes: r.many.gameJamThemeVote({ from: r.user.id, to: r.gameJamThemeVote.userId }),
    deckFolders: r.many.deckFolder({ from: r.user.id, to: r.deckFolder.userId }),
    readingTimeDays: r.many.readingTimeDay({ from: r.user.id, to: r.readingTimeDay.userId }),
    rmhTubeWatchDays: r.many.rmhTubeWatchDay({ from: r.user.id, to: r.rmhTubeWatchDay.userId }),
    recurringThreads: r.many.communityRecurringThread({ from: r.user.id, to: r.communityRecurringThread.createdById }),
    rmhTypeGhosts: r.many.rmhTypeGhost({ from: r.user.id, to: r.rmhTypeGhost.userId }),
    sweepsAsSubject: r.many.moderationSweep({ from: r.user.id, to: r.moderationSweep.subjectId }),
    sweepsAsAdmin: r.many.moderationSweep({ from: r.user.id, to: r.moderationSweep.adminId }),
    communityPins: r.many.communityPinnedPost({ from: r.user.id, to: r.communityPinnedPost.pinnedById }),
    syncTombstones: r.many.syncTombstone({ from: r.user.id, to: r.syncTombstone.userId }),
    deletionHold: r.one.deletionHold({ from: r.user.id, to: r.deletionHold.userId }),
    deckSuggestions: r.many.deckSuggestion({ from: r.user.id, to: r.deckSuggestion.suggesterId }),
    rmhTypeTexts: r.many.rmhTypeText({ from: r.user.id, to: r.rmhTypeText.userId }),
    rmhTypeTextRuns: r.many.rmhTypeTextRun({ from: r.user.id, to: r.rmhTypeTextRun.userId }),
    buildIssuesReported: r.many.buildIssue({ from: r.user.id, to: r.buildIssue.reporterId }),
    buildIssueVotes: r.many.buildIssueVote({ from: r.user.id, to: r.buildIssueVote.userId }),
    rmhCharacterPartiesRun: r.many.rmhCharacterParty({ from: r.user.id, to: r.rmhCharacterParty.ownerId }),
    rmhCharacterPartyMemberships: r.many.rmhCharacterPartyMember({
      from: r.user.id,
      to: r.rmhCharacterPartyMember.userId,
    }),
    lightsOutBoards: r.many.lightsOutBoard({ from: r.user.id, to: r.lightsOutBoard.authorId }),
    lightsOutBoardPlays: r.many.lightsOutBoardPlay({ from: r.user.id, to: r.lightsOutBoardPlay.userId }),
    studioProjectShares: r.many.studioProjectShare({ from: r.user.id, to: r.studioProjectShare.userId }),
    readAlongsStarted: r.many.readAlong({ from: r.user.id, to: r.readAlong.createdById }),
    readAlongReaders: r.many.readAlongReader({ from: r.user.id, to: r.readAlongReader.userId }),
    deckEditorOf: r.many.deckEditor({ from: r.user.id, to: r.deckEditor.userId }),
    deckEditorInvites: r.many.deckEditor({ from: r.user.id, to: r.deckEditor.invitedById }),
    rmhTypeChallengesSent: r.many.rmhTypeChallenge({ from: r.user.id, to: r.rmhTypeChallenge.challengerId }),
    rmhTypeChallengesReceived: r.many.rmhTypeChallenge({ from: r.user.id, to: r.rmhTypeChallenge.opponentId }),
    rmhTypeChallengeOptOut: r.one.rmhTypeChallengeOptOut({ from: r.user.id, to: r.rmhTypeChallengeOptOut.userId }),
    rmhCharacterPartyRolls: r.many.rmhCharacterPartyRoll({ from: r.user.id, to: r.rmhCharacterPartyRoll.userId }),
    deckRatings: r.many.deckRating({ from: r.user.id, to: r.deckRating.userId }),
    ladderOwnJobs: r.many.ladderJob({ from: r.user.id, to: r.ladderJob.ownerId }),
    ladderOwnCompanies: r.many.ladderCompany({ from: r.user.id, to: r.ladderCompany.ownerId }),
    listLeaves: r.many.listLeave({ from: r.user.id, to: r.listLeave.userId }),
    newsStoryFollows: r.many.newsStoryFollow({ from: r.user.id, to: r.newsStoryFollow.userId }),
    dailyPuzzleReports: r.many.dailyPuzzleReport({ from: r.user.id, to: r.dailyPuzzleReport.userId }),
    calcGraphs: r.many.calcGraph({ from: r.user.id, to: r.calcGraph.userId }),
    gameJamThemeSuggestions: r.many.gameJamThemeSuggestion({ from: r.user.id, to: r.gameJamThemeSuggestion.userId }),
    contentRemovals: r.many.contentRemoval({ from: r.user.id, to: r.contentRemoval.authorId }),
    researchSavedWorks: r.many.researchSavedWork({ from: r.user.id, to: r.researchSavedWork.userId }),
    researchHighlights: r.many.researchHighlight({ from: r.user.id, to: r.researchHighlight.userId }),
    researchWatches: r.many.researchWatch({ from: r.user.id, to: r.researchWatch.userId }),
  },
  referral: {
    referrer: r.one.user({ from: r.referral.referrerId, to: r.user.id, optional: false }),
    referee: r.one.user({ from: r.referral.refereeId, to: r.user.id, optional: false }),
  },
  session: {
    user: r.one.user({ from: r.session.userId, to: r.user.id, optional: false }),
  },
  account: {
    user: r.one.user({ from: r.account.userId, to: r.user.id, optional: false }),
  },
  pushSubscription: {
    user: r.one.user({ from: r.pushSubscription.userId, to: r.user.id, optional: false }),
  },
  passkey: {
    user: r.one.user({ from: r.passkey.userId, to: r.user.id, optional: false }),
  },
  twoFactor: {
    user: r.one.user({ from: r.twoFactor.userId, to: r.user.id, optional: false }),
  },
  oauthClient: {
    user: r.one.user({ from: r.oauthClient.userId, to: r.user.id }),
    consents: r.many.oauthConsent({ from: r.oauthClient.clientId, to: r.oauthConsent.clientId }),
  },
  oauthRefreshToken: {
    user: r.one.user({ from: r.oauthRefreshToken.userId, to: r.user.id, optional: false }),
  },
  oauthAccessToken: {
    user: r.one.user({ from: r.oauthAccessToken.userId, to: r.user.id }),
  },
  oauthConsent: {
    user: r.one.user({ from: r.oauthConsent.userId, to: r.user.id }),
    client: r.one.oauthClient({ from: r.oauthConsent.clientId, to: r.oauthClient.clientId, optional: false }),
  },
  hostedWorld: {
    owner: r.one.user({ from: r.hostedWorld.ownerId, to: r.user.id, optional: false }),
    members: r.many.hostedWorldMember({ from: r.hostedWorld.id, to: r.hostedWorldMember.worldId }),
    saves: r.many.hostedWorldSave({ from: r.hostedWorld.id, to: r.hostedWorldSave.worldId }),
  },
  hostedWorldMember: {
    world: r.one.hostedWorld({ from: r.hostedWorldMember.worldId, to: r.hostedWorld.id, optional: false }),
    user: r.one.user({ from: r.hostedWorldMember.userId, to: r.user.id, optional: false }),
  },
  cloudSave: {
    user: r.one.user({ from: r.cloudSave.userId, to: r.user.id, optional: false }),
    versions: r.many.cloudSaveVersion({ from: r.cloudSave.id, to: r.cloudSaveVersion.saveId }),
  },
  harbour: {
    owner: r.one.user({ from: r.harbour.ownerId, to: r.user.id, optional: false }),
    world: r.one.hostedWorld({ from: r.harbour.worldId, to: r.hostedWorld.id }),
  },
  harbourRoute: {
    a: r.one.harbour({ from: r.harbourRoute.aId, to: r.harbour.id, optional: false }),
    b: r.one.harbour({ from: r.harbourRoute.bId, to: r.harbour.id, optional: false }),
  },
  harbourVoyage: {
    from: r.one.harbour({ from: r.harbourVoyage.fromId, to: r.harbour.id }),
    to: r.one.harbour({ from: r.harbourVoyage.toId, to: r.harbour.id }),
  },
  cloudSaveVersion: {
    save: r.one.cloudSave({ from: r.cloudSaveVersion.saveId, to: r.cloudSave.id, optional: false }),
  },
  hostedWorldSave: {
    world: r.one.hostedWorld({ from: r.hostedWorldSave.worldId, to: r.hostedWorld.id, optional: false }),
    by: r.one.user({ from: r.hostedWorldSave.byId, to: r.user.id }),
  },
  userStrike: {
    user: r.one.user({ from: r.userStrike.userId, to: r.user.id, optional: false }),
    admin: r.one.user({ from: r.userStrike.adminId, to: r.user.id, optional: false }),
    appealAdmin: r.one.user({ from: r.userStrike.appealAdminId, to: r.user.id }),
  },
  recoveryCode: {
    user: r.one.user({ from: r.recoveryCode.userId, to: r.user.id, optional: false }),
  },
  trustedContact: {
    user: r.one.user({ from: r.trustedContact.userId, to: r.user.id, optional: false }),
    contact: r.one.user({ from: r.trustedContact.contactId, to: r.user.id, optional: false }),
  },
  recoveryRequest: {
    user: r.one.user({ from: r.recoveryRequest.userId, to: r.user.id, optional: false }),
  },
  handleChange: {
    user: r.one.user({ from: r.handleChange.userId, to: r.user.id, optional: false }),
  },
  securityEvent: {
    user: r.one.user({ from: r.securityEvent.userId, to: r.user.id, optional: false }),
  },
  userPlayLimits: {
    user: r.one.user({ from: r.userPlayLimits.userId, to: r.user.id, optional: false }),
  },
  userBirthday: {
    user: r.one.user({ from: r.userBirthday.userId, to: r.user.id, optional: false }),
  },
  rmhCodeToken: {
    user: r.one.user({ from: r.rmhCodeToken.userId, to: r.user.id, optional: false }),
  },
  userBuild: {
    user: r.one.user({ from: r.userBuild.userId, to: r.user.id, optional: false }),
    category: r.one.buildCategory({ from: r.userBuild.categoryId, to: r.buildCategory.id }),
    versions: r.many.buildVersion({ from: r.userBuild.id, to: r.buildVersion.buildId }),
    grants: r.many.buildGrant({ from: r.userBuild.id, to: r.buildGrant.buildId }),
    tags: r.many.buildTag({ from: r.userBuild.id, to: r.buildTag.buildId }),
    likes: r.many.buildLike({ from: r.userBuild.id, to: r.buildLike.buildId }),
    jamEntries: r.many.gameJamEntry({ from: r.userBuild.id, to: r.gameJamEntry.buildId }),
    comments: r.many.buildComment({ from: r.userBuild.id, to: r.buildComment.buildId }),
    views: r.many.buildView({ from: r.userBuild.id, to: r.buildView.buildId }),
    unlocks: r.many.buildUnlock({ from: r.userBuild.id, to: r.buildUnlock.buildId }),
    screenshots: r.many.buildScreenshot({ from: r.userBuild.id, to: r.buildScreenshot.buildId }),
    issues: r.many.buildIssue({ from: r.userBuild.id, to: r.buildIssue.buildId }),
  },
  buildScreenshot: {
    build: r.one.userBuild({ from: r.buildScreenshot.buildId, to: r.userBuild.id, optional: false }),
  },
  buildUnlock: {
    user: r.one.user({ from: r.buildUnlock.userId, to: r.user.id, optional: false }),
    build: r.one.userBuild({ from: r.buildUnlock.buildId, to: r.userBuild.id, optional: false }),
  },
  buildVersion: {
    build: r.one.userBuild({ from: r.buildVersion.buildId, to: r.userBuild.id, optional: false }),
    manifest: r.one.buildManifestRecord({ from: r.buildVersion.id, to: r.buildManifestRecord.versionId }),
    issuesFound: r.many.buildIssue({ from: r.buildVersion.id, to: r.buildIssue.versionId }),
    issuesFixedIn: r.many.buildIssue({ from: r.buildVersion.id, to: r.buildIssue.fixedInId }),
  },
  buildCategory: {
    builds: r.many.userBuild({ from: r.buildCategory.id, to: r.userBuild.categoryId }),
  },
  buildTag: {
    build: r.one.userBuild({ from: r.buildTag.buildId, to: r.userBuild.id, optional: false }),
  },
  buildLike: {
    build: r.one.userBuild({ from: r.buildLike.buildId, to: r.userBuild.id, optional: false }),
    user: r.one.user({ from: r.buildLike.userId, to: r.user.id, optional: false }),
  },
  buildComment: {
    parent: r.one.buildComment({ from: r.buildComment.parentId, to: r.buildComment.id }),
    replies: r.many.buildComment({ from: r.buildComment.id, to: r.buildComment.parentId }),
    build: r.one.userBuild({ from: r.buildComment.buildId, to: r.userBuild.id, optional: false }),
    user: r.one.user({ from: r.buildComment.userId, to: r.user.id, optional: false }),
    hiddenBy: r.one.user({ from: r.buildComment.hiddenById, to: r.user.id }),
  },
  buildView: {
    build: r.one.userBuild({ from: r.buildView.buildId, to: r.userBuild.id, optional: false }),
    user: r.one.user({ from: r.buildView.userId, to: r.user.id }),
  },
  devRecipe: {
    user: r.one.user({ from: r.devRecipe.userId, to: r.user.id, optional: false }),
  },
  postCodeEmbed: {
    post: r.one.rMHark({ from: r.postCodeEmbed.postId, to: r.rMHark.id, optional: false }),
  },
  buildIssue: {
    build: r.one.userBuild({ from: r.buildIssue.buildId, to: r.userBuild.id, optional: false }),
    reporter: r.one.user({ from: r.buildIssue.reporterId, to: r.user.id, optional: false }),
    version: r.one.buildVersion({ from: r.buildIssue.versionId, to: r.buildVersion.id }),
    fixedIn: r.one.buildVersion({ from: r.buildIssue.fixedInId, to: r.buildVersion.id }),
    duplicateOf: r.one.buildIssue({ from: r.buildIssue.duplicateOfId, to: r.buildIssue.id }),
    duplicates: r.many.buildIssue({ from: r.buildIssue.id, to: r.buildIssue.duplicateOfId }),
    votes: r.many.buildIssueVote({ from: r.buildIssue.id, to: r.buildIssueVote.issueId }),
  },
  buildIssueVote: {
    issue: r.one.buildIssue({ from: r.buildIssueVote.issueId, to: r.buildIssue.id, optional: false }),
    user: r.one.user({ from: r.buildIssueVote.userId, to: r.user.id, optional: false }),
  },
  community: {
    flairsP06: r.many.communityFlair({ from: r.community.id, to: r.communityFlair.communityId }),
    starPostsP06: r.many.communityStarPost({ from: r.community.id, to: r.communityStarPost.communityId }),
    onboardingQsP06: r.many.communityOnboardingQuestion({
      from: r.community.id,
      to: r.communityOnboardingQuestion.communityId,
    }),
    automodRulesP06: r.many.communityAutomodRule({ from: r.community.id, to: r.communityAutomodRule.communityId }),
    modItemsP06: r.many.communityModItem({ from: r.community.id, to: r.communityModItem.communityId }),
    challengesP06: r.many.communityChallenge({ from: r.community.id, to: r.communityChallenge.communityId }),
    censusesP06: r.many.communityCensus({ from: r.community.id, to: r.communityCensus.communityId }),
    contributorScoresP06: r.many.communityContributorScore({
      from: r.community.id,
      to: r.communityContributorScore.communityId,
    }),
    sistersOutP06: r.many.communitySister({ from: r.community.id, to: r.communitySister.communityId }),
    sistersInP06: r.many.communitySister({ from: r.community.id, to: r.communitySister.relatedCommunityId }),
    rules: r.many.communityRule({ from: r.community.id, to: r.communityRule.communityId }),
    modActions: r.many.communityModAction({ from: r.community.id, to: r.communityModAction.communityId }),
    memberEvents: r.many.communityMemberEvent({ from: r.community.id, to: r.communityMemberEvent.communityId }),
    handovers: r.many.communityHandover({ from: r.community.id, to: r.communityHandover.communityId }),
    bans: r.many.communityBan({ from: r.community.id, to: r.communityBan.communityId }),
    memberNotes: r.many.communityMemberNote({ from: r.community.id, to: r.communityMemberNote.communityId }),
    recurringThreads: r.many.communityRecurringThread({
      from: r.community.id,
      to: r.communityRecurringThread.communityId,
    }),
    readAlongs: r.many.readAlong({ from: r.community.id, to: r.readAlong.communityId }),
    createdBy: r.one.user({ from: r.community.createdById, to: r.user.id, optional: false }),
    members: r.many.communityMember({ from: r.community.id, to: r.communityMember.communityId }),
    invites: r.many.communityInvite({ from: r.community.id, to: r.communityInvite.communityId }),
    joinRequests: r.many.communityJoinRequest({ from: r.community.id, to: r.communityJoinRequest.communityId }),
    posts: r.many.rMHark({ from: r.community.id, to: r.rMHark.communityId }),
    announcements: r.many.communityAnnouncement({ from: r.community.id, to: r.communityAnnouncement.communityId }),
    calendarEvents: r.many.event({ from: r.community.id, to: r.event.communityId }),
    communityPages: r.many.communityPage({ from: r.community.id, to: r.communityPage.communityId }),
    groupCalls: r.many.groupCall({ from: r.community.id, to: r.groupCall.communityId }),
    pinnedPosts: r.many.communityPinnedPost({ from: r.community.id, to: r.communityPinnedPost.communityId }),
  },
  communityInvite: {
    community: r.one.community({ from: r.communityInvite.communityId, to: r.community.id, optional: false }),
    createdBy: r.one.user({ from: r.communityInvite.createdById, to: r.user.id, optional: false }),
  },
  communityJoinRequest: {
    community: r.one.community({ from: r.communityJoinRequest.communityId, to: r.community.id, optional: false }),
    user: r.one.user({ from: r.communityJoinRequest.userId, to: r.user.id, optional: false }),
  },
  communityAnnouncement: {
    community: r.one.community({ from: r.communityAnnouncement.communityId, to: r.community.id, optional: false }),
    author: r.one.user({ from: r.communityAnnouncement.authorId, to: r.user.id, optional: false }),
  },
  communityPinnedPost: {
    community: r.one.community({ from: r.communityPinnedPost.communityId, to: r.community.id, optional: false }),
    post: r.one.rMHark({ from: r.communityPinnedPost.postId, to: r.rMHark.id, optional: false }),
    pinnedBy: r.one.user({ from: r.communityPinnedPost.pinnedById, to: r.user.id, optional: false }),
  },
  communityMember: {
    community: r.one.community({ from: r.communityMember.communityId, to: r.community.id, optional: false }),
    user: r.one.user({ from: r.communityMember.userId, to: r.user.id, optional: false }),
  },
  communityPage: {
    community: r.one.community({ from: r.communityPage.communityId, to: r.community.id, optional: false }),
    revisions: r.many.communityPageRevision({ from: r.communityPage.id, to: r.communityPageRevision.pageId }),
  },
  communityPageRevision: {
    page: r.one.communityPage({ from: r.communityPageRevision.pageId, to: r.communityPage.id, optional: false }),
    editor: r.one.user({ from: r.communityPageRevision.editorId, to: r.user.id, optional: false }),
  },
  communityFlair: {
    community: r.one.community({ from: r.communityFlair.communityId, to: r.community.id, optional: false }),
    posts: r.many.communityPostFlair({ from: r.communityFlair.id, to: r.communityPostFlair.flairId }),
  },
  communityPostFlair: {
    post: r.one.rMHark({ from: r.communityPostFlair.postId, to: r.rMHark.id, optional: false }),
    flair: r.one.communityFlair({ from: r.communityPostFlair.flairId, to: r.communityFlair.id, optional: false }),
  },
  communityStarPost: {
    post: r.one.rMHark({ from: r.communityStarPost.postId, to: r.rMHark.id, optional: false }),
    community: r.one.community({ from: r.communityStarPost.communityId, to: r.community.id, optional: false }),
  },
  communityOnboardingQuestion: {
    community: r.one.community({
      from: r.communityOnboardingQuestion.communityId,
      to: r.community.id,
      optional: false,
    }),
    answers: r.many.communityOnboardingAnswer({
      from: r.communityOnboardingQuestion.id,
      to: r.communityOnboardingAnswer.questionId,
    }),
  },
  communityOnboardingAnswer: {
    question: r.one.communityOnboardingQuestion({
      from: r.communityOnboardingAnswer.questionId,
      to: r.communityOnboardingQuestion.id,
      optional: false,
    }),
    user: r.one.user({ from: r.communityOnboardingAnswer.userId, to: r.user.id, optional: false }),
  },
  communityAutomodRule: {
    community: r.one.community({ from: r.communityAutomodRule.communityId, to: r.community.id, optional: false }),
  },
  communityModItem: {
    community: r.one.community({ from: r.communityModItem.communityId, to: r.community.id, optional: false }),
    author: r.one.user({ from: r.communityModItem.authorId, to: r.user.id, optional: false }),
  },
  communityChallenge: {
    community: r.one.community({ from: r.communityChallenge.communityId, to: r.community.id, optional: false }),
    entries: r.many.communityChallengeEntry({
      from: r.communityChallenge.id,
      to: r.communityChallengeEntry.challengeId,
    }),
  },
  communityChallengeEntry: {
    challenge: r.one.communityChallenge({
      from: r.communityChallengeEntry.challengeId,
      to: r.communityChallenge.id,
      optional: false,
    }),
    post: r.one.rMHark({ from: r.communityChallengeEntry.postId, to: r.rMHark.id, optional: false }),
    user: r.one.user({ from: r.communityChallengeEntry.userId, to: r.user.id, optional: false }),
    votes: r.many.communityChallengeVote({ from: r.communityChallengeEntry.id, to: r.communityChallengeVote.entryId }),
  },
  communityChallengeVote: {
    entry: r.one.communityChallengeEntry({
      from: r.communityChallengeVote.entryId,
      to: r.communityChallengeEntry.id,
      optional: false,
    }),
    user: r.one.user({ from: r.communityChallengeVote.userId, to: r.user.id, optional: false }),
  },
  communityCensus: {
    community: r.one.community({ from: r.communityCensus.communityId, to: r.community.id, optional: false }),
  },
  communityCensusParticipant: {
    user: r.one.user({ from: r.communityCensusParticipant.userId, to: r.user.id, optional: false }),
  },
  communityContributorScore: {
    community: r.one.community({ from: r.communityContributorScore.communityId, to: r.community.id, optional: false }),
    user: r.one.user({ from: r.communityContributorScore.userId, to: r.user.id, optional: false }),
  },
  communitySister: {
    community: r.one.community({ from: r.communitySister.communityId, to: r.community.id, optional: false }),
    related: r.one.community({ from: r.communitySister.relatedCommunityId, to: r.community.id, optional: false }),
  },
  qotdPrompt: {
    createdBy: r.one.user({ from: r.qotdPrompt.createdById, to: r.user.id }),
  },
  qotdAnswer: {
    post: r.one.rMHark({ from: r.qotdAnswer.postId, to: r.rMHark.id, optional: false }),
    user: r.one.user({ from: r.qotdAnswer.userId, to: r.user.id, optional: false }),
  },
  qotdThread: {
    post: r.one.rMHark({ from: r.qotdThread.postId, to: r.rMHark.id, optional: false }),
  },
  communityRule: {
    community: r.one.community({ from: r.communityRule.communityId, to: r.community.id, optional: false }),
  },
  communityModAction: {
    community: r.one.community({ from: r.communityModAction.communityId, to: r.community.id, optional: false }),
  },
  communityMemberEvent: {
    community: r.one.community({ from: r.communityMemberEvent.communityId, to: r.community.id, optional: false }),
  },
  communityHandover: {
    community: r.one.community({ from: r.communityHandover.communityId, to: r.community.id, optional: false }),
    from: r.one.user({ from: r.communityHandover.fromId, to: r.user.id, optional: false }),
    to: r.one.user({ from: r.communityHandover.toId, to: r.user.id, optional: false }),
  },
  communityBan: {
    community: r.one.community({ from: r.communityBan.communityId, to: r.community.id, optional: false }),
    user: r.one.user({ from: r.communityBan.userId, to: r.user.id, optional: false }),
  },
  communityMemberNote: {
    community: r.one.community({ from: r.communityMemberNote.communityId, to: r.community.id, optional: false }),
  },
  communityRecurringThread: {
    community: r.one.community({ from: r.communityRecurringThread.communityId, to: r.community.id, optional: false }),
    createdBy: r.one.user({ from: r.communityRecurringThread.createdById, to: r.user.id, optional: false }),
  },
  readAlong: {
    community: r.one.community({ from: r.readAlong.communityId, to: r.community.id, optional: false }),
    createdBy: r.one.user({ from: r.readAlong.createdById, to: r.user.id, optional: false }),
    parts: r.many.readAlongPart({ from: r.readAlong.id, to: r.readAlongPart.readAlongId }),
    readers: r.many.readAlongReader({ from: r.readAlong.id, to: r.readAlongReader.readAlongId }),
  },
  readAlongPart: {
    readAlong: r.one.readAlong({ from: r.readAlongPart.readAlongId, to: r.readAlong.id, optional: false }),
  },
  readAlongReader: {
    readAlong: r.one.readAlong({ from: r.readAlongReader.readAlongId, to: r.readAlong.id, optional: false }),
    user: r.one.user({ from: r.readAlongReader.userId, to: r.user.id, optional: false }),
  },
  eloRating: {
    user: r.one.user({ from: r.eloRating.userId, to: r.user.id, optional: false }),
  },
  rankedChallenge: {
    challenger: r.one.user({ from: r.rankedChallenge.challengerId, to: r.user.id, optional: false }),
    opponent: r.one.user({ from: r.rankedChallenge.opponentId, to: r.user.id, optional: false }),
  },
  wagerMatch: {
    challenger: r.one.user({ from: r.wagerMatch.challengerId, to: r.user.id, optional: false }),
    opponent: r.one.user({ from: r.wagerMatch.opponentId, to: r.user.id }),
    winner: r.one.user({ from: r.wagerMatch.winnerId, to: r.user.id }),
  },
  tournament: {
    createdBy: r.one.user({ from: r.tournament.createdById, to: r.user.id, optional: false }),
    entrants: r.many.tournamentEntrant({ from: r.tournament.id, to: r.tournamentEntrant.tournamentId }),
    matches: r.many.tournamentMatch({ from: r.tournament.id, to: r.tournamentMatch.tournamentId }),
    payouts: r.many.tournamentPayout({ from: r.tournament.id, to: r.tournamentPayout.tournamentId }),
    picks: r.many.bracketPick({ from: r.tournament.id, to: r.bracketPick.tournamentId }),
  },
  tournamentEntrant: {
    tournament: r.one.tournament({ from: r.tournamentEntrant.tournamentId, to: r.tournament.id, optional: false }),
    user: r.one.user({ from: r.tournamentEntrant.userId, to: r.user.id, optional: false }),
    matchesAsA: r.many.tournamentMatch({ from: r.tournamentEntrant.id, to: r.tournamentMatch.entrantAId }),
    matchesAsB: r.many.tournamentMatch({ from: r.tournamentEntrant.id, to: r.tournamentMatch.entrantBId }),
    matchesWon: r.many.tournamentMatch({ from: r.tournamentEntrant.id, to: r.tournamentMatch.winnerEntrantId }),
    picks: r.many.bracketPick({ from: r.tournamentEntrant.id, to: r.bracketPick.entrantId }),
  },
  tournamentMatch: {
    tournament: r.one.tournament({ from: r.tournamentMatch.tournamentId, to: r.tournament.id, optional: false }),
    entrantA: r.one.tournamentEntrant({ from: r.tournamentMatch.entrantAId, to: r.tournamentEntrant.id }),
    entrantB: r.one.tournamentEntrant({ from: r.tournamentMatch.entrantBId, to: r.tournamentEntrant.id }),
    winner: r.one.tournamentEntrant({ from: r.tournamentMatch.winnerEntrantId, to: r.tournamentEntrant.id }),
  },
  tournamentPayout: {
    tournament: r.one.tournament({ from: r.tournamentPayout.tournamentId, to: r.tournament.id, optional: false }),
  },
  speedrunCategory: {
    entries: r.many.speedrunEntry({ from: r.speedrunCategory.id, to: r.speedrunEntry.categoryId }),
  },
  speedrunEntry: {
    category: r.one.speedrunCategory({ from: r.speedrunEntry.categoryId, to: r.speedrunCategory.id, optional: false }),
    user: r.one.user({ from: r.speedrunEntry.userId, to: r.user.id, optional: false }),
  },
  rankedSeasonRating: {
    user: r.one.user({ from: r.rankedSeasonRating.userId, to: r.user.id, optional: false }),
  },
  bracketPick: {
    tournament: r.one.tournament({ from: r.bracketPick.tournamentId, to: r.tournament.id, optional: false }),
    user: r.one.user({ from: r.bracketPick.userId, to: r.user.id, optional: false }),
    entrant: r.one.tournamentEntrant({ from: r.bracketPick.entrantId, to: r.tournamentEntrant.id, optional: false }),
  },
  gameJam: {
    createdBy: r.one.user({ from: r.gameJam.createdById, to: r.user.id, optional: false }),
    entries: r.many.gameJamEntry({ from: r.gameJam.id, to: r.gameJamEntry.jamId }),
    themeCandidates: r.many.gameJamThemeCandidate({ from: r.gameJam.id, to: r.gameJamThemeCandidate.jamId }),
    themeVotes: r.many.gameJamThemeVote({ from: r.gameJam.id, to: r.gameJamThemeVote.jamId }),
    themeSuggestions: r.many.gameJamThemeSuggestion({ from: r.gameJam.id, to: r.gameJamThemeSuggestion.jamId }),
  },
  gameJamThemeCandidate: {
    jam: r.one.gameJam({ from: r.gameJamThemeCandidate.jamId, to: r.gameJam.id, optional: false }),
    votes: r.many.gameJamThemeVote({ from: r.gameJamThemeCandidate.id, to: r.gameJamThemeVote.candidateId }),
  },
  gameJamThemeVote: {
    jam: r.one.gameJam({ from: r.gameJamThemeVote.jamId, to: r.gameJam.id, optional: false }),
    candidate: r.one.gameJamThemeCandidate({
      from: r.gameJamThemeVote.candidateId,
      to: r.gameJamThemeCandidate.id,
      optional: false,
    }),
    user: r.one.user({ from: r.gameJamThemeVote.userId, to: r.user.id, optional: false }),
  },
  gameJamThemeSuggestion: {
    jam: r.one.gameJam({ from: r.gameJamThemeSuggestion.jamId, to: r.gameJam.id, optional: false }),
    user: r.one.user({ from: r.gameJamThemeSuggestion.userId, to: r.user.id, optional: false }),
  },
  gameJamEntry: {
    jam: r.one.gameJam({ from: r.gameJamEntry.jamId, to: r.gameJam.id, optional: false }),
    user: r.one.user({ from: r.gameJamEntry.userId, to: r.user.id, optional: false }),
    build: r.one.userBuild({ from: r.gameJamEntry.buildId, to: r.userBuild.id, optional: false }),
    ratings: r.many.gameJamRating({ from: r.gameJamEntry.id, to: r.gameJamRating.entryId }),
    team: r.many.gameJamTeamMember({ from: r.gameJamEntry.id, to: r.gameJamTeamMember.entryId }),
    feedback: r.many.gameJamFeedback({ from: r.gameJamEntry.id, to: r.gameJamFeedback.entryId }),
  },
  gameJamTeamMember: {
    entry: r.one.gameJamEntry({ from: r.gameJamTeamMember.entryId, to: r.gameJamEntry.id, optional: false }),
    user: r.one.user({ from: r.gameJamTeamMember.userId, to: r.user.id, optional: false }),
  },
  gameJamRating: {
    entry: r.one.gameJamEntry({ from: r.gameJamRating.entryId, to: r.gameJamEntry.id, optional: false }),
    rater: r.one.user({ from: r.gameJamRating.raterId, to: r.user.id, optional: false }),
    feedback: r.one.gameJamFeedback({ from: r.gameJamRating.id, to: r.gameJamFeedback.ratingId }),
  },
  gameJamFeedback: {
    rating: r.one.gameJamRating({ from: r.gameJamFeedback.ratingId, to: r.gameJamRating.id, optional: false }),
    entry: r.one.gameJamEntry({ from: r.gameJamFeedback.entryId, to: r.gameJamEntry.id, optional: false }),
    author: r.one.user({ from: r.gameJamFeedback.authorId, to: r.user.id, optional: false }),
  },
  friendlyChallenge: {
    challenger: r.one.user({ from: r.friendlyChallenge.challengerId, to: r.user.id, optional: false }),
    opponent: r.one.user({ from: r.friendlyChallenge.opponentId, to: r.user.id, optional: false }),
  },
  arcadeRival: {
    user: r.one.user({ from: r.arcadeRival.userId, to: r.user.id, optional: false }),
    rival: r.one.user({ from: r.arcadeRival.rivalUserId, to: r.user.id, optional: false }),
  },
  deadlockStackMember: {
    player: r.one.deadlockPlayer({
      from: r.deadlockStackMember.accountId,
      to: r.deadlockPlayer.accountId,
      optional: false,
    }),
  },
  deadlockPlayer: {
    member: r.one.deadlockStackMember({ from: r.deadlockPlayer.accountId, to: r.deadlockStackMember.accountId }),
    matches: r.many.deadlockPlayerMatch({ from: r.deadlockPlayer.accountId, to: r.deadlockPlayerMatch.accountId }),
  },
  deadlockPlayerMatch: {
    player: r.one.deadlockPlayer({
      from: r.deadlockPlayerMatch.accountId,
      to: r.deadlockPlayer.accountId,
      optional: false,
    }),
  },
  deadlockBuild: {
    owner: r.one.user({ from: r.deadlockBuild.ownerId, to: r.user.id, optional: false }),
    forkOf: r.one.deadlockBuild({ from: r.deadlockBuild.forkOfId, to: r.deadlockBuild.id }),
    forks: r.many.deadlockBuild({ from: r.deadlockBuild.id, to: r.deadlockBuild.forkOfId }),
    saves: r.many.deadlockBuildSave({ from: r.deadlockBuild.id, to: r.deadlockBuildSave.buildId }),
  },
  deadlockBuildSave: {
    user: r.one.user({ from: r.deadlockBuildSave.userId, to: r.user.id, optional: false }),
    build: r.one.deadlockBuild({ from: r.deadlockBuildSave.buildId, to: r.deadlockBuild.id, optional: false }),
  },
  deletionHold: {
    user: r.one.user({ from: r.deletionHold.userId, to: r.user.id, optional: false }),
  },
  developerApiKey: {
    user: r.one.user({ from: r.developerApiKey.userId, to: r.user.id, optional: false }),
    idempotencyKeys: r.many.apiIdempotencyKey({ from: r.developerApiKey.id, to: r.apiIdempotencyKey.keyId }),
    usage: r.many.apiUsageDaily({ from: r.developerApiKey.id, to: r.apiUsageDaily.keyId }),
    refusals: r.many.apiKeyRefusalDaily({ from: r.developerApiKey.id, to: r.apiKeyRefusalDaily.keyId }),
  },
  apiUsageDaily: {
    key: r.one.developerApiKey({ from: r.apiUsageDaily.keyId, to: r.developerApiKey.id, optional: false }),
  },
  apiKeyRefusalDaily: {
    key: r.one.developerApiKey({ from: r.apiKeyRefusalDaily.keyId, to: r.developerApiKey.id, optional: false }),
  },
  apiIdempotencyKey: {
    key: r.one.developerApiKey({ from: r.apiIdempotencyKey.keyId, to: r.developerApiKey.id, optional: false }),
  },
  webhookEndpoint: {
    user: r.one.user({ from: r.webhookEndpoint.userId, to: r.user.id, optional: false }),
    deliveries: r.many.webhookDelivery({ from: r.webhookEndpoint.id, to: r.webhookDelivery.endpointId }),
  },
  webhookDelivery: {
    endpoint: r.one.webhookEndpoint({ from: r.webhookDelivery.endpointId, to: r.webhookEndpoint.id, optional: false }),
  },
  adminAuditLog: {
    admin: r.one.user({ from: r.adminAuditLog.adminId, to: r.user.id, optional: false }),
  },
  bulkOperation: {
    user: r.one.user({ from: r.bulkOperation.userId, to: r.user.id, optional: false }),
  },
  siteIdempotencyKey: {
    user: r.one.user({ from: r.siteIdempotencyKey.userId, to: r.user.id, optional: false }),
  },
  pileOnGuard: {
    author: r.one.user({ from: r.pileOnGuard.authorId, to: r.user.id, optional: false }),
  },
  targetedNotice: {
    dismissals: r.many.targetedNoticeDismissal({ from: r.targetedNotice.id, to: r.targetedNoticeDismissal.noticeId }),
  },
  targetedNoticeDismissal: {
    notice: r.one.targetedNotice({
      from: r.targetedNoticeDismissal.noticeId,
      to: r.targetedNotice.id,
      optional: false,
    }),
    user: r.one.user({ from: r.targetedNoticeDismissal.userId, to: r.user.id, optional: false }),
  },
  experiment: {
    exposures: r.many.experimentExposure({ from: r.experiment.id, to: r.experimentExposure.experimentId }),
  },
  experimentExposure: {
    experiment: r.one.experiment({ from: r.experimentExposure.experimentId, to: r.experiment.id, optional: false }),
    user: r.one.user({ from: r.experimentExposure.userId, to: r.user.id, optional: false }),
  },
  discordWatchAlert: {
    user: r.one.user({ from: r.discordWatchAlert.userId, to: r.user.id, optional: false }),
  },
  doctrineReputation: {
    user: r.one.user({ from: r.doctrineReputation.userId, to: r.user.id, optional: false }),
    ledger: r.many.doctrineReputationLedger({
      from: r.doctrineReputation.id,
      to: r.doctrineReputationLedger.reputationId,
    }),
  },
  doctrineReputationLedger: {
    reputation: r.one.doctrineReputation({
      from: r.doctrineReputationLedger.reputationId,
      to: r.doctrineReputation.id,
      optional: false,
    }),
  },
  doctrinePuzzle: {
    submissions: r.many.doctrinePuzzleSubmission({
      from: r.doctrinePuzzle.id,
      to: r.doctrinePuzzleSubmission.puzzleId,
    }),
  },
  doctrinePuzzleSubmission: {
    puzzle: r.one.doctrinePuzzle({
      from: r.doctrinePuzzleSubmission.puzzleId,
      to: r.doctrinePuzzle.id,
      optional: false,
    }),
    user: r.one.user({ from: r.doctrinePuzzleSubmission.userId, to: r.user.id, optional: false }),
  },
  doctrinePuzzleReplay: {
    user: r.one.user({ from: r.doctrinePuzzleReplay.userId, to: r.user.id, optional: false }),
  },
  doctrineSafehouseContent: {
    reactions: r.many.doctrineReaction({ from: r.doctrineSafehouseContent.id, to: r.doctrineReaction.safehouseId }),
    accessLogs: r.many.doctrineAccessLog({ from: r.doctrineSafehouseContent.id, to: r.doctrineAccessLog.contentId }),
  },
  doctrineAccessLog: {
    user: r.one.user({ from: r.doctrineAccessLog.userId, to: r.user.id, optional: false }),
    content: r.one.doctrineSafehouseContent({
      from: r.doctrineAccessLog.contentId,
      to: r.doctrineSafehouseContent.id,
      optional: false,
    }),
  },
  doctrineDisclosure: {
    reactions: r.many.doctrineReaction({ from: r.doctrineDisclosure.id, to: r.doctrineReaction.disclosureId }),
  },
  doctrineRecruitmentCode: {
    recruiter: r.one.user({ from: r.doctrineRecruitmentCode.recruiterId, to: r.user.id, optional: false }),
  },
  doctrineIncident: {
    timeline: r.many.doctrineIncidentEvent({ from: r.doctrineIncident.id, to: r.doctrineIncidentEvent.incidentId }),
    reports: r.many.doctrineIncidentReport({ from: r.doctrineIncident.id, to: r.doctrineIncidentReport.incidentId }),
    reactions: r.many.doctrineReaction({ from: r.doctrineIncident.id, to: r.doctrineReaction.incidentId }),
  },
  doctrineIncidentEvent: {
    incident: r.one.doctrineIncident({
      from: r.doctrineIncidentEvent.incidentId,
      to: r.doctrineIncident.id,
      optional: false,
    }),
  },
  doctrineIncidentReport: {
    incident: r.one.doctrineIncident({
      from: r.doctrineIncidentReport.incidentId,
      to: r.doctrineIncident.id,
      optional: false,
    }),
    user: r.one.user({ from: r.doctrineIncidentReport.userId, to: r.user.id, optional: false }),
  },
  doctrineReaction: {
    user: r.one.user({ from: r.doctrineReaction.userId, to: r.user.id, optional: false }),
    safehouse: r.one.doctrineSafehouseContent({
      from: r.doctrineReaction.safehouseId,
      to: r.doctrineSafehouseContent.id,
    }),
    disclosure: r.one.doctrineDisclosure({ from: r.doctrineReaction.disclosureId, to: r.doctrineDisclosure.id }),
    incident: r.one.doctrineIncident({ from: r.doctrineReaction.incidentId, to: r.doctrineIncident.id }),
  },
  prediction: {
    creator: r.one.user({ from: r.prediction.creatorId, to: r.user.id }),
    positions: r.many.predictionPosition({ from: r.prediction.id, to: r.predictionPosition.predictionId }),
    seasonMarkets: r.many.predictionSeasonMarket({ from: r.prediction.id, to: r.predictionSeasonMarket.predictionId }),
    comments: r.many.predictionComment({ from: r.prediction.id, to: r.predictionComment.predictionId }),
  },
  predictionPosition: {
    prediction: r.one.prediction({ from: r.predictionPosition.predictionId, to: r.prediction.id, optional: false }),
    user: r.one.user({ from: r.predictionPosition.userId, to: r.user.id, optional: false }),
  },
  creatorMembership: {
    creator: r.one.user({ from: r.creatorMembership.creatorId, to: r.user.id, optional: false }),
    supporter: r.one.user({ from: r.creatorMembership.supporterId, to: r.user.id, optional: false }),
    tier: r.one.creatorTier({ from: r.creatorMembership.tierId, to: r.creatorTier.id }),
  },
  promoClaim: {
    user: r.one.user({ from: r.promoClaim.userId, to: r.user.id, optional: false }),
  },
  giftMembership: {
    user: r.one.user({ from: r.giftMembership.userId, to: r.user.id, optional: false }),
    gifter: r.one.user({ from: r.giftMembership.gifterId, to: r.user.id }),
  },
  userAchievement: {
    user: r.one.user({ from: r.userAchievement.userId, to: r.user.id, optional: false }),
  },
  achievementTrack: {
    user: r.one.user({ from: r.achievementTrack.userId, to: r.user.id, optional: false }),
  },
  cardDrop: {
    user: r.one.user({ from: r.cardDrop.userId, to: r.user.id, optional: false }),
  },
  userGems: {
    user: r.one.user({ from: r.userGems.userId, to: r.user.id, optional: false }),
  },
  gemEntry: {
    user: r.one.user({ from: r.gemEntry.userId, to: r.user.id, optional: false }),
  },
  cardBuyOrder: {
    buyer: r.one.user({ from: r.cardBuyOrder.buyerId, to: r.user.id, optional: false }),
  },
  cardTrade: {
    from: r.one.user({ from: r.cardTrade.fromId, to: r.user.id, optional: false }),
    to: r.one.user({ from: r.cardTrade.toId, to: r.user.id, optional: false }),
    items: r.many.cardTradeItem({ from: r.cardTrade.id, to: r.cardTradeItem.tradeId }),
  },
  cardTradeItem: {
    trade: r.one.cardTrade({ from: r.cardTradeItem.tradeId, to: r.cardTrade.id, optional: false }),
  },
  streak: {
    user: r.one.user({ from: r.streak.userId, to: r.user.id, optional: false }),
  },
  userInventory: {
    user: r.one.user({ from: r.userInventory.userId, to: r.user.id, optional: false }),
  },
  coinTransaction: {
    sender: r.one.user({ from: r.coinTransaction.senderId, to: r.user.id }),
    recipient: r.one.user({ from: r.coinTransaction.recipientId, to: r.user.id }),
  },
  coinAdjustment: {
    user: r.one.user({ from: r.coinAdjustment.userId, to: r.user.id, optional: false }),
    admin: r.one.user({ from: r.coinAdjustment.adminId, to: r.user.id }),
  },
  userQuest: {
    user: r.one.user({ from: r.userQuest.userId, to: r.user.id, optional: false }),
  },
  userSeasonProgress: {
    user: r.one.user({ from: r.userSeasonProgress.userId, to: r.user.id, optional: false }),
  },
  dailyWheelSpin: {
    user: r.one.user({ from: r.dailyWheelSpin.userId, to: r.user.id, optional: false }),
  },
  coinStake: {
    user: r.one.user({ from: r.coinStake.userId, to: r.user.id, optional: false }),
  },
  redemptionRequest: {
    user: r.one.user({ from: r.redemptionRequest.userId, to: r.user.id, optional: false }),
    reviewedBy: r.one.user({ from: r.redemptionRequest.reviewedById, to: r.user.id }),
  },
  creatorTier: {
    creator: r.one.user({ from: r.creatorTier.creatorId, to: r.user.id, optional: false }),
    memberships: r.many.creatorMembership({ from: r.creatorTier.id, to: r.creatorMembership.tierId }),
  },
  listing: {
    seller: r.one.user({ from: r.listing.sellerId, to: r.user.id, optional: false }),
    buyer: r.one.user({ from: r.listing.buyerId, to: r.user.id }),
    purchases: r.many.listingPurchase({ from: r.listing.id, to: r.listingPurchase.listingId }),
  },
  listingPurchase: {
    listing: r.one.listing({ from: r.listingPurchase.listingId, to: r.listing.id, optional: false }),
    buyer: r.one.user({ from: r.listingPurchase.buyerId, to: r.user.id, optional: false }),
  },
  contentAward: {
    giver: r.one.user({ from: r.contentAward.giverId, to: r.user.id, optional: false }),
  },
  wishlistEntry: {
    user: r.one.user({ from: r.wishlistEntry.userId, to: r.user.id, optional: false }),
  },
  aiUsage: {
    user: r.one.user({ from: r.aiUsage.userId, to: r.user.id }),
  },
  pool: {
    creator: r.one.user({ from: r.pool.creatorId, to: r.user.id, optional: false }),
    contributions: r.many.poolContribution({ from: r.pool.id, to: r.poolContribution.poolId }),
  },
  poolContribution: {
    pool: r.one.pool({ from: r.poolContribution.poolId, to: r.pool.id, optional: false }),
    user: r.one.user({ from: r.poolContribution.userId, to: r.user.id, optional: false }),
  },
  kaikaiDebtEntry: {
    addedBy: r.one.user({ from: r.kaikaiDebtEntry.addedById, to: r.user.id }),
    creditor: r.one.user({ from: r.kaikaiDebtEntry.creditorId, to: r.user.id }),
  },
  savingsGoal: {
    user: r.one.user({ from: r.savingsGoal.userId, to: r.user.id, optional: false }),
  },
  communityGoal: {
    pledges: r.many.communityGoalPledge({ from: r.communityGoal.id, to: r.communityGoalPledge.goalId }),
  },
  communityGoalPledge: {
    goal: r.one.communityGoal({ from: r.communityGoalPledge.goalId, to: r.communityGoal.id, optional: false }),
    user: r.one.user({ from: r.communityGoalPledge.userId, to: r.user.id, optional: false }),
  },
  scheduledGift: {
    sender: r.one.user({ from: r.scheduledGift.senderId, to: r.user.id, optional: false }),
    recipient: r.one.user({ from: r.scheduledGift.recipientId, to: r.user.id }),
  },
  giftExchange: {
    organizer: r.one.user({ from: r.giftExchange.organizerId, to: r.user.id, optional: false }),
    members: r.many.giftExchangeMember({ from: r.giftExchange.id, to: r.giftExchangeMember.exchangeId }),
  },
  giftExchangeMember: {
    exchange: r.one.giftExchange({ from: r.giftExchangeMember.exchangeId, to: r.giftExchange.id, optional: false }),
    user: r.one.user({ from: r.giftExchangeMember.userId, to: r.user.id, optional: false }),
    recipient: r.one.user({ from: r.giftExchangeMember.recipientId, to: r.user.id }),
  },
  kudos: {
    from: r.one.user({ from: r.kudos.fromId, to: r.user.id, optional: false }),
    to: r.one.user({ from: r.kudos.toId, to: r.user.id, optional: false }),
  },
  achievementTip: {
    user: r.one.user({ from: r.achievementTip.userId, to: r.user.id, optional: false }),
    vote: r.many.achievementTipVote({ from: r.achievementTip.id, to: r.achievementTipVote.tipId }),
  },
  achievementTipVote: {
    tip: r.one.achievementTip({ from: r.achievementTipVote.tipId, to: r.achievementTip.id, optional: false }),
    user: r.one.user({ from: r.achievementTipVote.userId, to: r.user.id, optional: false }),
  },
  predictionSeason: {
    markets: r.many.predictionSeasonMarket({ from: r.predictionSeason.id, to: r.predictionSeasonMarket.seasonId }),
  },
  predictionSeasonMarket: {
    season: r.one.predictionSeason({
      from: r.predictionSeasonMarket.seasonId,
      to: r.predictionSeason.id,
      optional: false,
    }),
    prediction: r.one.prediction({ from: r.predictionSeasonMarket.predictionId, to: r.prediction.id, optional: false }),
  },
  predictionComment: {
    prediction: r.one.prediction({ from: r.predictionComment.predictionId, to: r.prediction.id, optional: false }),
    user: r.one.user({ from: r.predictionComment.userId, to: r.user.id, optional: false }),
  },
  emailCampaign: {
    author: r.one.user({ from: r.emailCampaign.authorId, to: r.user.id, optional: false }),
    recipients: r.many.emailCampaignRecipient({ from: r.emailCampaign.id, to: r.emailCampaignRecipient.campaignId }),
  },
  emailCampaignRecipient: {
    campaign: r.one.emailCampaign({
      from: r.emailCampaignRecipient.campaignId,
      to: r.emailCampaign.id,
      optional: false,
    }),
    user: r.one.user({ from: r.emailCampaignRecipient.userId, to: r.user.id, optional: false }),
  },
  emailDelivery: {
    user: r.one.user({ from: r.emailDelivery.userId, to: r.user.id, optional: false }),
  },
  event: {
    host: r.one.user({ from: r.event.hostId, to: r.user.id }),
    community: r.one.community({ from: r.event.communityId, to: r.community.id }),
    rsvps: r.many.rsvp({ from: r.event.id, to: r.rsvp.eventId }),
    cohosts: r.many.eventCohost({ from: r.event.id, to: r.eventCohost.eventId }),
    overrides: r.many.eventOccurrenceOverride({ from: r.event.id, to: r.eventOccurrenceOverride.eventId }),
    updates: r.many.eventUpdate({ from: r.event.id, to: r.eventUpdate.eventId }),
  },
  rsvp: {
    event: r.one.event({ from: r.rsvp.eventId, to: r.event.id, optional: false }),
    user: r.one.user({ from: r.rsvp.userId, to: r.user.id, optional: false }),
  },
  eventCohost: {
    event: r.one.event({ from: r.eventCohost.eventId, to: r.event.id, optional: false }),
    user: r.one.user({ from: r.eventCohost.userId, to: r.user.id, optional: false }),
  },
  eventOccurrenceOverride: {
    event: r.one.event({ from: r.eventOccurrenceOverride.eventId, to: r.event.id, optional: false }),
  },
  eventUpdate: {
    event: r.one.event({ from: r.eventUpdate.eventId, to: r.event.id, optional: false }),
  },
  exchangeSeason: {
    accounts: r.many.exchangeAccount({ from: r.exchangeSeason.id, to: r.exchangeAccount.seasonId }),
  },
  exchangeAccount: {
    season: r.one.exchangeSeason({ from: r.exchangeAccount.seasonId, to: r.exchangeSeason.id, optional: false }),
    positions: r.many.exchangePosition({ from: r.exchangeAccount.id, to: r.exchangePosition.accountId }),
  },
  exchangePosition: {
    account: r.one.exchangeAccount({ from: r.exchangePosition.accountId, to: r.exchangeAccount.id, optional: false }),
  },
  exchangeTradeShare: {
    post: r.one.rMHark({ from: r.exchangeTradeShare.postId, to: r.rMHark.id, optional: false }),
  },
  laundryPlayer: {
    user: r.one.user({ from: r.laundryPlayer.userId, to: r.user.id }),
  },
  dailyPuzzleScore: {
    user: r.one.user({ from: r.dailyPuzzleScore.userId, to: r.user.id, optional: false }),
  },
  globeSetPlayer: {
    user: r.one.user({ from: r.globeSetPlayer.userId, to: r.user.id, optional: false }),
  },
  dailyPuzzleReport: {
    user: r.one.user({ from: r.dailyPuzzleReport.userId, to: r.user.id, optional: false }),
  },
  player: {
    user: r.one.user({ from: r.player.userId, to: r.user.id }),
  },
  vegaPlayer: {
    user: r.one.user({ from: r.vegaPlayer.userId, to: r.user.id }),
  },
  signalForgePlayer: {
    user: r.one.user({ from: r.signalForgePlayer.userId, to: r.user.id }),
  },
  templeOfJoySave: {
    user: r.one.user({ from: r.templeOfJoySave.userId, to: r.user.id, optional: false }),
  },
  gameSave: {
    user: r.one.user({ from: r.gameSave.userId, to: r.user.id, optional: false }),
  },
  gameSaveSnapshot: {
    user: r.one.user({ from: r.gameSaveSnapshot.userId, to: r.user.id, optional: false }),
  },
  neonDriftwayPlayer: {
    user: r.one.user({ from: r.neonDriftwayPlayer.userId, to: r.user.id }),
  },
  nightrailPlayer: {
    user: r.one.user({ from: r.nightrailPlayer.userId, to: r.user.id }),
  },
  voidBreakerPlayer: {
    user: r.one.user({ from: r.voidBreakerPlayer.userId, to: r.user.id }),
  },
  dreamRiftPlayer: {
    user: r.one.user({ from: r.dreamRiftPlayer.userId, to: r.user.id }),
  },
  dreamRiftCoopRun: {
    hostUser: r.one.user({ from: r.dreamRiftCoopRun.hostUserId, to: r.user.id }),
  },
  gabrielsHornPlayer: {
    user: r.one.user({ from: r.gabrielsHornPlayer.userId, to: r.user.id }),
  },
  gamePlaytime: {
    user: r.one.user({ from: r.gamePlaytime.userId, to: r.user.id, optional: false }),
  },
  gamePlaytimeDay: {
    user: r.one.user({ from: r.gamePlaytimeDay.userId, to: r.user.id, optional: false }),
  },
  gameBadge: {
    user: r.one.user({ from: r.gameBadge.userId, to: r.user.id, optional: false }),
  },
  gameCollectionItem: {
    user: r.one.user({ from: r.gameCollectionItem.userId, to: r.user.id, optional: false }),
  },
  gameProfileShowcase: {
    user: r.one.user({ from: r.gameProfileShowcase.userId, to: r.user.id, optional: false }),
  },
  gameThread: {
    author: r.one.user({ from: r.gameThread.authorId, to: r.user.id, optional: false }),
    posts: r.many.gameThreadPost({ from: r.gameThread.id, to: r.gameThreadPost.threadId }),
  },
  gameThreadPost: {
    thread: r.one.gameThread({ from: r.gameThreadPost.threadId, to: r.gameThread.id, optional: false }),
    author: r.one.user({ from: r.gameThreadPost.authorId, to: r.user.id, optional: false }),
  },
  gameReplay: {
    user: r.one.user({ from: r.gameReplay.userId, to: r.user.id, optional: false }),
  },
  gameReview: {
    user: r.one.user({ from: r.gameReview.userId, to: r.user.id, optional: false }),
    votes: r.many.gameReviewVote({ from: r.gameReview.id, to: r.gameReviewVote.reviewId }),
  },
  gameReviewVote: {
    review: r.one.gameReview({ from: r.gameReviewVote.reviewId, to: r.gameReview.id, optional: false }),
    user: r.one.user({ from: r.gameReviewVote.userId, to: r.user.id, optional: false }),
  },
  gameGuide: {
    author: r.one.user({ from: r.gameGuide.authorId, to: r.user.id, optional: false }),
    revisions: r.many.gameGuideRevision({ from: r.gameGuide.id, to: r.gameGuideRevision.guideId }),
  },
  gameGuideRevision: {
    guide: r.one.gameGuide({ from: r.gameGuideRevision.guideId, to: r.gameGuide.id, optional: false }),
  },
  gameStat: {
    user: r.one.user({ from: r.gameStat.userId, to: r.user.id, optional: false }),
  },
  gamePersonalBest: {
    user: r.one.user({ from: r.gamePersonalBest.userId, to: r.user.id, optional: false }),
  },
  rebarReservation: {
    user: r.one.user({ from: r.rebarReservation.userId, to: r.user.id }),
  },
  adventClaim: {
    user: r.one.user({ from: r.adventClaim.userId, to: r.user.id, optional: false }),
  },
  arcadeSeedRun: {
    user: r.one.user({ from: r.arcadeSeedRun.userId, to: r.user.id, optional: false }),
  },
  gamePlayStatus: {
    user: r.one.user({ from: r.gamePlayStatus.userId, to: r.user.id, optional: false }),
  },
  gameFollow: {
    user: r.one.user({ from: r.gameFollow.userId, to: r.user.id, optional: false }),
  },
  canvasEvent: {
    placements: r.many.canvasPlacement({ from: r.canvasEvent.id, to: r.canvasPlacement.eventId }),
    cooldowns: r.many.canvasCooldown({ from: r.canvasEvent.id, to: r.canvasCooldown.eventId }),
  },
  canvasPlacement: {
    event: r.one.canvasEvent({ from: r.canvasPlacement.eventId, to: r.canvasEvent.id, optional: false }),
    user: r.one.user({ from: r.canvasPlacement.userId, to: r.user.id, optional: false }),
  },
  canvasCooldown: {
    event: r.one.canvasEvent({ from: r.canvasCooldown.eventId, to: r.canvasEvent.id, optional: false }),
    user: r.one.user({ from: r.canvasCooldown.userId, to: r.user.id, optional: false }),
  },
  connectionsGrid: {
    author: r.one.user({ from: r.connectionsGrid.authorId, to: r.user.id, optional: false }),
    plays: r.many.connectionsPlay({ from: r.connectionsGrid.id, to: r.connectionsPlay.gridId }),
  },
  connectionsPlay: {
    grid: r.one.connectionsGrid({ from: r.connectionsPlay.gridId, to: r.connectionsGrid.id, optional: false }),
    user: r.one.user({ from: r.connectionsPlay.userId, to: r.user.id, optional: false }),
  },
  lightsOutBoard: {
    author: r.one.user({ from: r.lightsOutBoard.authorId, to: r.user.id, optional: false }),
    plays: r.many.lightsOutBoardPlay({ from: r.lightsOutBoard.id, to: r.lightsOutBoardPlay.boardId }),
  },
  lightsOutBoardPlay: {
    board: r.one.lightsOutBoard({ from: r.lightsOutBoardPlay.boardId, to: r.lightsOutBoard.id, optional: false }),
    user: r.one.user({ from: r.lightsOutBoardPlay.userId, to: r.user.id, optional: false }),
  },
  ndwLivery: {
    user: r.one.user({ from: r.ndwLivery.userId, to: r.user.id, optional: false }),
  },
  gabrielsHornTableRead: {
    user: r.one.user({ from: r.gabrielsHornTableRead.userId, to: r.user.id, optional: false }),
  },
  velumContract: {
    creator: r.one.user({ from: r.velumContract.creatorId, to: r.user.id, optional: false }),
    holder: r.one.user({ from: r.velumContract.holderId, to: r.user.id }),
  },
  nightrailTrick: {
    author: r.one.user({ from: r.nightrailTrick.authorId, to: r.user.id, optional: false }),
    voteRows: r.many.nightrailTrickVote({ from: r.nightrailTrick.id, to: r.nightrailTrickVote.trickId }),
  },
  nightrailTrickVote: {
    trick: r.one.nightrailTrick({ from: r.nightrailTrickVote.trickId, to: r.nightrailTrick.id, optional: false }),
    user: r.one.user({ from: r.nightrailTrickVote.userId, to: r.user.id, optional: false }),
  },
  electionRoom: {
    owner: r.one.user({ from: r.electionRoom.ownerId, to: r.user.id, optional: false }),
  },
  electionLeague: {
    owner: r.one.user({ from: r.electionLeague.ownerId, to: r.user.id, optional: false }),
    members: r.many.electionLeagueMember({ from: r.electionLeague.id, to: r.electionLeagueMember.leagueId }),
  },
  electionLeagueMember: {
    league: r.one.electionLeague({ from: r.electionLeagueMember.leagueId, to: r.electionLeague.id, optional: false }),
    user: r.one.user({ from: r.electionLeagueMember.userId, to: r.user.id, optional: false }),
  },
  altairPlayer: {
    user: r.one.user({ from: r.altairPlayer.userId, to: r.user.id }),
  },
  altairMetaProgress: {
    user: r.one.user({ from: r.altairMetaProgress.userId, to: r.user.id, optional: false }),
  },
  altairSoloRun: {
    user: r.one.user({ from: r.altairSoloRun.userId, to: r.user.id, optional: false }),
  },
  altairCoopProfile: {
    user: r.one.user({ from: r.altairCoopProfile.userId, to: r.user.id, optional: false }),
  },
  altairMatch: {
    players: r.many.altairMatchPlayer({ from: r.altairMatch.id, to: r.altairMatchPlayer.matchId }),
  },
  altairMatchPlayer: {
    match: r.one.altairMatch({ from: r.altairMatchPlayer.matchId, to: r.altairMatch.id, optional: false }),
    user: r.one.user({ from: r.altairMatchPlayer.userId, to: r.user.id, optional: false }),
  },
  rMHboxProfile: {
    user: r.one.user({ from: r.rMHboxProfile.userId, to: r.user.id, optional: false }),
    matches: r.many.rMHboxMatchPlayer({ from: r.rMHboxProfile.id, to: r.rMHboxMatchPlayer.profileId }),
  },
  rMHboxMatch: {
    players: r.many.rMHboxMatchPlayer({ from: r.rMHboxMatch.id, to: r.rMHboxMatchPlayer.matchId }),
  },
  rMHboxMatchPlayer: {
    match: r.one.rMHboxMatch({ from: r.rMHboxMatchPlayer.matchId, to: r.rMHboxMatch.id, optional: false }),
    profile: r.one.rMHboxProfile({ from: r.rMHboxMatchPlayer.profileId, to: r.rMHboxProfile.id, optional: false }),
  },
  rmhboxPack: {
    owner: r.one.user({ from: r.rmhboxPack.ownerId, to: r.user.id, optional: false }),
    reports: r.many.rmhboxPackReport({ from: r.rmhboxPack.id, to: r.rmhboxPackReport.packId }),
  },
  rmhboxPackReport: {
    pack: r.one.rmhboxPack({ from: r.rmhboxPackReport.packId, to: r.rmhboxPack.id, optional: false }),
    reporter: r.one.user({ from: r.rmhboxPackReport.reporterId, to: r.user.id, optional: false }),
  },
  rmhboxSettingsPreset: {
    user: r.one.user({ from: r.rmhboxSettingsPreset.userId, to: r.user.id, optional: false }),
  },
  song: {
    uploader: r.one.user({ from: r.song.uploadedBy, to: r.user.id, optional: false }),
    packItems: r.many.chartPackItem({ from: r.song.id, to: r.chartPackItem.songId }),
    comments: r.many.songComment({ from: r.song.id, to: r.songComment.songId }),
    scores: r.many.songLeaderboard({ from: r.song.id, to: r.songLeaderboard.songId }),
    likes: r.many.songLike({ from: r.song.id, to: r.songLike.songId }),
    songPlays: r.many.songPlay({ from: r.song.id, to: r.songPlay.songId }),
    charts: r.many.chart({ from: r.song.id, to: r.chart.songId }),
    runs: r.many.sliceRun({ from: r.song.id, to: r.sliceRun.songId }),
    dailyEntries: r.many.sliceDailyEntry({ from: r.song.id, to: r.sliceDailyEntry.songId }),
  },
  chartReview: {
    chart: r.one.chart({ from: r.chartReview.chartId, to: r.chart.id, optional: false }),
    user: r.one.user({ from: r.chartReview.userId, to: r.user.id, optional: false }),
  },
  songLike: {
    song: r.one.song({ from: r.songLike.songId, to: r.song.id, optional: false }),
    user: r.one.user({ from: r.songLike.userId, to: r.user.id, optional: false }),
  },
  songComment: {
    song: r.one.song({ from: r.songComment.songId, to: r.song.id, optional: false }),
    user: r.one.user({ from: r.songComment.userId, to: r.user.id, optional: false }),
  },
  songLeaderboard: {
    chart: r.one.chart({ from: r.songLeaderboard.chartId, to: r.chart.id }),
    song: r.one.song({ from: r.songLeaderboard.songId, to: r.song.id, optional: false }),
    user: r.one.user({ from: r.songLeaderboard.userId, to: r.user.id, optional: false }),
  },
  sliceRun: {
    user: r.one.user({ from: r.sliceRun.userId, to: r.user.id, optional: false }),
    song: r.one.song({ from: r.sliceRun.songId, to: r.song.id, optional: false }),
    chart: r.one.chart({ from: r.sliceRun.chartId, to: r.chart.id }),
  },
  songPlay: {
    song: r.one.song({ from: r.songPlay.songId, to: r.song.id, optional: false }),
    user: r.one.user({ from: r.songPlay.userId, to: r.user.id, optional: false }),
  },
  chart: {
    song: r.one.song({ from: r.chart.songId, to: r.song.id, optional: false }),
    author: r.one.user({ from: r.chart.authorId, to: r.user.id, optional: false }),
    revisions: r.many.chartRevision({ from: r.chart.id, to: r.chartRevision.chartId }),
    noteStats: r.many.sliceNoteStat({ from: r.chart.id, to: r.sliceNoteStat.chartId }),
    reviews: r.many.chartReview({ from: r.chart.id, to: r.chartReview.chartId }),
    scores: r.many.songLeaderboard({ from: r.chart.id, to: r.songLeaderboard.chartId }),
    runs: r.many.sliceRun({ from: r.chart.id, to: r.sliceRun.chartId }),
    packItems: r.many.chartPackItem({ from: r.chart.id, to: r.chartPackItem.chartId }),
  },
  sliceNoteStat: {
    chart: r.one.chart({ from: r.sliceNoteStat.chartId, to: r.chart.id, optional: false }),
  },
  chartPack: {
    curator: r.one.user({ from: r.chartPack.curatorId, to: r.user.id, optional: false }),
    items: r.many.chartPackItem({ from: r.chartPack.id, to: r.chartPackItem.packId }),
  },
  chartPackItem: {
    pack: r.one.chartPack({ from: r.chartPackItem.packId, to: r.chartPack.id, optional: false }),
    song: r.one.song({ from: r.chartPackItem.songId, to: r.song.id, optional: false }),
    chart: r.one.chart({ from: r.chartPackItem.chartId, to: r.chart.id }),
  },
  sliceDailyEntry: {
    user: r.one.user({ from: r.sliceDailyEntry.userId, to: r.user.id, optional: false }),
    song: r.one.song({ from: r.sliceDailyEntry.songId, to: r.song.id, optional: false }),
  },
  sliceSetlist: {
    owner: r.one.user({ from: r.sliceSetlist.ownerId, to: r.user.id, optional: false }),
  },
  chartRevision: {
    chart: r.one.chart({ from: r.chartRevision.chartId, to: r.chart.id, optional: false }),
  },
  synapseStormPlayer: {
    user: r.one.user({ from: r.synapseStormPlayer.userId, to: r.user.id, optional: false }),
  },
  sSLobby: {
    members: r.many.sSLobbyMember({ from: r.sSLobby.id, to: r.sSLobbyMember.lobbyId }),
    matches: r.many.sSMatch({ from: r.sSLobby.id, to: r.sSMatch.lobbyId }),
  },
  sSLobbyMember: {
    lobby: r.one.sSLobby({ from: r.sSLobbyMember.lobbyId, to: r.sSLobby.id, optional: false }),
  },
  sSMatch: {
    lobby: r.one.sSLobby({ from: r.sSMatch.lobbyId, to: r.sSLobby.id, optional: false }),
    players: r.many.sSPlayerMatch({ from: r.sSMatch.id, to: r.sSPlayerMatch.matchId }),
  },
  sSPlayerMatch: {
    match: r.one.sSMatch({ from: r.sSPlayerMatch.matchId, to: r.sSMatch.id, optional: false }),
  },
  tf2Hud: {
    owner: r.one.user({ from: r.tf2Hud.ownerId, to: r.user.id, optional: false }),
    forkOf: r.one.tf2Hud({ from: r.tf2Hud.forkOfId, to: r.tf2Hud.id }),
    forks: r.many.tf2Hud({ from: r.tf2Hud.id, to: r.tf2Hud.forkOfId }),
    versions: r.many.tf2HudVersion({ from: r.tf2Hud.id, to: r.tf2HudVersion.hudId }),
    likes: r.many.tf2HudLike({ from: r.tf2Hud.id, to: r.tf2HudLike.hudId }),
    shares: r.many.tf2HudShare({ from: r.tf2Hud.id, to: r.tf2HudShare.hudId }),
  },
  tf2HudVersion: {
    hud: r.one.tf2Hud({ from: r.tf2HudVersion.hudId, to: r.tf2Hud.id, optional: false }),
  },
  tf2HudLike: {
    user: r.one.user({ from: r.tf2HudLike.userId, to: r.user.id, optional: false }),
    hud: r.one.tf2Hud({ from: r.tf2HudLike.hudId, to: r.tf2Hud.id, optional: false }),
  },
  tf2HudShare: {
    hud: r.one.tf2Hud({ from: r.tf2HudShare.hudId, to: r.tf2Hud.id, optional: false }),
  },
  tf2HudBlob: {
    owners: r.many.tf2HudUserBlob({ from: r.tf2HudBlob.sha1, to: r.tf2HudUserBlob.sha1 }),
  },
  tf2HudUserBlob: {
    user: r.one.user({ from: r.tf2HudUserBlob.userId, to: r.user.id, optional: false }),
    blob: r.one.tf2HudBlob({ from: r.tf2HudUserBlob.sha1, to: r.tf2HudBlob.sha1, optional: false }),
  },
  tf2Loadout: {
    owner: r.one.user({ from: r.tf2Loadout.ownerId, to: r.user.id, optional: false }),
    forkOf: r.one.tf2Loadout({ from: r.tf2Loadout.forkOfId, to: r.tf2Loadout.id }),
    forks: r.many.tf2Loadout({ from: r.tf2Loadout.id, to: r.tf2Loadout.forkOfId }),
    likes: r.many.tf2LoadoutLike({ from: r.tf2Loadout.id, to: r.tf2LoadoutLike.loadoutId }),
  },
  tf2LoadoutLike: {
    user: r.one.user({ from: r.tf2LoadoutLike.userId, to: r.user.id, optional: false }),
    loadout: r.one.tf2Loadout({ from: r.tf2LoadoutLike.loadoutId, to: r.tf2Loadout.id, optional: false }),
  },
  versecraftSave: {
    user: r.one.user({ from: r.versecraftSave.userId, to: r.user.id, optional: false }),
  },
  versecraftProgress: {
    user: r.one.user({ from: r.versecraftProgress.userId, to: r.user.id, optional: false }),
  },
  versecraftWorld: {
    chapters: r.many.versecraftGenChapter({ from: r.versecraftWorld.seed, to: r.versecraftGenChapter.seed }),
    seedListing: r.one.versecraftSeedListing({ from: r.versecraftWorld.seed, to: r.versecraftSeedListing.seed }),
  },
  versecraftGenChapter: {
    world: r.one.versecraftWorld({ from: r.versecraftGenChapter.seed, to: r.versecraftWorld.seed, optional: false }),
  },
  versecraftSeedListing: {
    author: r.one.user({ from: r.versecraftSeedListing.authorId, to: r.user.id, optional: false }),
    world: r.one.versecraftWorld({ from: r.versecraftSeedListing.seed, to: r.versecraftWorld.seed, optional: false }),
    ratings: r.many.versecraftSeedRating({ from: r.versecraftSeedListing.id, to: r.versecraftSeedRating.listingId }),
  },
  versecraftSeedRating: {
    listing: r.one.versecraftSeedListing({
      from: r.versecraftSeedRating.listingId,
      to: r.versecraftSeedListing.id,
      optional: false,
    }),
    user: r.one.user({ from: r.versecraftSeedRating.userId, to: r.user.id, optional: false }),
  },
  homeListing: {
    author: r.one.user({ from: r.homeListing.authorId, to: r.user.id }),
    favorites: r.many.homeFavorite({ from: r.homeListing.id, to: r.homeFavorite.listingId }),
    priceChanges: r.many.homeListingPriceChange({ from: r.homeListing.id, to: r.homeListingPriceChange.listingId }),
  },
  homeFavorite: {
    user: r.one.user({ from: r.homeFavorite.userId, to: r.user.id, optional: false }),
    listing: r.one.homeListing({ from: r.homeFavorite.listingId, to: r.homeListing.id, optional: false }),
  },
  homeListingPriceChange: {
    listing: r.one.homeListing({ from: r.homeListingPriceChange.listingId, to: r.homeListing.id, optional: false }),
  },
  homeWatch: {
    user: r.one.user({ from: r.homeWatch.userId, to: r.user.id, optional: false }),
  },
  homeRoommateProfile: {
    user: r.one.user({ from: r.homeRoommateProfile.userId, to: r.user.id, optional: false }),
  },
  hunt: {
    clues: r.many.huntClue({ from: r.hunt.id, to: r.huntClue.huntId }),
    progress: r.many.huntProgress({ from: r.hunt.id, to: r.huntProgress.huntId }),
  },
  huntClue: {
    hunt: r.one.hunt({ from: r.huntClue.huntId, to: r.hunt.id, optional: false }),
  },
  huntProgress: {
    hunt: r.one.hunt({ from: r.huntProgress.huntId, to: r.hunt.id, optional: false }),
    user: r.one.user({ from: r.huntProgress.userId, to: r.user.id, optional: false }),
  },
  blogPost: {
    seenBy: r.many.blogAnnouncementSeen({ from: r.blogPost.id, to: r.blogAnnouncementSeen.postId }),
    comments: r.many.blogComment({ from: r.blogPost.id, to: r.blogComment.postId }),
    revisions: r.many.blogPostRevision({ from: r.blogPost.id, to: r.blogPostRevision.postId }),
  },
  blogPostRevision: {
    post: r.one.blogPost({ from: r.blogPostRevision.postId, to: r.blogPost.id, optional: false }),
  },
  blogAnnouncementSeen: {
    user: r.one.user({ from: r.blogAnnouncementSeen.userId, to: r.user.id, optional: false }),
    post: r.one.blogPost({ from: r.blogAnnouncementSeen.postId, to: r.blogPost.id, optional: false }),
  },
  blogComment: {
    post: r.one.blogPost({ from: r.blogComment.postId, to: r.blogPost.id, optional: false }),
    user: r.one.user({ from: r.blogComment.userId, to: r.user.id, optional: false }),
  },
  media: {
    user: r.one.user({ from: r.media.userId, to: r.user.id, optional: false }),
    post: r.one.rMHark({ from: r.media.postId, to: r.rMHark.id }),
  },
  libraryDocument: {
    uploadedBy: r.one.user({ from: r.libraryDocument.uploadedByUserId, to: r.user.id }),
  },
  libraryCollection: {
    owner: r.one.user({ from: r.libraryCollection.ownerUserId, to: r.user.id }),
    items: r.many.libraryCollectionItem({ from: r.libraryCollection.id, to: r.libraryCollectionItem.collectionId }),
  },
  libraryCollectionItem: {
    collection: r.one.libraryCollection({
      from: r.libraryCollectionItem.collectionId,
      to: r.libraryCollection.id,
      optional: false,
    }),
  },
  libraryQuotaRequest: {
    user: r.one.user({ from: r.libraryQuotaRequest.userId, to: r.user.id, optional: false }),
  },
  album: {
    slides: r.many.albumSlide({ from: r.album.id, to: r.albumSlide.albumId }),
  },
  albumSlide: {
    album: r.one.album({ from: r.albumSlide.albumId, to: r.album.id, optional: false }),
  },
  saveFolder: {
    user: r.one.user({ from: r.saveFolder.userId, to: r.user.id, optional: false }),
    items: r.many.savedItem({ from: r.saveFolder.id, to: r.savedItem.folderId }),
  },
  savedItem: {
    user: r.one.user({ from: r.savedItem.userId, to: r.user.id, optional: false }),
    folder: r.one.saveFolder({ from: r.savedItem.folderId, to: r.saveFolder.id }),
  },
  historyEntry: {
    user: r.one.user({ from: r.historyEntry.userId, to: r.user.id, optional: false }),
  },
  readingHighlight: {
    user: r.one.user({ from: r.readingHighlight.userId, to: r.user.id, optional: false }),
    passages: r.many.readingHighlightPassage({
      from: r.readingHighlight.id,
      to: r.readingHighlightPassage.highlightId,
    }),
    cardLinks: r.many.highlightCardLink({ from: r.readingHighlight.id, to: r.highlightCardLink.highlightId }),
  },
  readingPassageStat: {
    links: r.many.readingHighlightPassage({ from: r.readingPassageStat.id, to: r.readingHighlightPassage.statId }),
  },
  readingHighlightPassage: {
    highlight: r.one.readingHighlight({
      from: r.readingHighlightPassage.highlightId,
      to: r.readingHighlight.id,
      optional: false,
    }),
    stat: r.one.readingPassageStat({
      from: r.readingHighlightPassage.statId,
      to: r.readingPassageStat.id,
      optional: false,
    }),
  },
  readingGoal: {
    user: r.one.user({ from: r.readingGoal.userId, to: r.user.id, optional: false }),
  },
  readingShelfEntry: {
    user: r.one.user({ from: r.readingShelfEntry.userId, to: r.user.id, optional: false }),
  },
  readingPrefs: {
    user: r.one.user({ from: r.readingPrefs.userId, to: r.user.id, optional: false }),
  },
  readingTimeDay: {
    user: r.one.user({ from: r.readingTimeDay.userId, to: r.user.id, optional: false }),
  },
  newsStory: {
    createdBy: r.one.user({ from: r.newsStory.createdById, to: r.user.id }),
    articles: r.many.newsStoryArticle({ from: r.newsStory.id, to: r.newsStoryArticle.storyId }),
    follows: r.many.newsStoryFollow({ from: r.newsStory.id, to: r.newsStoryFollow.storyId }),
  },
  newsStoryArticle: {
    story: r.one.newsStory({ from: r.newsStoryArticle.storyId, to: r.newsStory.id, optional: false }),
  },
  newsStoryFollow: {
    story: r.one.newsStory({ from: r.newsStoryFollow.storyId, to: r.newsStory.id, optional: false }),
    user: r.one.user({ from: r.newsStoryFollow.userId, to: r.user.id, optional: false }),
  },
  glossaryTerm: {
    createdBy: r.one.user({ from: r.glossaryTerm.createdById, to: r.user.id }),
  },
  readingSubscription: {
    user: r.one.user({ from: r.readingSubscription.userId, to: r.user.id, optional: false }),
  },
  libraryReaderMark: {
    user: r.one.user({ from: r.libraryReaderMark.userId, to: r.user.id, optional: false }),
  },
  medSchool: {
    aliases: r.many.medSchoolAlias({ from: r.medSchool.id, to: r.medSchoolAlias.schoolId }),
    counts: r.many.medCycleCount({ from: r.medSchool.id, to: r.medCycleCount.schoolId }),
    events: r.many.medCycleEvent({ from: r.medSchool.id, to: r.medCycleEvent.schoolId }),
    personEvents: r.many.medAdmitPersonEvent({ from: r.medSchool.id, to: r.medAdmitPersonEvent.schoolId }),
    stats: r.many.medSchoolStats({ from: r.medSchool.id, to: r.medSchoolStats.schoolId }),
    interviewQuestions: r.many.medInterviewQuestion({ from: r.medSchool.id, to: r.medInterviewQuestion.schoolId }),
    interviewProfiles: r.many.medInterviewProfile({ from: r.medSchool.id, to: r.medInterviewProfile.schoolId }),
    sdnThreads: r.many.medSdnThread({ from: r.medSchool.id, to: r.medSdnThread.schoolId }),
    admitForumThreads: r.many.medAdmitForumThread({ from: r.medSchool.id, to: r.medAdmitForumThread.schoolId }),
    trackerApplications: r.many.medTrackerApplication({ from: r.medSchool.id, to: r.medTrackerApplication.schoolId }),
    listItems: r.many.medSchoolListItem({ from: r.medSchool.id, to: r.medSchoolListItem.schoolId }),
    forecasts: r.many.medForecast({ from: r.medSchool.id, to: r.medForecast.schoolId }),
    admitCycleTotals: r.many.medAdmitCycleTotal({ from: r.medSchool.id, to: r.medAdmitCycleTotal.schoolId }),
    waitCurves: r.many.medWaitCurve({ from: r.medSchool.id, to: r.medWaitCurve.schoolId }),
    secondaryPrompts: r.many.medSecondaryPrompt({ from: r.medSchool.id, to: r.medSecondaryPrompt.schoolId }),
    secondaryChecks: r.many.medSecondaryCheck({ from: r.medSchool.id, to: r.medSecondaryCheck.schoolId }),
    admissionsPolicies: r.many.medSchoolAdmissionsPolicy({
      from: r.medSchool.id,
      to: r.medSchoolAdmissionsPolicy.schoolId,
    }),
    secondaryTurnarounds: r.many.medSecondaryTurnaround({
      from: r.medSchool.id,
      to: r.medSecondaryTurnaround.schoolId,
    }),
    facts: r.many.medSchoolFact({ from: r.medSchool.id, to: r.medSchoolFact.schoolId }),
  },
  medSchoolAlias: {
    school: r.one.medSchool({ from: r.medSchoolAlias.schoolId, to: r.medSchool.id, optional: false }),
  },
  medCycleCount: {
    school: r.one.medSchool({ from: r.medCycleCount.schoolId, to: r.medSchool.id, optional: false }),
  },
  medCycleEvent: {
    school: r.one.medSchool({ from: r.medCycleEvent.schoolId, to: r.medSchool.id, optional: false }),
  },
  medSchoolStats: {
    school: r.one.medSchool({ from: r.medSchoolStats.schoolId, to: r.medSchool.id, optional: false }),
  },
  medInterviewQuestion: {
    school: r.one.medSchool({ from: r.medInterviewQuestion.schoolId, to: r.medSchool.id, optional: false }),
  },
  medInterviewProfile: {
    school: r.one.medSchool({ from: r.medInterviewProfile.schoolId, to: r.medSchool.id, optional: false }),
  },
  medSdnThread: {
    school: r.one.medSchool({ from: r.medSdnThread.schoolId, to: r.medSchool.id, optional: false }),
  },
  medTrackerCycle: {
    user: r.one.user({ from: r.medTrackerCycle.userId, to: r.user.id, optional: false }),
    applications: r.many.medTrackerApplication({ from: r.medTrackerCycle.id, to: r.medTrackerApplication.cycleId }),
  },
  medTrackerApplication: {
    cycle: r.one.medTrackerCycle({ from: r.medTrackerApplication.cycleId, to: r.medTrackerCycle.id, optional: false }),
    school: r.one.medSchool({ from: r.medTrackerApplication.schoolId, to: r.medSchool.id, optional: false }),
    milestones: r.many.medTrackerMilestone({
      from: r.medTrackerApplication.id,
      to: r.medTrackerMilestone.applicationId,
    }),
  },
  medTrackerMilestone: {
    application: r.one.medTrackerApplication({
      from: r.medTrackerMilestone.applicationId,
      to: r.medTrackerApplication.id,
      optional: false,
    }),
  },
  medSchoolList: {
    user: r.one.user({ from: r.medSchoolList.userId, to: r.user.id, optional: false }),
    items: r.many.medSchoolListItem({ from: r.medSchoolList.id, to: r.medSchoolListItem.listId }),
  },
  medSchoolListItem: {
    list: r.one.medSchoolList({ from: r.medSchoolListItem.listId, to: r.medSchoolList.id, optional: false }),
    school: r.one.medSchool({ from: r.medSchoolListItem.schoolId, to: r.medSchool.id, optional: false }),
  },
  medUserPrefs: {
    user: r.one.user({ from: r.medUserPrefs.userId, to: r.user.id, optional: false }),
  },
  medAdmitPersonEvent: {
    school: r.one.medSchool({ from: r.medAdmitPersonEvent.schoolId, to: r.medSchool.id, optional: false }),
  },
  medAdmitCycleTotal: {
    school: r.one.medSchool({ from: r.medAdmitCycleTotal.schoolId, to: r.medSchool.id, optional: false }),
  },
  medAdmitForumThread: {
    school: r.one.medSchool({ from: r.medAdmitForumThread.schoolId, to: r.medSchool.id, optional: false }),
  },
  medForecast: {
    school: r.one.medSchool({ from: r.medForecast.schoolId, to: r.medSchool.id, optional: false }),
  },
  medWaitCurve: {
    school: r.one.medSchool({ from: r.medWaitCurve.schoolId, to: r.medSchool.id, optional: false }),
  },
  medQaLimitRequest: {
    user: r.one.user({ from: r.medQaLimitRequest.userId, to: r.user.id, optional: false }),
  },
  medSecondaryPrompt: {
    school: r.one.medSchool({ from: r.medSecondaryPrompt.schoolId, to: r.medSchool.id, optional: false }),
    observations: r.many.medSecondaryObservation({
      from: r.medSecondaryPrompt.id,
      to: r.medSecondaryObservation.promptId,
    }),
  },
  medSecondaryObservation: {
    prompt: r.one.medSecondaryPrompt({
      from: r.medSecondaryObservation.promptId,
      to: r.medSecondaryPrompt.id,
      optional: false,
    }),
  },
  medSecondaryCheck: {
    school: r.one.medSchool({ from: r.medSecondaryCheck.schoolId, to: r.medSchool.id, optional: false }),
  },
  medSchoolAdmissionsPolicy: {
    school: r.one.medSchool({ from: r.medSchoolAdmissionsPolicy.schoolId, to: r.medSchool.id, optional: false }),
  },
  medSecondaryTurnaround: {
    school: r.one.medSchool({ from: r.medSecondaryTurnaround.schoolId, to: r.medSchool.id, optional: false }),
  },
  medSchoolFact: {
    school: r.one.medSchool({ from: r.medSchoolFact.schoolId, to: r.medSchool.id, optional: false }),
  },
  medApplicantProfile: {
    user: r.one.user({ from: r.medApplicantProfile.userId, to: r.user.id, optional: false }),
    attempts: r.many.medMcatAttempt({ from: r.medApplicantProfile.userId, to: r.medMcatAttempt.profileId }),
    hours: r.many.medApplicantHours({ from: r.medApplicantProfile.userId, to: r.medApplicantHours.profileId }),
    activities: r.many.medApplicantActivity({
      from: r.medApplicantProfile.userId,
      to: r.medApplicantActivity.profileId,
    }),
  },
  medMcatAttempt: {
    profile: r.one.medApplicantProfile({
      from: r.medMcatAttempt.profileId,
      to: r.medApplicantProfile.userId,
      optional: false,
    }),
  },
  medApplicantHours: {
    profile: r.one.medApplicantProfile({
      from: r.medApplicantHours.profileId,
      to: r.medApplicantProfile.userId,
      optional: false,
    }),
  },
  medApplicantActivity: {
    profile: r.one.medApplicantProfile({
      from: r.medApplicantActivity.profileId,
      to: r.medApplicantProfile.userId,
      optional: false,
    }),
  },
  chat: {
    owner: r.one.user({ from: r.chat.ownerId, to: r.user.id }),
    members: r.many.chatMember({ from: r.chat.id, to: r.chatMember.chatId }),
    messages: r.many.chatMessage({ from: r.chat.id, to: r.chatMessage.chatId }),
    scheduledMessages: r.many.scheduledChatMessage({ from: r.chat.id, to: r.scheduledChatMessage.chatId }),
    messageRequest: r.one.messageRequest({ from: r.chat.id, to: r.messageRequest.chatId }),
    invites: r.many.chatInvite({ from: r.chat.id, to: r.chatInvite.chatId }),
    removals: r.many.chatRemoval({ from: r.chat.id, to: r.chatRemoval.chatId }),
  },
  scheduledChatMessage: {
    chat: r.one.chat({ from: r.scheduledChatMessage.chatId, to: r.chat.id, optional: false }),
    sender: r.one.user({ from: r.scheduledChatMessage.senderId, to: r.user.id, optional: false }),
  },
  chatMember: {
    chat: r.one.chat({ from: r.chatMember.chatId, to: r.chat.id, optional: false }),
    user: r.one.user({ from: r.chatMember.userId, to: r.user.id, optional: false }),
  },
  chatMessage: {
    chat: r.one.chat({ from: r.chatMessage.chatId, to: r.chat.id, optional: false }),
    sender: r.one.user({ from: r.chatMessage.senderId, to: r.user.id, optional: false }),
    reactions: r.many.chatMessageReaction({ from: r.chatMessage.id, to: r.chatMessageReaction.messageId }),
    pollVotes: r.many.chatPollVote({ from: r.chatMessage.id, to: r.chatPollVote.messageId }),
    threadParent: r.one.chatMessage({ from: r.chatMessage.threadParentId, to: r.chatMessage.id }),
    threadReplies: r.many.chatMessage({ from: r.chatMessage.id, to: r.chatMessage.threadParentId }),
    mentions: r.many.chatMention({ from: r.chatMessage.id, to: r.chatMention.messageId }),
    edits: r.many.chatMessageEdit({ from: r.chatMessage.id, to: r.chatMessageEdit.messageId }),
  },
  chatMessageEdit: {
    message: r.one.chatMessage({ from: r.chatMessageEdit.messageId, to: r.chatMessage.id, optional: false }),
  },
  chatMention: {
    message: r.one.chatMessage({ from: r.chatMention.messageId, to: r.chatMessage.id, optional: false }),
    user: r.one.user({ from: r.chatMention.userId, to: r.user.id, optional: false }),
  },
  chatMessageReaction: {
    message: r.one.chatMessage({ from: r.chatMessageReaction.messageId, to: r.chatMessage.id, optional: false }),
    user: r.one.user({ from: r.chatMessageReaction.userId, to: r.user.id, optional: false }),
  },
  chatPollVote: {
    message: r.one.chatMessage({ from: r.chatPollVote.messageId, to: r.chatMessage.id, optional: false }),
    user: r.one.user({ from: r.chatPollVote.userId, to: r.user.id, optional: false }),
  },
  notification: {
    user: r.one.user({ from: r.notification.userId, to: r.user.id, optional: false }),
    actor: r.one.user({ from: r.notification.actorId, to: r.user.id }),
  },
  callMute: {
    user: r.one.user({ from: r.callMute.userId, to: r.user.id, optional: false }),
    muted: r.one.user({ from: r.callMute.mutedUserId, to: r.user.id, optional: false }),
  },
  reminder: {
    user: r.one.user({ from: r.reminder.userId, to: r.user.id, optional: false }),
  },
  call: {
    caller: r.one.user({ from: r.call.callerId, to: r.user.id, optional: false }),
    callee: r.one.user({ from: r.call.calleeId, to: r.user.id, optional: false }),
  },
  directMessageHide: {
    user: r.one.user({ from: r.directMessageHide.userId, to: r.user.id, optional: false }),
  },
  heldNotification: {
    user: r.one.user({ from: r.heldNotification.userId, to: r.user.id, optional: false }),
  },
  conversationPref: {
    user: r.one.user({ from: r.conversationPref.userId, to: r.user.id, optional: false }),
  },
  groupCall: {
    host: r.one.user({ from: r.groupCall.hostId, to: r.user.id, optional: false }),
    community: r.one.community({ from: r.groupCall.communityId, to: r.community.id }),
    participants: r.many.groupCallParticipant({ from: r.groupCall.id, to: r.groupCallParticipant.callId }),
    messages: r.many.groupCallMessage({ from: r.groupCall.id, to: r.groupCallMessage.callId }),
  },
  groupCallMessage: {
    call: r.one.groupCall({ from: r.groupCallMessage.callId, to: r.groupCall.id, optional: false }),
    user: r.one.user({ from: r.groupCallMessage.userId, to: r.user.id, optional: false }),
  },
  groupCallParticipant: {
    call: r.one.groupCall({ from: r.groupCallParticipant.callId, to: r.groupCall.id, optional: false }),
    user: r.one.user({ from: r.groupCallParticipant.userId, to: r.user.id, optional: false }),
  },
  chatFolder: {
    user: r.one.user({ from: r.chatFolder.userId, to: r.user.id, optional: false }),
    items: r.many.chatFolderItem({ from: r.chatFolder.id, to: r.chatFolderItem.folderId }),
  },
  chatFolderItem: {
    folder: r.one.chatFolder({ from: r.chatFolderItem.folderId, to: r.chatFolder.id, optional: false }),
  },
  chatPin: {
    pinnedBy: r.one.user({ from: r.chatPin.pinnedById, to: r.user.id, optional: false }),
  },
  availabilityPoll: {
    creator: r.one.user({ from: r.availabilityPoll.creatorId, to: r.user.id, optional: false }),
    responses: r.many.availabilityPollResponse({ from: r.availabilityPoll.id, to: r.availabilityPollResponse.pollId }),
    invitees: r.many.availabilityPollInvitee({ from: r.availabilityPoll.id, to: r.availabilityPollInvitee.pollId }),
  },
  availabilityPollResponse: {
    poll: r.one.availabilityPoll({
      from: r.availabilityPollResponse.pollId,
      to: r.availabilityPoll.id,
      optional: false,
    }),
    user: r.one.user({ from: r.availabilityPollResponse.userId, to: r.user.id, optional: false }),
  },
  availabilityPollInvitee: {
    poll: r.one.availabilityPoll({
      from: r.availabilityPollInvitee.pollId,
      to: r.availabilityPoll.id,
      optional: false,
    }),
    user: r.one.user({ from: r.availabilityPollInvitee.userId, to: r.user.id, optional: false }),
  },
  officeHoursConfig: {
    user: r.one.user({ from: r.officeHoursConfig.userId, to: r.user.id, optional: false }),
    windows: r.many.officeHoursWindow({ from: r.officeHoursConfig.id, to: r.officeHoursWindow.configId }),
  },
  officeHoursWindow: {
    config: r.one.officeHoursConfig({
      from: r.officeHoursWindow.configId,
      to: r.officeHoursConfig.id,
      optional: false,
    }),
  },
  calendarFeed: {
    user: r.one.user({ from: r.calendarFeed.userId, to: r.user.id, optional: false }),
  },
  messageRequest: {
    chat: r.one.chat({ from: r.messageRequest.chatId, to: r.chat.id, optional: false }),
    sender: r.one.user({ from: r.messageRequest.senderId, to: r.user.id, optional: false }),
    recipient: r.one.user({ from: r.messageRequest.recipientId, to: r.user.id, optional: false }),
  },
  savedReply: {
    user: r.one.user({ from: r.savedReply.userId, to: r.user.id, optional: false }),
  },
  chatInvite: {
    chat: r.one.chat({ from: r.chatInvite.chatId, to: r.chat.id, optional: false }),
    createdBy: r.one.user({ from: r.chatInvite.createdById, to: r.user.id, optional: false }),
  },
  chatRemoval: {
    chat: r.one.chat({ from: r.chatRemoval.chatId, to: r.chat.id, optional: false }),
  },
  awayMessage: {
    user: r.one.user({ from: r.awayMessage.userId, to: r.user.id, optional: false }),
    replies: r.many.awayReplySent({ from: r.awayMessage.id, to: r.awayReplySent.awayId }),
  },
  awayReplySent: {
    away: r.one.awayMessage({ from: r.awayReplySent.awayId, to: r.awayMessage.id, optional: false }),
  },
  feedback: {
    user: r.one.user({ from: r.feedback.userId, to: r.user.id, optional: false }),
  },
  contentReport: {
    reporter: r.one.user({ from: r.contentReport.reporterId, to: r.user.id, optional: false }),
    resolvedBy: r.one.user({ from: r.contentReport.resolvedById, to: r.user.id }),
  },
  contentRemoval: {
    author: r.one.user({ from: r.contentRemoval.authorId, to: r.user.id, optional: false }),
  },
  featureRestriction: {
    user: r.one.user({ from: r.featureRestriction.userId, to: r.user.id, optional: false }),
    admin: r.one.user({ from: r.featureRestriction.adminId, to: r.user.id }),
  },
  userBlock: {
    blocker: r.one.user({ from: r.userBlock.blockerId, to: r.user.id, optional: false }),
    blocked: r.one.user({ from: r.userBlock.blockedId, to: r.user.id, optional: false }),
  },
  userMute: {
    muter: r.one.user({ from: r.userMute.muterId, to: r.user.id, optional: false }),
    muted: r.one.user({ from: r.userMute.mutedId, to: r.user.id, optional: false }),
  },
  aiPersona: {
    owner: r.one.user({ from: r.aiPersona.ownerId, to: r.user.id, optional: false }),
    messages: r.many.aiPersonaMessage({ from: r.aiPersona.id, to: r.aiPersonaMessage.personaId }),
  },
  aiPersonaMessage: {
    persona: r.one.aiPersona({ from: r.aiPersonaMessage.personaId, to: r.aiPersona.id, optional: false }),
    user: r.one.user({ from: r.aiPersonaMessage.userId, to: r.user.id, optional: false }),
  },
  emojiPack: {
    owner: r.one.user({ from: r.emojiPack.ownerId, to: r.user.id, optional: false }),
    items: r.many.emojiPackItem({ from: r.emojiPack.id, to: r.emojiPackItem.packId }),
    subscriptions: r.many.emojiPackSubscription({ from: r.emojiPack.id, to: r.emojiPackSubscription.packId }),
  },
  emojiPackItem: {
    pack: r.one.emojiPack({ from: r.emojiPackItem.packId, to: r.emojiPack.id, optional: false }),
  },
  emojiPackSubscription: {
    pack: r.one.emojiPack({ from: r.emojiPackSubscription.packId, to: r.emojiPack.id, optional: false }),
    user: r.one.user({ from: r.emojiPackSubscription.userId, to: r.user.id, optional: false }),
  },
  featureRequest: {
    author: r.one.user({ from: r.featureRequest.authorId, to: r.user.id, optional: false }),
    mergedInto: r.one.featureRequest({ from: r.featureRequest.mergedIntoId, to: r.featureRequest.id }),
    duplicates: r.many.featureRequest({ from: r.featureRequest.id, to: r.featureRequest.mergedIntoId }),
    votes: r.many.featureRequestVote({ from: r.featureRequest.id, to: r.featureRequestVote.requestId }),
  },
  featureRequestVote: {
    request: r.one.featureRequest({ from: r.featureRequestVote.requestId, to: r.featureRequest.id, optional: false }),
    user: r.one.user({ from: r.featureRequestVote.userId, to: r.user.id, optional: false }),
  },
  fortuneCookie: {
    user: r.one.user({ from: r.fortuneCookie.userId, to: r.user.id, optional: false }),
  },
  photoNomination: {
    user: r.one.user({ from: r.photoNomination.userId, to: r.user.id, optional: false }),
    casts: r.many.photoVote({ from: r.photoNomination.id, to: r.photoVote.nominationId }),
  },
  photoVote: {
    nomination: r.one.photoNomination({ from: r.photoVote.nominationId, to: r.photoNomination.id, optional: false }),
    user: r.one.user({ from: r.photoVote.userId, to: r.user.id, optional: false }),
  },
  translationSuggestion: {
    user: r.one.user({ from: r.translationSuggestion.userId, to: r.user.id, optional: false }),
    casts: r.many.translationVote({ from: r.translationSuggestion.id, to: r.translationVote.suggestionId }),
  },
  translationVote: {
    suggestion: r.one.translationSuggestion({
      from: r.translationVote.suggestionId,
      to: r.translationSuggestion.id,
      optional: false,
    }),
    user: r.one.user({ from: r.translationVote.userId, to: r.user.id, optional: false }),
  },
  contextNote: {
    post: r.one.rMHark({ from: r.contextNote.postId, to: r.rMHark.id, optional: false }),
    author: r.one.user({ from: r.contextNote.authorId, to: r.user.id, optional: false }),
    ratings: r.many.contextNoteRating({ from: r.contextNote.id, to: r.contextNoteRating.noteId }),
  },
  contextNoteRating: {
    note: r.one.contextNote({ from: r.contextNoteRating.noteId, to: r.contextNote.id, optional: false }),
    rater: r.one.user({ from: r.contextNoteRating.raterId, to: r.user.id, optional: false }),
  },
  studioChallenge: {
    entries: r.many.studioChallengeEntry({ from: r.studioChallenge.id, to: r.studioChallengeEntry.challengeId }),
    votes: r.many.studioChallengeVote({ from: r.studioChallenge.id, to: r.studioChallengeVote.challengeId }),
  },
  studioChallengeEntry: {
    challenge: r.one.studioChallenge({
      from: r.studioChallengeEntry.challengeId,
      to: r.studioChallenge.id,
      optional: false,
    }),
    user: r.one.user({ from: r.studioChallengeEntry.userId, to: r.user.id, optional: false }),
    votes: r.many.studioChallengeVote({ from: r.studioChallengeEntry.id, to: r.studioChallengeVote.entryId }),
  },
  studioChallengeVote: {
    challenge: r.one.studioChallenge({
      from: r.studioChallengeVote.challengeId,
      to: r.studioChallenge.id,
      optional: false,
    }),
    voter: r.one.user({ from: r.studioChallengeVote.voterId, to: r.user.id, optional: false }),
    entry: r.one.studioChallengeEntry({
      from: r.studioChallengeVote.entryId,
      to: r.studioChallengeEntry.id,
      optional: false,
    }),
  },
  moderatorNote: {
    subject: r.one.user({ from: r.moderatorNote.subjectId, to: r.user.id, optional: false }),
    author: r.one.user({ from: r.moderatorNote.authorId, to: r.user.id }),
  },
  moderationSweep: {
    subject: r.one.user({ from: r.moderationSweep.subjectId, to: r.user.id, optional: false }),
    admin: r.one.user({ from: r.moderationSweep.adminId, to: r.user.id, optional: false }),
    items: r.many.moderationSweepItem({ from: r.moderationSweep.id, to: r.moderationSweepItem.sweepId }),
  },
  moderationSweepItem: {
    sweep: r.one.moderationSweep({ from: r.moderationSweepItem.sweepId, to: r.moderationSweep.id, optional: false }),
  },
  notificationPreference: {
    user: r.one.user({ from: r.notificationPreference.userId, to: r.user.id, optional: false }),
  },
  appearancePreference: {
    user: r.one.user({ from: r.appearancePreference.userId, to: r.user.id, optional: false }),
  },
  layoutPreference: {
    user: r.one.user({ from: r.layoutPreference.userId, to: r.user.id, optional: false }),
  },
  keyboardPreference: {
    user: r.one.user({ from: r.keyboardPreference.userId, to: r.user.id, optional: false }),
  },
  userProfile: {
    user: r.one.user({ from: r.userProfile.userId, to: r.user.id, optional: false }),
  },
  userCard: {
    user: r.one.user({ from: r.userCard.userId, to: r.user.id, optional: false }),
  },
  guestbookEntry: {
    owner: r.one.user({ from: r.guestbookEntry.ownerId, to: r.user.id, optional: false }),
    author: r.one.user({ from: r.guestbookEntry.authorId, to: r.user.id, optional: false }),
  },
  closeFriend: {
    owner: r.one.user({ from: r.closeFriend.ownerId, to: r.user.id, optional: false }),
    member: r.one.user({ from: r.closeFriend.memberId, to: r.user.id, optional: false }),
  },
  userTheme: {
    author: r.one.user({ from: r.userTheme.authorId, to: r.user.id, optional: false }),
  },
  profileLayout: {
    user: r.one.user({ from: r.profileLayout.userId, to: r.user.id, optional: false }),
  },
  profileLink: {
    user: r.one.user({ from: r.profileLink.userId, to: r.user.id, optional: false }),
  },
  gameAssistPreference: {
    user: r.one.user({ from: r.gameAssistPreference.userId, to: r.user.id, optional: false }),
  },
  memberMemory: {
    user: r.one.user({ from: r.memberMemory.userId, to: r.user.id, optional: false }),
  },
  loadoutPreset: {
    user: r.one.user({ from: r.loadoutPreset.userId, to: r.user.id, optional: false }),
  },
  profilePlus: {
    user: r.one.user({ from: r.profilePlus.userId, to: r.user.id, optional: false }),
    visits: r.many.profileVisitDay({ from: r.profilePlus.userId, to: r.profileVisitDay.profileId }),
  },
  profileVisitDay: {
    profile: r.one.profilePlus({ from: r.profileVisitDay.profileId, to: r.profilePlus.userId, optional: false }),
  },
  stamp: {
    creator: r.one.user({ from: r.stamp.creatorId, to: r.user.id, optional: false }),
    placements: r.many.profileStamp({ from: r.stamp.id, to: r.profileStamp.stampId }),
  },
  profileStamp: {
    user: r.one.user({ from: r.profileStamp.userId, to: r.user.id, optional: false }),
    stamp: r.one.stamp({ from: r.profileStamp.stampId, to: r.stamp.id, optional: false }),
  },
  webring: {
    owner: r.one.user({ from: r.webring.ownerId, to: r.user.id, optional: false }),
    members: r.many.webringMember({ from: r.webring.id, to: r.webringMember.ringId }),
  },
  webringMember: {
    ring: r.one.webring({ from: r.webringMember.ringId, to: r.webring.id, optional: false }),
    user: r.one.user({ from: r.webringMember.userId, to: r.user.id, optional: false }),
  },
  skillEndorsement: {
    endorser: r.one.user({ from: r.skillEndorsement.endorserId, to: r.user.id, optional: false }),
    target: r.one.user({ from: r.skillEndorsement.targetId, to: r.user.id, optional: false }),
  },
  researchSavedWork: {
    user: r.one.user({ from: r.researchSavedWork.userId, to: r.user.id, optional: false }),
    highlights: r.many.researchHighlight({ from: r.researchSavedWork.id, to: r.researchHighlight.savedWorkId }),
  },
  researchHighlight: {
    user: r.one.user({ from: r.researchHighlight.userId, to: r.user.id, optional: false }),
    savedWork: r.one.researchSavedWork({
      from: r.researchHighlight.savedWorkId,
      to: r.researchSavedWork.id,
      optional: false,
    }),
  },
  researchWatch: {
    user: r.one.user({ from: r.researchWatch.userId, to: r.user.id, optional: false }),
  },
  rideshareDriver: {
    user: r.one.user({ from: r.rideshareDriver.userId, to: r.user.id, optional: false }),
    reviewedBy: r.one.user({ from: r.rideshareDriver.reviewedById, to: r.user.id }),
  },
  ride: {
    rider: r.one.user({ from: r.ride.riderId, to: r.user.id, optional: false }),
    driver: r.one.user({ from: r.ride.driverId, to: r.user.id }),
    messages: r.many.rideMessage({ from: r.ride.id, to: r.rideMessage.rideId }),
  },
  rideMessage: {
    ride: r.one.ride({ from: r.rideMessage.rideId, to: r.ride.id, optional: false }),
    sender: r.one.user({ from: r.rideMessage.senderId, to: r.user.id, optional: false }),
  },
  rideSavedPlace: {
    user: r.one.user({ from: r.rideSavedPlace.userId, to: r.user.id, optional: false }),
  },
  rmhCharacter: {
    user: r.one.user({ from: r.rmhCharacter.userId, to: r.user.id, optional: false }),
    partyMemberships: r.many.rmhCharacterPartyMember({
      from: r.rmhCharacter.id,
      to: r.rmhCharacterPartyMember.characterId,
    }),
  },
  rmhCharacterParty: {
    owner: r.one.user({ from: r.rmhCharacterParty.ownerId, to: r.user.id, optional: false }),
    members: r.many.rmhCharacterPartyMember({ from: r.rmhCharacterParty.id, to: r.rmhCharacterPartyMember.partyId }),
    rolls: r.many.rmhCharacterPartyRoll({ from: r.rmhCharacterParty.id, to: r.rmhCharacterPartyRoll.partyId }),
  },
  rmhCharacterPartyMember: {
    party: r.one.rmhCharacterParty({
      from: r.rmhCharacterPartyMember.partyId,
      to: r.rmhCharacterParty.id,
      optional: false,
    }),
    user: r.one.user({ from: r.rmhCharacterPartyMember.userId, to: r.user.id, optional: false }),
    character: r.one.rmhCharacter({
      from: r.rmhCharacterPartyMember.characterId,
      to: r.rmhCharacter.id,
      optional: false,
    }),
  },
  rmhCharacterPartyRoll: {
    party: r.one.rmhCharacterParty({
      from: r.rmhCharacterPartyRoll.partyId,
      to: r.rmhCharacterParty.id,
      optional: false,
    }),
    user: r.one.user({ from: r.rmhCharacterPartyRoll.userId, to: r.user.id, optional: false }),
  },
  ladderCompany: {
    owner: r.one.user({ from: r.ladderCompany.ownerId, to: r.user.id }),
    sources: r.many.ladderSource({ from: r.ladderCompany.id, to: r.ladderSource.companyId }),
    jobs: r.many.ladderJob({ from: r.ladderCompany.id, to: r.ladderJob.companyId }),
    watchlistEntries: r.many.ladderWatchlistEntry({ from: r.ladderCompany.id, to: r.ladderWatchlistEntry.companyId }),
    interviewReports: r.many.ladderInterviewReport({ from: r.ladderCompany.id, to: r.ladderInterviewReport.companyId }),
  },
  ladderSource: {
    company: r.one.ladderCompany({ from: r.ladderSource.companyId, to: r.ladderCompany.id, optional: false }),
    errors: r.many.ladderSourceError({ from: r.ladderSource.id, to: r.ladderSourceError.sourceId }),
    reviewTasks: r.many.ladderReviewTask({ from: r.ladderSource.id, to: r.ladderReviewTask.sourceId }),
    jobs: r.many.ladderJob({ from: r.ladderSource.id, to: r.ladderJob.sourceId }),
  },
  ladderJob: {
    company: r.one.ladderCompany({ from: r.ladderJob.companyId, to: r.ladderCompany.id, optional: false }),
    source: r.one.ladderSource({ from: r.ladderJob.sourceId, to: r.ladderSource.id }),
    owner: r.one.user({ from: r.ladderJob.ownerId, to: r.user.id }),
    verifications: r.many.ladderVerification({ from: r.ladderJob.id, to: r.ladderVerification.jobId }),
    reviewTasks: r.many.ladderReviewTask({ from: r.ladderJob.id, to: r.ladderReviewTask.jobId }),
    actions: r.many.ladderJobAction({ from: r.ladderJob.id, to: r.ladderJobAction.jobId }),
    applications: r.many.ladderApplication({ from: r.ladderJob.id, to: r.ladderApplication.jobId }),
    alerts: r.many.ladderAlert({ from: r.ladderJob.id, to: r.ladderAlert.jobId }),
    profile: r.one.ladderJobProfile({ from: r.ladderJob.id, to: r.ladderJobProfile.jobId }),
    matches: r.many.ladderJobMatch({ from: r.ladderJob.id, to: r.ladderJobMatch.jobId }),
    aiTasks: r.many.ladderAiTask({ from: r.ladderJob.id, to: r.ladderAiTask.jobId }),
    alertEvents: r.many.ladderAlertEvent({ from: r.ladderJob.id, to: r.ladderAlertEvent.jobId }),
    productEvents: r.many.ladderProductEvent({ from: r.ladderJob.id, to: r.ladderProductEvent.jobId }),
  },
  ladderVerification: {
    job: r.one.ladderJob({ from: r.ladderVerification.jobId, to: r.ladderJob.id, optional: false }),
  },
  ladderScrapeRun: {
    errors: r.many.ladderSourceError({ from: r.ladderScrapeRun.id, to: r.ladderSourceError.runId }),
  },
  ladderSourceError: {
    run: r.one.ladderScrapeRun({ from: r.ladderSourceError.runId, to: r.ladderScrapeRun.id, optional: false }),
    source: r.one.ladderSource({ from: r.ladderSourceError.sourceId, to: r.ladderSource.id, optional: false }),
  },
  ladderReviewTask: {
    job: r.one.ladderJob({ from: r.ladderReviewTask.jobId, to: r.ladderJob.id }),
    source: r.one.ladderSource({ from: r.ladderReviewTask.sourceId, to: r.ladderSource.id }),
  },
  ladderUserPrefs: {
    user: r.one.user({ from: r.ladderUserPrefs.userId, to: r.user.id, optional: false }),
  },
  ladderKeyword: {
    user: r.one.user({ from: r.ladderKeyword.userId, to: r.user.id, optional: false }),
  },
  ladderWatchlistEntry: {
    user: r.one.user({ from: r.ladderWatchlistEntry.userId, to: r.user.id, optional: false }),
    company: r.one.ladderCompany({ from: r.ladderWatchlistEntry.companyId, to: r.ladderCompany.id, optional: false }),
  },
  ladderJobAction: {
    user: r.one.user({ from: r.ladderJobAction.userId, to: r.user.id, optional: false }),
    job: r.one.ladderJob({ from: r.ladderJobAction.jobId, to: r.ladderJob.id, optional: false }),
  },
  ladderApplication: {
    user: r.one.user({ from: r.ladderApplication.userId, to: r.user.id, optional: false }),
    job: r.one.ladderJob({ from: r.ladderApplication.jobId, to: r.ladderJob.id, optional: false }),
    selectedResumeVersion: r.one.ladderResumeVersion({
      from: r.ladderApplication.resumeVersionId,
      to: r.ladderResumeVersion.id,
    }),
    events: r.many.ladderApplicationEvent({ from: r.ladderApplication.id, to: r.ladderApplicationEvent.applicationId }),
    offer: r.one.ladderOffer({ from: r.ladderApplication.id, to: r.ladderOffer.applicationId }),
  },
  ladderOffer: {
    user: r.one.user({ from: r.ladderOffer.userId, to: r.user.id, optional: false }),
    application: r.one.ladderApplication({
      from: r.ladderOffer.applicationId,
      to: r.ladderApplication.id,
      optional: false,
    }),
  },
  ladderAlert: {
    user: r.one.user({ from: r.ladderAlert.userId, to: r.user.id, optional: false }),
    job: r.one.ladderJob({ from: r.ladderAlert.jobId, to: r.ladderJob.id, optional: false }),
  },
  ladderResume: {
    user: r.one.user({ from: r.ladderResume.userId, to: r.user.id, optional: false }),
    activeVersion: r.one.ladderResumeVersion({ from: r.ladderResume.activeVersionId, to: r.ladderResumeVersion.id }),
    versions: r.many.ladderResumeVersion({ from: r.ladderResume.id, to: r.ladderResumeVersion.resumeId }),
  },
  ladderResumeVersion: {
    resume: r.one.ladderResume({ from: r.ladderResumeVersion.resumeId, to: r.ladderResume.id, optional: false }),
    user: r.one.user({ from: r.ladderResumeVersion.userId, to: r.user.id, optional: false }),
    activeFor: r.one.ladderResume({ from: r.ladderResumeVersion.id, to: r.ladderResume.activeVersionId }),
    reviews: r.many.ladderResumeReview({ from: r.ladderResumeVersion.id, to: r.ladderResumeReview.resumeVersionId }),
    matches: r.many.ladderJobMatch({ from: r.ladderResumeVersion.id, to: r.ladderJobMatch.resumeVersionId }),
    aiTasks: r.many.ladderAiTask({ from: r.ladderResumeVersion.id, to: r.ladderAiTask.resumeVersionId }),
    applications: r.many.ladderApplication({ from: r.ladderResumeVersion.id, to: r.ladderApplication.resumeVersionId }),
  },
  ladderResumeReview: {
    user: r.one.user({ from: r.ladderResumeReview.userId, to: r.user.id, optional: false }),
    resumeVersion: r.one.ladderResumeVersion({
      from: r.ladderResumeReview.resumeVersionId,
      to: r.ladderResumeVersion.id,
      optional: false,
    }),
  },
  ladderJobProfile: {
    job: r.one.ladderJob({ from: r.ladderJobProfile.jobId, to: r.ladderJob.id, optional: false }),
  },
  ladderJobMatch: {
    user: r.one.user({ from: r.ladderJobMatch.userId, to: r.user.id, optional: false }),
    job: r.one.ladderJob({ from: r.ladderJobMatch.jobId, to: r.ladderJob.id, optional: false }),
    resumeVersion: r.one.ladderResumeVersion({
      from: r.ladderJobMatch.resumeVersionId,
      to: r.ladderResumeVersion.id,
      optional: false,
    }),
  },
  ladderAiTask: {
    user: r.one.user({ from: r.ladderAiTask.userId, to: r.user.id }),
    resumeVersion: r.one.ladderResumeVersion({ from: r.ladderAiTask.resumeVersionId, to: r.ladderResumeVersion.id }),
    job: r.one.ladderJob({ from: r.ladderAiTask.jobId, to: r.ladderJob.id }),
  },
  ladderApplicationEvent: {
    application: r.one.ladderApplication({
      from: r.ladderApplicationEvent.applicationId,
      to: r.ladderApplication.id,
      optional: false,
    }),
    user: r.one.user({ from: r.ladderApplicationEvent.userId, to: r.user.id, optional: false }),
  },
  ladderSavedSearch: {
    user: r.one.user({ from: r.ladderSavedSearch.userId, to: r.user.id, optional: false }),
  },
  ladderAlertEvent: {
    user: r.one.user({ from: r.ladderAlertEvent.userId, to: r.user.id, optional: false }),
    job: r.one.ladderJob({ from: r.ladderAlertEvent.jobId, to: r.ladderJob.id }),
    deliveries: r.many.ladderAlertDelivery({ from: r.ladderAlertEvent.id, to: r.ladderAlertDelivery.alertId }),
  },
  ladderAlertDelivery: {
    alert: r.one.ladderAlertEvent({ from: r.ladderAlertDelivery.alertId, to: r.ladderAlertEvent.id, optional: false }),
  },
  ladderProductEvent: {
    user: r.one.user({ from: r.ladderProductEvent.userId, to: r.user.id }),
    job: r.one.ladderJob({ from: r.ladderProductEvent.jobId, to: r.ladderJob.id }),
  },
  ladderAnswerBank: {
    user: r.one.user({ from: r.ladderAnswerBank.userId, to: r.user.id, optional: false }),
  },
  ladderReferralOffer: {
    user: r.one.user({ from: r.ladderReferralOffer.userId, to: r.user.id, optional: false }),
    requests: r.many.ladderReferralRequest({ from: r.ladderReferralOffer.id, to: r.ladderReferralRequest.offerId }),
  },
  ladderReferralRequest: {
    offer: r.one.ladderReferralOffer({
      from: r.ladderReferralRequest.offerId,
      to: r.ladderReferralOffer.id,
      optional: false,
    }),
    applicant: r.one.user({ from: r.ladderReferralRequest.applicantId, to: r.user.id, optional: false }),
  },
  ladderInterviewReport: {
    user: r.one.user({ from: r.ladderInterviewReport.userId, to: r.user.id, optional: false }),
    company: r.one.ladderCompany({ from: r.ladderInterviewReport.companyId, to: r.ladderCompany.id, optional: false }),
  },
  musicLearnProfile: {
    user: r.one.user({ from: r.musicLearnProfile.userId, to: r.user.id, optional: false }),
  },
  musicLearnLessonProgress: {
    user: r.one.user({ from: r.musicLearnLessonProgress.userId, to: r.user.id, optional: false }),
  },
  musicLearnCard: {
    user: r.one.user({ from: r.musicLearnCard.userId, to: r.user.id, optional: false }),
  },
  musicSprintBest: {
    user: r.one.user({ from: r.musicSprintBest.userId, to: r.user.id, optional: false }),
  },
  musicSprintDaily: {
    user: r.one.user({ from: r.musicSprintDaily.userId, to: r.user.id, optional: false }),
  },
  musicSongBest: {
    user: r.one.user({ from: r.musicSongBest.userId, to: r.user.id, optional: false }),
  },
  musicSocial: {
    user: r.one.user({ from: r.musicSocial.userId, to: r.user.id, optional: false }),
  },
  musicShare: {
    user: r.one.user({ from: r.musicShare.userId, to: r.user.id, optional: false }),
  },
  musicPracticeEntry: {
    user: r.one.user({ from: r.musicPracticeEntry.userId, to: r.user.id, optional: false }),
  },
  musicSong: {
    owner: r.one.user({ from: r.musicSong.ownerId, to: r.user.id, optional: false }),
    folders: r.many.musicFolderSong({ from: r.musicSong.id, to: r.musicFolderSong.songId }),
  },
  musicFolder: {
    owner: r.one.user({ from: r.musicFolder.ownerId, to: r.user.id, optional: false }),
    parent: r.one.musicFolder({ from: r.musicFolder.parentId, to: r.musicFolder.id }),
    children: r.many.musicFolder({ from: r.musicFolder.id, to: r.musicFolder.parentId }),
    songs: r.many.musicFolderSong({ from: r.musicFolder.id, to: r.musicFolderSong.folderId }),
  },
  musicFolderSong: {
    folder: r.one.musicFolder({ from: r.musicFolderSong.folderId, to: r.musicFolder.id, optional: false }),
    song: r.one.musicSong({ from: r.musicFolderSong.songId, to: r.musicSong.id, optional: false }),
  },
  rmhStudyProfile: {
    user: r.one.user({ from: r.rmhStudyProfile.userId, to: r.user.id, optional: false }),
    sessions: r.many.rmhStudySession({ from: r.rmhStudyProfile.id, to: r.rmhStudySession.profileId }),
  },
  rmhStudySession: {
    profile: r.one.rmhStudyProfile({ from: r.rmhStudySession.profileId, to: r.rmhStudyProfile.id, optional: false }),
  },
  flashcardDeck: {
    user: r.one.user({ from: r.flashcardDeck.userId, to: r.user.id, optional: false }),
    folder: r.one.deckFolder({ from: r.flashcardDeck.folderId, to: r.deckFolder.id }),
    cards: r.many.flashcard({ from: r.flashcardDeck.id, to: r.flashcard.deckId }),
    testResults: r.many.flashcardTestResult({ from: r.flashcardDeck.id, to: r.flashcardTestResult.deckId }),
    suggestions: r.many.deckSuggestion({ from: r.flashcardDeck.id, to: r.deckSuggestion.deckId }),
    editors: r.many.deckEditor({ from: r.flashcardDeck.id, to: r.deckEditor.deckId }),
    ratings: r.many.deckRating({ from: r.flashcardDeck.id, to: r.deckRating.deckId }),
  },
  deckRating: {
    deck: r.one.flashcardDeck({ from: r.deckRating.deckId, to: r.flashcardDeck.id, optional: false }),
    user: r.one.user({ from: r.deckRating.userId, to: r.user.id, optional: false }),
  },
  deckFolder: {
    user: r.one.user({ from: r.deckFolder.userId, to: r.user.id, optional: false }),
    decks: r.many.flashcardDeck({ from: r.deckFolder.id, to: r.flashcardDeck.folderId }),
  },
  flashcard: {
    deck: r.one.flashcardDeck({ from: r.flashcard.deckId, to: r.flashcardDeck.id, optional: false }),
    source: r.one.flashcard({ from: r.flashcard.sourceId, to: r.flashcard.id }),
    siblings: r.many.flashcard({ from: r.flashcard.id, to: r.flashcard.sourceId }),
    reviews: r.many.flashcardReview({ from: r.flashcard.id, to: r.flashcardReview.cardId }),
    reviewLogs: r.many.flashcardReviewLog({ from: r.flashcard.id, to: r.flashcardReviewLog.cardId }),
    highlightLink: r.one.highlightCardLink({ from: r.flashcard.id, to: r.highlightCardLink.cardId }),
    suggestions: r.many.deckSuggestion({ from: r.flashcard.id, to: r.deckSuggestion.cardId }),
  },
  flashcardReview: {
    user: r.one.user({ from: r.flashcardReview.userId, to: r.user.id, optional: false }),
    card: r.one.flashcard({ from: r.flashcardReview.cardId, to: r.flashcard.id, optional: false }),
  },
  flashcardReviewLog: {
    user: r.one.user({ from: r.flashcardReviewLog.userId, to: r.user.id, optional: false }),
    card: r.one.flashcard({ from: r.flashcardReviewLog.cardId, to: r.flashcard.id, optional: false }),
  },
  flashcardReminder: {
    user: r.one.user({ from: r.flashcardReminder.userId, to: r.user.id, optional: false }),
  },
  flashcardTestResult: {
    user: r.one.user({ from: r.flashcardTestResult.userId, to: r.user.id, optional: false }),
    deck: r.one.flashcardDeck({ from: r.flashcardTestResult.deckId, to: r.flashcardDeck.id, optional: false }),
  },
  studyBuddyRequest: {
    user: r.one.user({ from: r.studyBuddyRequest.userId, to: r.user.id, optional: false }),
  },
  studyBuddyMatch: {
    userA: r.one.user({ from: r.studyBuddyMatch.userAId, to: r.user.id, optional: false }),
    userB: r.one.user({ from: r.studyBuddyMatch.userBId, to: r.user.id, optional: false }),
  },
  studyPlan: {
    user: r.one.user({ from: r.studyPlan.userId, to: r.user.id, optional: false }),
  },
  calcNotebook: {
    user: r.one.user({ from: r.calcNotebook.userId, to: r.user.id, optional: false }),
  },
  calcGraph: {
    user: r.one.user({ from: r.calcGraph.userId, to: r.user.id, optional: false }),
  },
  highlightCardLink: {
    card: r.one.flashcard({ from: r.highlightCardLink.cardId, to: r.flashcard.id, optional: false }),
    highlight: r.one.readingHighlight({
      from: r.highlightCardLink.highlightId,
      to: r.readingHighlight.id,
      optional: false,
    }),
  },
  deckSuggestion: {
    deck: r.one.flashcardDeck({ from: r.deckSuggestion.deckId, to: r.flashcardDeck.id, optional: false }),
    card: r.one.flashcard({ from: r.deckSuggestion.cardId, to: r.flashcard.id, optional: false }),
    suggester: r.one.user({ from: r.deckSuggestion.suggesterId, to: r.user.id, optional: false }),
  },
  deckEditor: {
    deck: r.one.flashcardDeck({ from: r.deckEditor.deckId, to: r.flashcardDeck.id, optional: false }),
    user: r.one.user({ from: r.deckEditor.userId, to: r.user.id, optional: false }),
    invitedBy: r.one.user({ from: r.deckEditor.invitedById, to: r.user.id, optional: false }),
  },
  rmhTubeRoom: {
    host: r.one.user({ from: r.rmhTubeRoom.hostId, to: r.user.id, optional: false }),
    members: r.many.rmhTubeRoomMember({ from: r.rmhTubeRoom.id, to: r.rmhTubeRoomMember.roomId }),
    messages: r.many.rmhTubeChatMessage({ from: r.rmhTubeRoom.id, to: r.rmhTubeChatMessage.roomId }),
    queue: r.many.rmhTubeQueueItem({ from: r.rmhTubeRoom.id, to: r.rmhTubeQueueItem.roomId }),
    rsvps: r.many.rmhTubeRoomRsvp({ from: r.rmhTubeRoom.id, to: r.rmhTubeRoomRsvp.roomId }),
  },
  rmhTubeRoomRsvp: {
    room: r.one.rmhTubeRoom({ from: r.rmhTubeRoomRsvp.roomId, to: r.rmhTubeRoom.id, optional: false }),
    user: r.one.user({ from: r.rmhTubeRoomRsvp.userId, to: r.user.id, optional: false }),
  },
  rmhTubeRoomMember: {
    room: r.one.rmhTubeRoom({ from: r.rmhTubeRoomMember.roomId, to: r.rmhTubeRoom.id, optional: false }),
    user: r.one.user({ from: r.rmhTubeRoomMember.userId, to: r.user.id, optional: false }),
  },
  rmhTubeChatMessage: {
    room: r.one.rmhTubeRoom({ from: r.rmhTubeChatMessage.roomId, to: r.rmhTubeRoom.id, optional: false }),
    replyTo: r.one.rmhTubeChatMessage({ from: r.rmhTubeChatMessage.replyToId, to: r.rmhTubeChatMessage.id }),
    replies: r.many.rmhTubeChatMessage({ from: r.rmhTubeChatMessage.id, to: r.rmhTubeChatMessage.replyToId }),
  },
  rmhTubeQueueItem: {
    room: r.one.rmhTubeRoom({ from: r.rmhTubeQueueItem.roomId, to: r.rmhTubeRoom.id, optional: false }),
    addedBy: r.one.user({ from: r.rmhTubeQueueItem.addedById, to: r.user.id, optional: false }),
    subtitles: r.many.rmhTubeSubtitle({ from: r.rmhTubeQueueItem.id, to: r.rmhTubeSubtitle.queueItemId }),
  },
  rmhTubeSubtitle: {
    queueItem: r.one.rmhTubeQueueItem({
      from: r.rmhTubeSubtitle.queueItemId,
      to: r.rmhTubeQueueItem.id,
      optional: false,
    }),
    addedBy: r.one.user({ from: r.rmhTubeSubtitle.addedById, to: r.user.id, optional: false }),
  },
  rmhTubeSubscription: {
    subscriber: r.one.user({ from: r.rmhTubeSubscription.subscriberId, to: r.user.id, optional: false }),
    channel: r.one.user({ from: r.rmhTubeSubscription.channelId, to: r.user.id, optional: false }),
  },
  rmhTubeUserStats: {
    user: r.one.user({ from: r.rmhTubeUserStats.userId, to: r.user.id, optional: false }),
  },
  rmhTubeWatchDay: {
    user: r.one.user({ from: r.rmhTubeWatchDay.userId, to: r.user.id, optional: false }),
  },
  playlist: {
    user: r.one.user({ from: r.playlist.userId, to: r.user.id, optional: false }),
    items: r.many.playlistItem({ from: r.playlist.id, to: r.playlistItem.playlistId }),
    collaborators: r.many.playlistCollaborator({ from: r.playlist.id, to: r.playlistCollaborator.playlistId }),
  },
  playlistCollaborator: {
    playlist: r.one.playlist({ from: r.playlistCollaborator.playlistId, to: r.playlist.id, optional: false }),
    user: r.one.user({ from: r.playlistCollaborator.userId, to: r.user.id, optional: false }),
  },
  playlistItem: {
    playlist: r.one.playlist({ from: r.playlistItem.playlistId, to: r.playlist.id, optional: false }),
  },
  rmhTubeTimedComment: {
    user: r.one.user({ from: r.rmhTubeTimedComment.userId, to: r.user.id, optional: false }),
  },
  rmhTubeWatchLater: {
    user: r.one.user({ from: r.rmhTubeWatchLater.userId, to: r.user.id, optional: false }),
  },
  rmhTubeCommentaryTrack: {
    user: r.one.user({ from: r.rmhTubeCommentaryTrack.userId, to: r.user.id, optional: false }),
  },
  rmhTypeProfile: {
    user: r.one.user({ from: r.rmhTypeProfile.userId, to: r.user.id, optional: false }),
    matches: r.many.rmhTypeMatchPlayer({ from: r.rmhTypeProfile.id, to: r.rmhTypeMatchPlayer.profileId }),
  },
  rmhTypeMatch: {
    players: r.many.rmhTypeMatchPlayer({ from: r.rmhTypeMatch.id, to: r.rmhTypeMatchPlayer.matchId }),
  },
  rmhTypeMatchPlayer: {
    match: r.one.rmhTypeMatch({ from: r.rmhTypeMatchPlayer.matchId, to: r.rmhTypeMatch.id, optional: false }),
    profile: r.one.rmhTypeProfile({ from: r.rmhTypeMatchPlayer.profileId, to: r.rmhTypeProfile.id, optional: false }),
  },
  rmhTypeKeyStat: {
    user: r.one.user({ from: r.rmhTypeKeyStat.userId, to: r.user.id, optional: false }),
  },
  rmhTypeLessonProgress: {
    user: r.one.user({ from: r.rmhTypeLessonProgress.userId, to: r.user.id, optional: false }),
  },
  rmhTypeDailyEntry: {
    user: r.one.user({ from: r.rmhTypeDailyEntry.userId, to: r.user.id, optional: false }),
  },
  rmhTypeGhost: {
    user: r.one.user({ from: r.rmhTypeGhost.userId, to: r.user.id, optional: false }),
  },
  rmhTypeText: {
    user: r.one.user({ from: r.rmhTypeText.userId, to: r.user.id, optional: false }),
    textRuns: r.many.rmhTypeTextRun({ from: r.rmhTypeText.id, to: r.rmhTypeTextRun.textId }),
  },
  rmhTypeTextRun: {
    text: r.one.rmhTypeText({ from: r.rmhTypeTextRun.textId, to: r.rmhTypeText.id, optional: false }),
    user: r.one.user({ from: r.rmhTypeTextRun.userId, to: r.user.id, optional: false }),
  },
  rmhTypeChallenge: {
    challenger: r.one.user({ from: r.rmhTypeChallenge.challengerId, to: r.user.id, optional: false }),
    opponent: r.one.user({ from: r.rmhTypeChallenge.opponentId, to: r.user.id, optional: false }),
  },
  rmhTypeChallengeOptOut: {
    user: r.one.user({ from: r.rmhTypeChallengeOptOut.userId, to: r.user.id, optional: false }),
  },
  vibePage: {
    owner: r.one.user({ from: r.vibePage.ownerId, to: r.user.id }),
    parent: r.one.vibePage({ from: r.vibePage.parentPageId, to: r.vibePage.id }),
    remixes: r.many.vibePage({ from: r.vibePage.id, to: r.vibePage.parentPageId }),
    versions: r.many.vibePageVersion({ from: r.vibePage.id, to: r.vibePageVersion.pageId }),
    kv: r.many.vibeKv({ from: r.vibePage.id, to: r.vibeKv.pageId }),
    postEmbeds: r.many.postVibeEmbed({ from: r.vibePage.id, to: r.postVibeEmbed.pageId }),
  },
  vibePageVersion: {
    page: r.one.vibePage({ from: r.vibePageVersion.pageId, to: r.vibePage.id, optional: false }),
  },
  vibeKv: {
    page: r.one.vibePage({ from: r.vibeKv.pageId, to: r.vibePage.id, optional: false }),
  },
  postVibeEmbed: {
    post: r.one.rMHark({ from: r.postVibeEmbed.postId, to: r.rMHark.id, optional: false }),
    page: r.one.vibePage({ from: r.postVibeEmbed.pageId, to: r.vibePage.id, optional: false }),
  },
  computeGrant: {
    user: r.one.user({ from: r.computeGrant.userId, to: r.user.id, optional: false }),
  },
  buildManifestRecord: {
    version: r.one.buildVersion({ from: r.buildManifestRecord.versionId, to: r.buildVersion.id, optional: false }),
  },
  buildGrant: {
    user: r.one.user({ from: r.buildGrant.userId, to: r.user.id, optional: false }),
    build: r.one.userBuild({ from: r.buildGrant.buildId, to: r.userBuild.id, optional: false }),
  },
  botReaction: {
    bot: r.one.user({ from: r.botReaction.botId, to: r.user.id, optional: false }),
  },
  exchangeBotTrader: {
    bot: r.one.user({ from: r.exchangeBotTrader.botId, to: r.user.id, optional: false }),
  },
  botQueuedPost: {
    bot: r.one.user({ from: r.botQueuedPost.botId, to: r.user.id, optional: false }),
    comments: r.many.botQueuedComment({ from: r.botQueuedPost.id, to: r.botQueuedComment.queuedPostId }),
  },
  botQueuedComment: {
    post: r.one.botQueuedPost({ from: r.botQueuedComment.queuedPostId, to: r.botQueuedPost.id, optional: false }),
    bot: r.one.user({ from: r.botQueuedComment.botId, to: r.user.id, optional: false }),
    parent: r.one.botQueuedComment({ from: r.botQueuedComment.parentId, to: r.botQueuedComment.id }),
    children: r.many.botQueuedComment({ from: r.botQueuedComment.id, to: r.botQueuedComment.parentId }),
  },
  rMHark: {
    user: r.one.user({ from: r.rMHark.userId, to: r.user.id, optional: false }),
    likes: r.many.rMHarkLike({ from: r.rMHark.id, to: r.rMHarkLike.rmheetId }),
    comments: r.many.rMHarkComment({ from: r.rMHark.id, to: r.rMHarkComment.rmheetId }),
    reposts: r.many.rMHarkRepost({ from: r.rMHark.id, to: r.rMHarkRepost.rmheetId }),
    media: r.many.media({ from: r.rMHark.id, to: r.media.postId }),
    poll: r.one.rMHarkPoll({ from: r.rMHark.id, to: r.rMHarkPoll.rmheetId }),
    qotdThread: r.one.qotdThread({ from: r.rMHark.id, to: r.qotdThread.postId }),
    unlocks: r.many.postUnlock({ from: r.rMHark.id, to: r.postUnlock.rmheetId }),
    community: r.one.community({ from: r.rMHark.communityId, to: r.community.id }),
    original: r.one.rMHark({ from: r.rMHark.originalId, to: r.rMHark.id }),
    repostedBy: r.many.rMHark({ from: r.rMHark.id, to: r.rMHark.originalId }),
    edits: r.many.rMHarkEdit({ from: r.rMHark.id, to: r.rMHarkEdit.rmheetId }),
    reactions: r.many.rMHarkReaction({ from: r.rMHark.id, to: r.rMHarkReaction.rmheetId }),
    hashtags: r.many.postHashtag({ from: r.rMHark.id, to: r.postHashtag.rmheetId }),
    takeVotes: r.many.rMHarkTakeVote({ from: r.rMHark.id, to: r.rMHarkTakeVote.rmheetId }),
    communityFlair: r.one.communityPostFlair({ from: r.rMHark.id, to: r.communityPostFlair.postId }),
    communityStar: r.one.communityStarPost({ from: r.rMHark.id, to: r.communityStarPost.postId }),
    communityPins: r.many.communityPinnedPost({ from: r.rMHark.id, to: r.communityPinnedPost.postId }),
    communityChallengeEntry: r.one.communityChallengeEntry({ from: r.rMHark.id, to: r.communityChallengeEntry.postId }),
    lifecycle: r.one.postLifecycle({ from: r.rMHark.id, to: r.postLifecycle.postId }),
    seriesItem: r.one.postSeriesItem({ from: r.rMHark.id, to: r.postSeriesItem.postId }),
    qotdAnswer: r.one.qotdAnswer({ from: r.rMHark.id, to: r.qotdAnswer.postId }),
    contextNotes: r.many.contextNote({ from: r.rMHark.id, to: r.contextNote.postId }),
    codeEmbed: r.one.postCodeEmbed({ from: r.rMHark.id, to: r.postCodeEmbed.postId }),
    vibeEmbed: r.one.postVibeEmbed({ from: r.rMHark.id, to: r.postVibeEmbed.postId }),
    tradeShare: r.one.exchangeTradeShare({ from: r.rMHark.id, to: r.exchangeTradeShare.postId }),
  },
  rMHarkReaction: {
    rmhark: r.one.rMHark({ from: r.rMHarkReaction.rmheetId, to: r.rMHark.id, optional: false }),
    user: r.one.user({ from: r.rMHarkReaction.userId, to: r.user.id, optional: false }),
  },
  rMHarkLike: {
    rmhark: r.one.rMHark({ from: r.rMHarkLike.rmheetId, to: r.rMHark.id, optional: false }),
    user: r.one.user({ from: r.rMHarkLike.userId, to: r.user.id, optional: false }),
  },
  rMHarkComment: {
    rmhark: r.one.rMHark({ from: r.rMHarkComment.rmheetId, to: r.rMHark.id, optional: false }),
    user: r.one.user({ from: r.rMHarkComment.userId, to: r.user.id, optional: false }),
    parent: r.one.rMHarkComment({ from: r.rMHarkComment.parentId, to: r.rMHarkComment.id }),
    replies: r.many.rMHarkComment({ from: r.rMHarkComment.id, to: r.rMHarkComment.parentId }),
    likes: r.many.rMHarkCommentLike({ from: r.rMHarkComment.id, to: r.rMHarkCommentLike.commentId }),
    reposts: r.many.rMHarkCommentRepost({ from: r.rMHarkComment.id, to: r.rMHarkCommentRepost.commentId }),
    views: r.many.rMHarkCommentView({ from: r.rMHarkComment.id, to: r.rMHarkCommentView.commentId }),
    reactions: r.many.rMHarkCommentReaction({ from: r.rMHarkComment.id, to: r.rMHarkCommentReaction.commentId }),
  },
  rMHarkCommentReaction: {
    comment: r.one.rMHarkComment({ from: r.rMHarkCommentReaction.commentId, to: r.rMHarkComment.id, optional: false }),
    user: r.one.user({ from: r.rMHarkCommentReaction.userId, to: r.user.id, optional: false }),
  },
  rMHarkCommentLike: {
    comment: r.one.rMHarkComment({ from: r.rMHarkCommentLike.commentId, to: r.rMHarkComment.id, optional: false }),
    user: r.one.user({ from: r.rMHarkCommentLike.userId, to: r.user.id, optional: false }),
  },
  rMHarkCommentRepost: {
    comment: r.one.rMHarkComment({ from: r.rMHarkCommentRepost.commentId, to: r.rMHarkComment.id, optional: false }),
    user: r.one.user({ from: r.rMHarkCommentRepost.userId, to: r.user.id, optional: false }),
  },
  rMHarkCommentView: {
    comment: r.one.rMHarkComment({ from: r.rMHarkCommentView.commentId, to: r.rMHarkComment.id, optional: false }),
    user: r.one.user({ from: r.rMHarkCommentView.userId, to: r.user.id }),
  },
  rMHarkRepost: {
    rmhark: r.one.rMHark({ from: r.rMHarkRepost.rmheetId, to: r.rMHark.id, optional: false }),
    user: r.one.user({ from: r.rMHarkRepost.userId, to: r.user.id, optional: false }),
  },
  rMHarkPoll: {
    rmhark: r.one.rMHark({ from: r.rMHarkPoll.rmheetId, to: r.rMHark.id, optional: false }),
    options: r.many.rMHarkPollOption({ from: r.rMHarkPoll.id, to: r.rMHarkPollOption.pollId }),
  },
  rMHarkPollOption: {
    poll: r.one.rMHarkPoll({ from: r.rMHarkPollOption.pollId, to: r.rMHarkPoll.id, optional: false }),
    votes: r.many.rMHarkPollVote({ from: r.rMHarkPollOption.id, to: r.rMHarkPollVote.optionId }),
  },
  rMHarkPollVote: {
    option: r.one.rMHarkPollOption({ from: r.rMHarkPollVote.optionId, to: r.rMHarkPollOption.id, optional: false }),
    user: r.one.user({ from: r.rMHarkPollVote.userId, to: r.user.id, optional: false }),
  },
  follow: {
    follower: r.one.user({ from: r.follow.followerId, to: r.user.id, optional: false }),
    following: r.one.user({ from: r.follow.followingId, to: r.user.id, optional: false }),
  },
  hashtag: {
    posts: r.many.postHashtag({ from: r.hashtag.id, to: r.postHashtag.hashtagId }),
  },
  postHashtag: {
    hashtag: r.one.hashtag({ from: r.postHashtag.hashtagId, to: r.hashtag.id, optional: false }),
    rmhark: r.one.rMHark({ from: r.postHashtag.rmheetId, to: r.rMHark.id, optional: false }),
  },
  feedAnnouncement: {
    createdBy: r.one.user({ from: r.feedAnnouncement.createdById, to: r.user.id, optional: false }),
    poll: r.one.feedAnnouncementPoll({ from: r.feedAnnouncement.id, to: r.feedAnnouncementPoll.announcementId }),
  },
  feedAnnouncementPoll: {
    announcement: r.one.feedAnnouncement({
      from: r.feedAnnouncementPoll.announcementId,
      to: r.feedAnnouncement.id,
      optional: false,
    }),
    options: r.many.feedAnnouncementPollOption({
      from: r.feedAnnouncementPoll.id,
      to: r.feedAnnouncementPollOption.pollId,
    }),
  },
  feedAnnouncementPollOption: {
    poll: r.one.feedAnnouncementPoll({
      from: r.feedAnnouncementPollOption.pollId,
      to: r.feedAnnouncementPoll.id,
      optional: false,
    }),
    votes: r.many.feedAnnouncementPollVote({
      from: r.feedAnnouncementPollOption.id,
      to: r.feedAnnouncementPollVote.optionId,
    }),
  },
  feedAnnouncementPollVote: {
    option: r.one.feedAnnouncementPollOption({
      from: r.feedAnnouncementPollVote.optionId,
      to: r.feedAnnouncementPollOption.id,
      optional: false,
    }),
    user: r.one.user({ from: r.feedAnnouncementPollVote.userId, to: r.user.id, optional: false }),
  },
  rMHarkEdit: {
    rmhark: r.one.rMHark({ from: r.rMHarkEdit.rmheetId, to: r.rMHark.id, optional: false }),
  },
  postUnlock: {
    user: r.one.user({ from: r.postUnlock.userId, to: r.user.id, optional: false }),
    rmhark: r.one.rMHark({ from: r.postUnlock.rmheetId, to: r.rMHark.id, optional: false }),
  },
  scheduledPost: {
    user: r.one.user({ from: r.scheduledPost.userId, to: r.user.id, optional: false }),
  },
  sharedMoment: {
    user: r.one.user({ from: r.sharedMoment.userId, to: r.user.id, optional: false }),
  },
  feedSignal: {
    user: r.one.user({ from: r.feedSignal.userId, to: r.user.id, optional: false }),
  },
  activity: {
    user: r.one.user({ from: r.activity.userId, to: r.user.id, optional: false }),
  },
  remixEdge: {
    author: r.one.user({ from: r.remixEdge.authorId, to: r.user.id, optional: false }),
  },
  rMHarkTakeVote: {
    rmhark: r.one.rMHark({ from: r.rMHarkTakeVote.rmheetId, to: r.rMHark.id, optional: false }),
    user: r.one.user({ from: r.rMHarkTakeVote.userId, to: r.user.id, optional: false }),
  },
  postSeries: {
    user: r.one.user({ from: r.postSeries.userId, to: r.user.id, optional: false }),
    items: r.many.postSeriesItem({ from: r.postSeries.id, to: r.postSeriesItem.seriesId }),
    followers: r.many.postSeriesFollow({ from: r.postSeries.id, to: r.postSeriesFollow.seriesId }),
  },
  postSeriesItem: {
    post: r.one.rMHark({ from: r.postSeriesItem.postId, to: r.rMHark.id, optional: false }),
    series: r.one.postSeries({ from: r.postSeriesItem.seriesId, to: r.postSeries.id, optional: false }),
  },
  postSeriesFollow: {
    series: r.one.postSeries({ from: r.postSeriesFollow.seriesId, to: r.postSeries.id, optional: false }),
    user: r.one.user({ from: r.postSeriesFollow.userId, to: r.user.id, optional: false }),
  },
  postLifecycle: {
    post: r.one.rMHark({ from: r.postLifecycle.postId, to: r.rMHark.id, optional: false }),
  },
  postAutoDelete: {
    user: r.one.user({ from: r.postAutoDelete.userId, to: r.user.id, optional: false }),
  },
  customFeed: {
    owner: r.one.user({ from: r.customFeed.ownerId, to: r.user.id, optional: false }),
    subscriptions: r.many.customFeedSubscription({ from: r.customFeed.id, to: r.customFeedSubscription.feedId }),
    members: r.many.customFeedMember({ from: r.customFeed.id, to: r.customFeedMember.feedId }),
    leaves: r.many.listLeave({ from: r.customFeed.id, to: r.listLeave.feedId }),
  },
  customFeedSubscription: {
    feed: r.one.customFeed({ from: r.customFeedSubscription.feedId, to: r.customFeed.id, optional: false }),
    user: r.one.user({ from: r.customFeedSubscription.userId, to: r.user.id, optional: false }),
  },
  customFeedMember: {
    feed: r.one.customFeed({ from: r.customFeedMember.feedId, to: r.customFeed.id, optional: false }),
    user: r.one.user({ from: r.customFeedMember.userId, to: r.user.id, optional: false }),
  },
  listLeave: {
    feed: r.one.customFeed({ from: r.listLeave.feedId, to: r.customFeed.id, optional: false }),
    user: r.one.user({ from: r.listLeave.userId, to: r.user.id, optional: false }),
  },
  memoriesOptIn: {
    user: r.one.user({ from: r.memoriesOptIn.userId, to: r.user.id, optional: false }),
  },
  keywordAlertHit: {
    user: r.one.user({ from: r.keywordAlertHit.userId, to: r.user.id, optional: false }),
  },
  watch: {
    user: r.one.user({ from: r.watch.userId, to: r.user.id, optional: false }),
  },
  marathonList: {
    user: r.one.user({ from: r.marathonList.userId, to: r.user.id, optional: false }),
  },
  repostMute: {
    user: r.one.user({ from: r.repostMute.userId, to: r.user.id, optional: false }),
    target: r.one.user({ from: r.repostMute.targetId, to: r.user.id, optional: false }),
  },
  studioProject: {
    user: r.one.user({ from: r.studioProject.userId, to: r.user.id, optional: false }),
    versions: r.many.studioProjectRevision({ from: r.studioProject.id, to: r.studioProjectRevision.projectId }),
  },
  studioProjectRevision: {
    project: r.one.studioProject({ from: r.studioProjectRevision.projectId, to: r.studioProject.id, optional: false }),
  },
  studioProjectShare: {
    user: r.one.user({ from: r.studioProjectShare.userId, to: r.user.id, optional: false }),
    openers: r.many.studioProjectShareOpen({ from: r.studioProjectShare.id, to: r.studioProjectShareOpen.shareId }),
  },
  studioProjectShareOpen: {
    share: r.one.studioProjectShare({
      from: r.studioProjectShareOpen.shareId,
      to: r.studioProjectShare.id,
      optional: false,
    }),
  },
  syncTombstone: {
    user: r.one.user({ from: r.syncTombstone.userId, to: r.user.id, optional: false }),
  },
  bingoSet: {
    user: r.one.user({ from: r.bingoSet.userId, to: r.user.id, optional: false }),
    people: r.many.bingoSetMember({ from: r.bingoSet.id, to: r.bingoSetMember.setId }),
  },
  bingoSetMember: {
    set: r.one.bingoSet({ from: r.bingoSetMember.setId, to: r.bingoSet.id, optional: false }),
    user: r.one.user({ from: r.bingoSetMember.userId, to: r.user.id, optional: false }),
  },
}));
