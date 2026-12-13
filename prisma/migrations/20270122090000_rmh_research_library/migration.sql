-- RMH Research: the member's saved library of papers (ResearchSavedWork). Additive: one enum, one table, two indexes.

-- CreateEnum
CREATE TYPE "ResearchReadStatus" AS ENUM ('to_read', 'reading', 'done');

-- CreateTable
CREATE TABLE "research_saved_work" (
    "id" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "workId" VARCHAR(40) NOT NULL,
    "title" VARCHAR(600) NOT NULL,
    "authors" VARCHAR(600) NOT NULL,
    "year" INTEGER,
    "venue" VARCHAR(300),
    "doi" VARCHAR(200),
    "fieldId" INTEGER,
    "citation" JSONB NOT NULL,
    "tags" TEXT[] DEFAULT ARRAY[]::TEXT[],
    "note" VARCHAR(4000) NOT NULL DEFAULT '',
    "status" "ResearchReadStatus" NOT NULL DEFAULT 'to_read',
    "lastPage" INTEGER,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "research_saved_work_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE INDEX "research_saved_work_userId_updatedAt_idx" ON "research_saved_work"("userId", "updatedAt" DESC);

-- CreateIndex
CREATE UNIQUE INDEX "research_saved_work_userId_workId_key" ON "research_saved_work"("userId", "workId");

-- AddForeignKey
ALTER TABLE "research_saved_work" ADD CONSTRAINT "research_saved_work_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
