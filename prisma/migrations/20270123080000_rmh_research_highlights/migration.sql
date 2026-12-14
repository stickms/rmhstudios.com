-- RMH Research: highlights and margin notes on saved papers (ResearchHighlight). Additive: one table, two indexes,
-- two cascading foreign keys (to the member and to the saved paper).

-- CreateTable
CREATE TABLE "research_highlight" (
    "id" TEXT NOT NULL,
    "userId" TEXT NOT NULL,
    "savedWorkId" TEXT NOT NULL,
    "page" INTEGER NOT NULL,
    "startOffset" INTEGER NOT NULL,
    "endPage" INTEGER NOT NULL,
    "endOffset" INTEGER NOT NULL,
    "exact" VARCHAR(2000) NOT NULL,
    "prefix" VARCHAR(64) NOT NULL DEFAULT '',
    "suffix" VARCHAR(64) NOT NULL DEFAULT '',
    "section" VARCHAR(200),
    "origin" VARCHAR(8) NOT NULL,
    "tag" VARCHAR(12) NOT NULL DEFAULT 'none',
    "note" VARCHAR(4000) NOT NULL DEFAULT '',
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "research_highlight_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE INDEX "research_highlight_userId_savedWorkId_page_idx" ON "research_highlight"("userId", "savedWorkId", "page");

-- CreateIndex
CREATE INDEX "research_highlight_userId_updatedAt_idx" ON "research_highlight"("userId", "updatedAt" DESC);

-- AddForeignKey
ALTER TABLE "research_highlight" ADD CONSTRAINT "research_highlight_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "research_highlight" ADD CONSTRAINT "research_highlight_savedWorkId_fkey" FOREIGN KEY ("savedWorkId") REFERENCES "research_saved_work"("id") ON DELETE CASCADE ON UPDATE CASCADE;

