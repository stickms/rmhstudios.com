-- CreateTable
CREATE TABLE "music_song" (
    "id" TEXT NOT NULL,
    "ownerId" TEXT NOT NULL,
    "title" VARCHAR(120) NOT NULL,
    "composer" VARCHAR(120) NOT NULL DEFAULT '',
    "instrument" VARCHAR(16) NOT NULL DEFAULT 'guitar',
    "tags" TEXT[],
    "visibility" VARCHAR(8) NOT NULL DEFAULT 'private',
    "score" JSONB NOT NULL,
    "bytes" INTEGER NOT NULL,
    "source" VARCHAR(8) NOT NULL DEFAULT 'editor',
    "hidden" BOOLEAN NOT NULL DEFAULT false,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "music_song_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "music_folder" (
    "id" TEXT NOT NULL,
    "ownerId" TEXT NOT NULL,
    "name" VARCHAR(80) NOT NULL,
    "parentId" TEXT,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "music_folder_pkey" PRIMARY KEY ("id")
);

-- CreateTable
CREATE TABLE "music_folder_song" (
    "folderId" TEXT NOT NULL,
    "songId" TEXT NOT NULL,
    "addedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "music_folder_song_pkey" PRIMARY KEY ("folderId","songId")
);

-- CreateIndex
CREATE INDEX "music_song_ownerId_updatedAt_idx" ON "music_song"("ownerId", "updatedAt" DESC);

-- CreateIndex
CREATE INDEX "music_song_visibility_hidden_updatedAt_idx" ON "music_song"("visibility", "hidden", "updatedAt" DESC);

-- CreateIndex
CREATE INDEX "music_folder_ownerId_parentId_idx" ON "music_folder"("ownerId", "parentId");

-- CreateIndex
CREATE INDEX "music_folder_song_songId_idx" ON "music_folder_song"("songId");

-- AddForeignKey
ALTER TABLE "music_song" ADD CONSTRAINT "music_song_ownerId_fkey" FOREIGN KEY ("ownerId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "music_folder" ADD CONSTRAINT "music_folder_ownerId_fkey" FOREIGN KEY ("ownerId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "music_folder" ADD CONSTRAINT "music_folder_parentId_fkey" FOREIGN KEY ("parentId") REFERENCES "music_folder"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "music_folder_song" ADD CONSTRAINT "music_folder_song_folderId_fkey" FOREIGN KEY ("folderId") REFERENCES "music_folder"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "music_folder_song" ADD CONSTRAINT "music_folder_song_songId_fkey" FOREIGN KEY ("songId") REFERENCES "music_song"("id") ON DELETE CASCADE ON UPDATE CASCADE;

