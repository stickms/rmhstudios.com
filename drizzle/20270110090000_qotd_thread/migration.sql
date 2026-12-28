-- CreateTable
CREATE TABLE "qotd_thread" (
    "dayKey" VARCHAR(10) NOT NULL,
    "postId" TEXT NOT NULL,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "qotd_thread_pkey" PRIMARY KEY ("dayKey")
);

-- CreateIndex
CREATE UNIQUE INDEX "qotd_thread_postId_key" ON "qotd_thread"("postId");

-- AddForeignKey
ALTER TABLE "qotd_thread" ADD CONSTRAINT "qotd_thread_postId_fkey" FOREIGN KEY ("postId") REFERENCES "rmheet"("id") ON DELETE CASCADE ON UPDATE CASCADE;
