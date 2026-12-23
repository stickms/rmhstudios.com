-- Toolbox: bingo card sets saved to an account. Additive: one new table.

-- CreateTable
CREATE TABLE "bingo_set" (
    "id" VARCHAR(10) NOT NULL,
    "userId" TEXT NOT NULL,
    "title" VARCHAR(80) NOT NULL DEFAULT '',
    "public" BOOLEAN NOT NULL DEFAULT false,
    "setup" JSONB NOT NULL,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "bingo_set_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE INDEX "bingo_set_userId_updatedAt_idx" ON "bingo_set"("userId", "updatedAt" DESC);

-- AddForeignKey
ALTER TABLE "bingo_set" ADD CONSTRAINT "bingo_set_userId_fkey" FOREIGN KEY ("userId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
