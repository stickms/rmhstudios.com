-- RMH Deadlock: members' own builds (made on the site, imported from the game or saved from the build advisor) and
-- their saves of other members' builds. Additive: one enum and two new tables. Nothing existing is rewritten.


-- CreateEnum
CREATE TYPE "deadlock_build_visibility" AS ENUM ('PRIVATE', 'UNLISTED', 'PUBLIC');

-- CreateTable
CREATE TABLE "deadlock_build" (
    "id" TEXT NOT NULL,
    "ownerId" TEXT NOT NULL,
    "slug" VARCHAR(16) NOT NULL,
    "heroId" INTEGER NOT NULL,
    "name" VARCHAR(80) NOT NULL,
    "description" VARCHAR(2000) NOT NULL DEFAULT '',
    "phases" JSONB NOT NULL,
    "abilityOrder" BIGINT[],
    "itemIds" BIGINT[],
    "visibility" "deadlock_build_visibility" NOT NULL DEFAULT 'PRIVATE',
    "source" VARCHAR(12) NOT NULL DEFAULT 'site',
    "gameBuildId" INTEGER,
    "gameVersion" INTEGER,
    "forkOfId" TEXT,
    "saveCount" INTEGER NOT NULL DEFAULT 0,
    "forkCount" INTEGER NOT NULL DEFAULT 0,
    "moderatedAt" TIMESTAMP(3),
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "deadlock_build_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "deadlock_build_save" (
    "userId" TEXT NOT NULL,
    "buildId" TEXT NOT NULL,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "deadlock_build_save_pkey" PRIMARY KEY ("userId","buildId")
);

-- CreateIndex
CREATE UNIQUE INDEX "deadlock_build_slug_key" ON "deadlock_build"("slug");

-- CreateIndex
CREATE INDEX "deadlock_build_visibility_updatedAt_idx" ON "deadlock_build"("visibility", "updatedAt" DESC);

-- CreateIndex
CREATE INDEX "deadlock_build_visibility_saveCount_idx" ON "deadlock_build"("visibility", "saveCount" DESC);

-- CreateIndex
CREATE INDEX "deadlock_build_visibility_heroId_idx" ON "deadlock_build"("visibility", "heroId");

-- CreateIndex
CREATE INDEX "deadlock_build_ownerId_updatedAt_idx" ON "deadlock_build"("ownerId", "updatedAt" DESC);

-- CreateIndex
CREATE INDEX "deadlock_build_forkOfId_idx" ON "deadlock_build"("forkOfId");

-- CreateIndex
CREATE INDEX "deadlock_build_itemIds_idx" ON "deadlock_build" USING GIN ("itemIds");

-- CreateIndex
CREATE INDEX "deadlock_build_save_buildId_idx" ON "deadlock_build_save"("buildId");

-- CreateIndex
CREATE INDEX "deadlock_build_save_userId_createdAt_idx" ON "deadlock_build_save"("userId", "createdAt" DESC);

-- AddForeignKey
ALTER TABLE "deadlock_build" ADD CONSTRAINT "deadlock_build_ownerId_fkey" FOREIGN KEY ("ownerId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "deadlock_build" ADD CONSTRAINT "deadlock_build_forkOfId_fkey" FOREIGN KEY ("forkOfId") REFERENCES "deadlock_build"("id") ON DELETE SET NULL ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "deadlock_build_save" ADD CONSTRAINT "deadlock_build_save_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "deadlock_build_save" ADD CONSTRAINT "deadlock_build_save_buildId_fkey" FOREIGN KEY ("buildId") REFERENCES "deadlock_build"("id") ON DELETE CASCADE ON UPDATE CASCADE;

