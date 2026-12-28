-- RMH Deadlock tracker (/deadlock): the RMH Stack, each followed account's profile and match lines, and the daily
-- briefing. Additive: four new tables, their indexes and foreign keys. Nothing existing is touched.

-- CreateTable
CREATE TABLE "deadlock_stack_member" (
    "accountId" INTEGER NOT NULL,
    "displayName" VARCHAR(48),
    "addedById" TEXT,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "deadlock_stack_member_pkey" PRIMARY KEY ("accountId")
);

-- CreateTable
CREATE TABLE "deadlock_player" (
    "accountId" INTEGER NOT NULL,
    "personaName" VARCHAR(128),
    "avatarUrl" VARCHAR(512),
    "profileUrl" VARCHAR(512),
    "countryCode" VARCHAR(8),
    "rankBadge" INTEGER NOT NULL DEFAULT 0,
    "heroStats" JSONB,
    "mateStats" JSONB,
    "lastSyncedAt" TIMESTAMP(3),
    "lastSyncError" VARCHAR(300),
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "deadlock_player_pkey" PRIMARY KEY ("accountId")
);

-- CreateTable
CREATE TABLE "deadlock_player_match" (
    "accountId" INTEGER NOT NULL,
    "matchId" BIGINT NOT NULL,
    "heroId" INTEGER NOT NULL,
    "startedAt" TIMESTAMP(3) NOT NULL,
    "durationS" INTEGER NOT NULL,
    "gameMode" INTEGER NOT NULL,
    "matchMode" INTEGER NOT NULL,
    "team" INTEGER NOT NULL,
    "won" BOOLEAN NOT NULL,
    "kills" INTEGER NOT NULL,
    "deaths" INTEGER NOT NULL,
    "assists" INTEGER NOT NULL,
    "netWorth" INTEGER NOT NULL,
    "lastHits" INTEGER NOT NULL,
    "denies" INTEGER NOT NULL,
    "heroLevel" INTEGER NOT NULL,
    "abandonedS" INTEGER,
    "rankBadge" INTEGER,
    "rankDelta" INTEGER,
    "details" JSONB,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "deadlock_player_match_pkey" PRIMARY KEY ("accountId","matchId")
);

-- CreateTable
CREATE TABLE "deadlock_briefing" (
    "day" DATE NOT NULL,
    "body" TEXT NOT NULL,
    "facts" JSONB NOT NULL,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "deadlock_briefing_pkey" PRIMARY KEY ("day")
);

-- CreateIndex
CREATE INDEX "deadlock_player_match_accountId_startedAt_idx" ON "deadlock_player_match"("accountId", "startedAt" DESC);

-- CreateIndex
CREATE INDEX "deadlock_player_match_matchId_idx" ON "deadlock_player_match"("matchId");

-- CreateIndex
CREATE INDEX "deadlock_player_match_startedAt_idx" ON "deadlock_player_match"("startedAt");

-- AddForeignKey
ALTER TABLE "deadlock_stack_member" ADD CONSTRAINT "deadlock_stack_member_accountId_fkey" FOREIGN KEY ("accountId") REFERENCES "deadlock_player"("accountId") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "deadlock_player_match" ADD CONSTRAINT "deadlock_player_match_accountId_fkey" FOREIGN KEY ("accountId") REFERENCES "deadlock_player"("accountId") ON DELETE CASCADE ON UPDATE CASCADE;

