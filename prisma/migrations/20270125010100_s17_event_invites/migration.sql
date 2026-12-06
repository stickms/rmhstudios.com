-- Invites to member events (s17-10): who a host or co-host asked, and whom. Additive: one new table with its
-- indexes and three cascading foreign keys.

-- CreateTable
CREATE TABLE "event_invite" (
    "id" TEXT NOT NULL,
    "eventId" TEXT NOT NULL,
    "inviterId" TEXT NOT NULL,
    "inviteeId" TEXT NOT NULL,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "event_invite_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE UNIQUE INDEX "event_invite_eventId_inviteeId_key" ON "event_invite"("eventId", "inviteeId");

-- CreateIndex
CREATE INDEX "event_invite_inviteeId_createdAt_idx" ON "event_invite"("inviteeId", "createdAt" DESC);

-- CreateIndex
CREATE INDEX "event_invite_inviterId_idx" ON "event_invite"("inviterId");

-- AddForeignKey
ALTER TABLE "event_invite" ADD CONSTRAINT "event_invite_eventId_fkey" FOREIGN KEY ("eventId") REFERENCES "event"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "event_invite" ADD CONSTRAINT "event_invite_inviterId_fkey" FOREIGN KEY ("inviterId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;

-- AddForeignKey
ALTER TABLE "event_invite" ADD CONSTRAINT "event_invite_inviteeId_fkey" FOREIGN KEY ("inviteeId") REFERENCES "user"("id") ON DELETE CASCADE ON UPDATE CASCADE;
