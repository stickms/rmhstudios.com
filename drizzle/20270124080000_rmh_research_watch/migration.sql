-- RMH Research: a member's weekly watches on OpenAlex keywords and topics (ResearchWatch). Additive: one table, one
-- unique index, one index for the weekly run, one cascading foreign key to the member.

-- CreateTable
CREATE TABLE "research_watch" (
    "id" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "picks" VARCHAR(200) NOT NULL,
    "names" JSONB NOT NULL,
    "email" BOOLEAN NOT NULL DEFAULT true,
    "lastRunAt" TIMESTAMP(3),
    "sentIds" TEXT[] DEFAULT ARRAY[]::TEXT[],
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "research_watch_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE UNIQUE INDEX "research_watch_userId_picks_key" ON "research_watch"("userId", "picks");

-- CreateIndex
CREATE INDEX "research_watch_email_lastRunAt_idx" ON "research_watch"("email", "lastRunAt");

-- AddForeignKey
ALTER TABLE "research_watch" ADD CONSTRAINT "research_watch_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
