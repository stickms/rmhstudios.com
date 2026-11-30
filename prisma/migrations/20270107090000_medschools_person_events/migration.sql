-- RMH Med Schools: server-only Admit person-pseudonym events for the interview flows.
-- Additive: one new table and one nullable column; nothing changed or dropped.

-- AlterTable
ALTER TABLE "med_admit_member" ADD COLUMN "personAt" TIMESTAMP(3);

-- CreateTable
CREATE TABLE "med_admit_person_event" (
    "id" TEXT NOT NULL,
    "personHash" TEXT NOT NULL,
    "schoolId" TEXT NOT NULL,
    "cycleYear" INTEGER NOT NULL,
    "program" "MedProgram",
    "eventType" "MedEventType" NOT NULL,
    "occurredAt" TIMESTAMP(3) NOT NULL,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "med_admit_person_event_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE UNIQUE INDEX "med_admit_person_event_personHash_schoolId_cycleYear_eventType_key" ON "med_admit_person_event"("personHash", "schoolId", "cycleYear", "eventType");

-- CreateIndex
CREATE INDEX "med_admit_person_event_schoolId_cycleYear_eventType_idx" ON "med_admit_person_event"("schoolId", "cycleYear", "eventType");

-- CreateIndex
CREATE INDEX "med_admit_person_event_personHash_idx" ON "med_admit_person_event"("personHash");

-- AddForeignKey
ALTER TABLE "med_admit_person_event" ADD CONSTRAINT "med_admit_person_event_schoolId_fkey" FOREIGN KEY ("schoolId") REFERENCES "med_school"("id") ON DELETE CASCADE ON UPDATE CASCADE;
