-- CreateTable
CREATE TABLE "research_author_metric" (
    "authorId" VARCHAR(24) NOT NULL,
    "name" VARCHAR(300) NOT NULL,
    "institution" VARCHAR(300),
    "fieldId" INTEGER,
    "works" INTEGER NOT NULL DEFAULT 0,
    "citations" INTEGER NOT NULL DEFAULT 0,
    "h" INTEGER,
    "r" INTEGER NOT NULL DEFAULT 0,
    "status" VARCHAR(12) NOT NULL,
    "progressDone" INTEGER NOT NULL DEFAULT 0,
    "progressTotal" INTEGER NOT NULL DEFAULT 0,
    "state" JSONB,
    "error" VARCHAR(300),
    "requestedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "computedAt" TIMESTAMP(3),
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "research_author_metric_pkey" PRIMARY KEY ("authorId")
);

-- CreateIndex
CREATE INDEX "research_author_metric_status_r_idx" ON "research_author_metric"("status", "r" DESC);

-- CreateIndex
CREATE INDEX "research_author_metric_fieldId_r_idx" ON "research_author_metric"("fieldId", "r" DESC);

